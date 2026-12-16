// @TODO
//
// Try to decouple given that there are tons of imports and the main struct
// LocalSim is getting crowded with properties

mod dbg;
mod predictor;

use super::remotes::SimRemotes;
use crate::{
    phy::collision::CollisionBody,
    pkt::Seq,
    sim::{
        PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld, SimPlayer,
        Step, consts::world::FLOOR_Y,
    },
};
use dbg::LocalSimDbg;
use predictor::{Predictor, pos_err, pos_tolerance};
use std::fmt::Arguments;

/// The local player's state as the server last acked it, up to and including
/// `seq`
pub struct LocalAckedState {
    pub seq: Seq,
    pub coords: [f32; 3],
    pub yaw: f32,
    pub vel: [f32; 3],
}

pub struct LocalSim {
    dbg: LocalSimDbg,

    /// `None` until the sim is started
    state: Option<SimPlayer>,

    /// Our copies of the other player's bodies, at the same tick as `state`.
    /// Pushed by us like on the server, reset on every rebase
    remotes: SimRemotes,

    /// Counters of the last intent sent, stepped or not.
    /// `None` for the first one, which seeds them
    /// (see [`PlayerIntentSimEdges::fired`])
    prev_edges: Option<PlayerIntentSimEdges<u8>>,

    /// What was predicted per sent intent, for reconciling against snapshots
    predictor: Predictor,
}

impl LocalSim {
    /// `log` is where the debug lines go
    pub fn new(log: fn(Arguments)) -> LocalSim {
        LocalSim {
            dbg: LocalSimDbg::new(log),
            state: None,
            remotes: SimRemotes::default(),
            prev_edges: None,
            predictor: Predictor::new(),
        }
    }

    // @TODO
    //
    // - Decouple
    // - Move the debugging occurring here to the `dbg` module
    //
    /// Runs one [`Step`] on the intent as the server will see it.
    /// `held` must be what the server receives, otherwise the prediction
    /// drifts
    ///
    /// Returns the jump a correction made, as the position before and after
    /// it, when this tick corrected
    pub fn tick(
        &mut self,
        seq: u8,
        held: PlayerIntentSimHeld,
        jump_ct: u8,
        ack: Option<(LocalAckedState, Vec<CollisionBody>)>,
    ) -> Option<([f32; 3], [f32; 3])> {
        let counters = PlayerIntentSimEdges { jump: jump_ct };

        // Recorded before the running check on purpose. Say the sim starts
        // after intent #4 and the player jumps on #5 (counter 0 -> 1):
        //
        //   intent:        #1  #2  #3  #4 | #5
        //   jump counter:   0   0   0   0 |  1
        //   started:                      ^
        //
        //   server:        prev = 0 (seeded at #1) -> 1 != 0 -> fires
        //   skip:          prev = None at #5       -> "first intent" -> swallowed
        //   record always: prev = 0 (from #1..#4)  -> 1 != 0 -> fires
        //
        // so `prev` follows the same intent stream as the server's.
        let prev = self.prev_edges.replace(counters);

        // An ack that arrives before the sim starts is dropped here, instead
        // of being held and reconciled later against an empty ring
        let state = self.state.as_mut()?;

        let mut corr = None;
        if let Some((my_server_state, remote_bodies)) = ack {
            let predicted = self.predictor.ack(my_server_state.seq);
            let err = predicted.map(|p| pos_err(&p, my_server_state.coords));
            self.dbg.on_ack(my_server_state.seq.0, err);

            self.remotes = SimRemotes::new(remote_bodies);

            let near = self.remotes.is_anybody_near(my_server_state.coords);
            let off = err.is_none_or(|e| e > pos_tolerance());
            if near || off {
                let state_bef = state.pos;
                let vel_bef = state.vel;

                // @TODO
                //
                // Maybe this block could go in its own `correct` function
                Self::rebase(state, &my_server_state);
                self.predictor.replay(state, &mut self.remotes);
                corr = Some((state_bef, state.pos));

                self.dbg.on_rebase(
                    my_server_state.seq.0,
                    err,
                    state_bef,
                    state.pos,
                    vel_bef,
                );
            } else {
                // @TODO
                //
                // Else what?
                for _ in 0..self.predictor.len() {
                    self.remotes.run_phy();
                }
            }
        }

        let intent = PlayerIntentSim { held, edges: counters.fired(prev) };
        Step::new(state, &intent).run();
        self.remotes.collide(state);
        self.predictor.record(Seq(seq), intent, *state);

        self.dbg.on_tick(self.predictor.len());

        corr
    }

    /// Overwrites every with what the server has acked
    fn rebase(sim: &mut SimPlayer, acked: &LocalAckedState) {
        sim.pos = acked.coords;
        sim.vel = acked.vel;
        sim.yaw = acked.yaw;

        // Valid as long as the floor is a flat plane
        sim.is_on_floor = acked.coords[1] <= FLOOR_Y
    }

    /// Starts the sim at the spawn defaults (standing, on the floor, at
    /// rest).
    pub fn start(&mut self, x: f32, z: f32, yaw: f32) {
        let mut s = SimPlayer::spawn(x, z);
        s.yaw = yaw;
        self.state = Some(s);
    }

    /// Whether the sim has been started
    pub fn running(&self) -> bool { self.state.is_some() }

    /// Where the player is now. `None` before the sim is started
    pub fn pos(&self) -> Option<[f32; 3]> {
        self.state.as_ref().map(|s| s.pos)
    }

    pub fn debug_contact(&self) -> Option<([f32; 3], Vec<[f32; 3]>, usize)> {
        let s = self.state.as_ref()?;
        Some((s.pos, self.remotes.dbg_positions(), self.predictor.len()))
    }
}
