//! The player this client controls.
//!
//! It is the bridge between parts that can't know about each other: the
//! local sim ([`LocalSim`]), the acks from the server ([`PlayerUdpStates`]),
//! and the smoothing on screen ([`PresSmoother`]).

mod debug;

use super::{
    super::{
        clog::{self, clog},
        udp::PlayerUdpStates,
    },
    pres::PresSmoother,
    remotes::RemotePlayers,
};
use crate::{
    intent,
    sim::{PlayerIntentSimHeld, predict::LocalSim},
};
use godot::prelude::{Gd, GodotClass, Vector3, godot_api};
use tap::Pipe;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init, rename = RsLocalPlayer)]
pub struct LocalPlayer {
    sim: LocalSim,
    smoother: PresSmoother,
    players: Gd<PlayerUdpStates>,
}

#[godot_api]
impl LocalPlayer {
    #[func]
    fn create(players: Gd<PlayerUdpStates>) -> Gd<LocalPlayer> {
        Gd::from_object(LocalPlayer {
            sim: LocalSim::new(clog::write),
            smoother: PresSmoother::new(),
            players,
        })
    }

    #[func]
    fn my_sid(&self) -> i64 {
        self.players.bind().my_sid().map_or(-1, i64::from)
    }

    #[func]
    fn tick(&mut self, seq: u8, x: f32, z: f32, yaw: f32, jump_ct: u8) {
        let my_ack = self.players.bind_mut().pipe(|mut ps| {
            ps.watch_stall();
            ps.take_my_ack()
        });
        let held = intent::held_as_recv(PlayerIntentSimHeld { x, z, yaw });
        let corr = self.sim.tick(seq, held, jump_ct, my_ack);

        if let Some((bef, aft)) = corr
            && let Some(o) = self.smoother.correct(bef, aft)
        {
            clog!("SNAP ofs={:.3}", o)
        }

        self.smoother.decay();
    }

    #[func]
    fn start_sim(&mut self) -> bool {
        let Some(pose) = self
            .players
            .bind()
            .pipe(|ps| ps.my_sid().and_then(|sid| ps.pose(sid)))
        else {
            return false;
        };

        self.sim.start(pose.coords[0], pose.coords[2], pose.yaw);
        self.smoother.reset();
        true
    }

    #[func]
    fn is_sim_running(&self) -> bool { self.sim.running() }

    #[func]
    fn render_pos(&self) -> Vector3 {
        self.sim.pos().map_or(Vector3::ZERO, |p| {
            Vector3::from_array(self.smoother.apply(p))
        })
    }

    #[func]
    fn debug_contact(&self, mut remotes: Gd<RemotePlayers>, t: f64) {
        let Some((sim, copies, k)) = self.sim.debug_contact() else {
            return;
        };

        let drawn_remotes = remotes.bind_mut().drawn_at(t);
        debug::contact(
            sim,
            self.smoother.apply(sim),
            &copies,
            &drawn_remotes,
            k,
        );
    }
}
