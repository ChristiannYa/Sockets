// @TODO:
// rename module to localsim

mod dbg;
mod predictor;
mod smoothing;

use super::super::players::MyServerState;
use crate::{
    pkt::Seq,
    qua::player::intent as pqua,
    sim::{
        PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld,
        PlayerState, Step,
        collision::{Body, push_out},
        consts::world::FLOOR_Y,
    },
    util::now,
};
use dbg::LocalSimDbg;
use godot::prelude::{GodotClass, Vector3, godot_api, godot_print};
use predictor::{Predictor, pos_err, pos_tolerance};
use smoothing::Smoother;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct LocalSim {
    dbg: LocalSimDbg,

    /// [`None`] until [`LocalSim::seed`] is called
    state: Option<PlayerState>,

    /// Other player's newest known positions. for [`push_out`]
    bodies: Vec<Body>,

    /// Counters of the last intent sent, stepped or not. [`None`] for the
    /// first one, which seeds them (see [`PlayerIntentSimEdges::fired`])
    prev_edges: Option<PlayerIntentSimEdges<u8>>,

    /// What was predicted per sent intent, for reconciling against snapshots
    predictor: Predictor,

    /// The newest server state not yet reconciled against.
    ///
    /// A newer one replaces it, since only the latest matters
    pending: Option<MyServerState>,

    /// Hides corrections on screen by easing the drawn position onto the sim
    /// one
    smoother: Smoother,
}

#[godot_api]
impl LocalSim {
    /// Runs one [`Step`] on the intent as the server will see it: `x`, `z`,
    /// and `yaw` are rounded through the wire quantizers, so the client
    /// doesn't predict on values the server never receives.
    ///
    /// Call it once per intent sent, with the same values. It does not step
    /// until [`LocalSim::seed`] has been called.
    #[func]
    fn tick(&mut self, seq: u8, x: f32, z: f32, yaw: f32, jump_ct: u8) {
        let counters = PlayerIntentSimEdges { jump: jump_ct };

        // Recorded before the seeded check on purpose. Say the seed lands
        // after intent #4 and the player jumps on #5 (counter 0 -> 1):
        //
        //   intent:        #1  #2  #3  #4 | #5
        //   jump counter:   0   0   0   0 |  1
        //   seeded:                       ^
        //
        //   server:        prev = 0 (seeded at #1) -> 1 != 0 -> fires
        //   skip:          prev = None at #5       -> "first intent" -> swallowed
        //   record always: prev = 0 (from #1..#4)  -> 1 != 0 -> fires
        //
        // so `prev` follows the same intent stream as the server's.
        let prev = self.prev_edges.replace(counters);

        // Taking it before the seeded check means that a snapshot that
        // arrives before the seed is dropped instead of being held and
        // reconciled later against an empty ring.
        let server = self.pending.take();

        let Some(state) = self.state.as_mut() else {
            return;
        };

        if let Some(server) = server {
            let predicted = self.predictor.ack(server.simed_seq);
            let err = predicted.map(|p| {
                pos_err(&p, [server.pose.x, server.pose.y, server.pose.z])
            });
            let ack_step = self.dbg.on_ack(server.simed_seq.0, err);

            if err.is_none_or(|e| e > pos_tolerance()) {
                let before = state.pos;
                let vel_before = state.vel;

                Self::rebase(state, &server);
                self.predictor.replay(state, &self.bodies);
                self.smoother.correct(before, state.pos);

                let since_last = self.dbg.on_corr();

                // Horizontal correction, and how much of it points along the
                // motion the client was predicting. Negative: the player was
                // pulled back
                let d = [state.pos[0] - before[0], state.pos[2] - before[2]];
                let along = d[0] * vel_before[0] + d[1] * vel_before[2];
                godot_print!(
                    "[{}] corr seq={} err={:?} ack_step={:?} since_last={} \
                    d=({:+.3}, {:+.3}) along={:+.3} vel=({:+.2}, {:+.2})",
                    now(),
                    server.simed_seq.0,
                    err,
                    ack_step,
                    since_last,
                    d[0],
                    d[1],
                    along,
                    vel_before[0],
                    vel_before[2]
                );
            }
        }

        let intent = PlayerIntentSim {
            held: PlayerIntentSimHeld {
                x: pqua::MV.decode(pqua::MV.encode(x)),
                z: pqua::MV.decode(pqua::MV.encode(z)),
                yaw: pqua::YAW.decode(pqua::YAW.encode(yaw)),
            },
            edges: counters.fired(prev),
        };

        Step::new(state, &intent).run();

        Self::resolve_collisions(state, &self.bodies);
        self.smoother.decay();
        self.predictor.record(Seq(seq), intent, *state);

        if let Some(line) = self.dbg.on_tick(pos_tolerance()) {
            godot_print!("[{}] 1s: {}", now(), line);
        }
    }

    /// Starts the sim at the spawn defaults (standing, on the floor, at
    /// rest).
    #[func]
    fn seed(&mut self, x: f32, z: f32, yaw: f32) {
        let mut s = PlayerState::spawn(x, z);
        s.yaw = yaw;
        self.state = Some(s);
        self.smoother.reset();
    }

    #[func]
    fn is_seeded(&self) -> bool { self.state.is_some() }

    /// Where the player is now, or the origin before the sim is seeded.
    #[func]
    fn pos(&self) -> Vector3 {
        self.state.as_ref().map_or(Vector3::ZERO, |s| {
            Vector3::new(s.pos[0], s.pos[1], s.pos[2])
        })
    }

    #[func]
    fn render_pos(&self) -> Vector3 {
        self.state.as_ref().map_or(Vector3::ZERO, |s| {
            let [x, y, z] = self.smoother.apply(s.pos);
            Vector3::new(x, y, z)
        })
    }
}

impl LocalSim {
    pub fn new() -> LocalSim {
        LocalSim {
            dbg: LocalSimDbg::default(),
            state: None,
            bodies: Vec::new(),
            prev_edges: None,
            predictor: Predictor::new(),
            smoother: Smoother::new(),
            pending: None,
        }
    }

    pub fn set_bodies(&mut self, bodies: Vec<Body>) { self.bodies = bodies }

    pub fn push_server_state(&mut self, server: MyServerState) {
        self.pending = Some(server);
    }

    /// Overwrites everything the server is authoritative about with its
    /// snapshot.
    ///
    /// `height` is kept: it is visual only, so the client's own value is
    /// used.
    fn rebase(state: &mut PlayerState, server: &MyServerState) {
        let (vx, vy, vz) = server.vel;
        let p = &server.pose;

        state.pos = [p.x, p.y, p.z];
        state.vel = [vx, vy, vz];
        state.yaw = p.yaw;

        // Valid as long as the floor is a flat plane
        state.is_on_floor = p.y <= FLOOR_Y
    }

    /// Pushes us fully out of the other bodies, which stay put. A
    /// prediction of the server's collision, so we don't sink into others
    /// while waiting for its result.
    ///
    /// If we shove another body, the server moves them, but here they stay
    /// put until a snapshot shows them moving. Our prediction falls slightly
    /// behind, and the next snapshot corrects it
    fn resolve_collisions(state: &mut PlayerState, bodies: &[Body]) {
        let mut me = Body::from(&*state);
        push_out(&mut me, bodies);
        state.pos = me.pos;
    }
}
