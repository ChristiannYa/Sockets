//! What Godot calls into.
//!
//! All of this couldbe written in GDScript. It's is written in Rust because
//! every call accross the Godot-Rust boundary (FFI) has a cost, and doing
//! this work in Godot would mean one call per field for every record.
//! Instead the work is batched: Godot makes one call per packet
//! (`ingest_ss`, `ingest_data`) and one per player per frame (`sample`,
//! `latest`).
//!
//! Each module inside [`players`]'s `playrer` holds one kind of game state,
//! and is built from the same four layers, bottom to top.
//!
//! ## (1) Groups
//!
//! One small `Raw*` module per kind of data. The raw type holds fields that
//! have not been decoded yet, and it is used in the delta (layer 2) and in
//! the state (layer 3).
//!
//! It can store a field (`set()`), update itself with the fields of a record
//! that just arrived (`merge()`), and turn its fields into real values once
//! all of them are known (`decode()`).
//!
//! ---
//! A merge keeps the old value of any field the record doesn't carry.
//!
//! ```text
//! stored: x=10, y=10, z=5
//! new:    x=12, y=None, z=None
//! result: x=12, y=10, z=5
//! ```
//!
//! ## (2) The delta
//!
//! Reads one record from the wire in a single pass.
//! It stores what that one record carried, nothing else.
//!
//! ## (3) The state
//!
//! What is known about one entity: the groups' data, brought up to date by
//! applying each delta in turn. Every record carries only part of the
//! picture, so this is where the parts add up, and it always holds the
//! latest known value of everything.
//!
//! ## (4) The module
//!
//! Keeps the state of every entity, by session id, and is the only layer
//! Godot sees.
//!
//! ```text
//! record ──> delta ──┬─ pose  ──┐
//!  (bytes)           ├─ seq   ──┼─> state of one player ──┐
//!                    └──────────┘                         ├─> mod ──> Godot
//!                          state of every other player ───┘
//! ```

mod dbg;
mod players;
mod utils;

use crate::{
    bits::PacketSchema,
    pkt::FIELD_LENGTHS,
    sim::consts::{SS_INTV_S, player::RADIUS},
    util::now,
};
use dbg::StateDebug;
use godot::{
    global::godot_print,
    prelude::{
        Gd, GodotClass, PackedByteArray, PackedFloat32Array, godot_api,
    },
};
use players::PlayerStates;
use utils::{Clock, LocalSim};

/// `[PacketKind::Ss, tick_lo, tick_hi]`, followed by the records
const SS_HEADER_LEN: usize = 3;

/// Extra lag added on purpose so jitter does not starve interpolation,
/// causing player freezes.
///
/// Time-based: jitter in ms doesn't depend on the snapshot rate. Needs to
/// stay >= ~2 snapshot intervals, one is for the regular interval and the
/// second is so that losing a single snapshot doesn't starve the
/// interpolation.
///
/// Drawing at `T = now - delay` needs the snapshot right AFTER `T` to have
/// arrived by `now`. If it hasn't, there's nothing to interpolate toward
/// ("starved") and the player freezes at its last pose:
///
/// ```text
/// S5 arrived:   S4 ------ S5 ------ S6
///                  ^T     ^ interpolate S4 -> S5, smooth
///
/// S5 lost:      S4 ------ S5 ------ S6
///                  ^T     X         ^ the next "after" snapshot is 2
///                                     intervals past T and must arrive by
///                                     `now`, else: starved, freeze
/// ```
const RENDER_DELAY_S: f64 = 0.100;
const _: () = assert!(
    RENDER_DELAY_S >= 2.0 * SS_INTV_S,
    "render delay must be at least 2 snapshot intervals"
);

/// Gap between snapshot arrivals. If longer than this gets logged.
/// 3 snapshot intervals, so about 2 missing snapshots: 50ms at 60hz, 150ms at
/// 20hz
const GAP_WARN_S: f64 = 3.0 * SS_INTV_S;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct UdpState {
    players: Gd<PlayerStates>,
    localsim: Gd<LocalSim>,
    clock: Clock,
    dbg: StateDebug,
}

#[godot_api]
impl UdpState {
    #[func]
    fn create() -> Gd<Self> {
        let schema = PacketSchema::build(&FIELD_LENGTHS).unwrap();
        Gd::from_init_fn(|_| Self {
            players: Gd::from_object(PlayerStates::new(schema)),
            localsim: Gd::from_object(LocalSim::new()),
            clock: Clock::new(),
            dbg: StateDebug::default(),
        })
    }

    #[func]
    fn players(&self) -> Gd<PlayerStates> { self.players.clone() }

    #[func]
    fn localsim(&self) -> Gd<LocalSim> { self.localsim.clone() }

    /// Takes a whole snapshot packet and applies it: every player's pose,
    /// then what the local sim needs from it (see [`Self::apply_ss`]).
    ///
    /// `arrival_s` is when it arrived
    ///
    /// Returns `false` when the packet was dropped: too short, or not newer
    /// than the last snapshot (a duplicate or a reordered packet).
    #[func]
    fn ingest_ss(&mut self, buf: PackedByteArray, arrival_s: f64) -> bool {
        let Some((tick, records)) = Self::split_ss(buf.as_slice()) else {
            return false;
        };

        let Some(ss_s) = self.clock.accept(tick, arrival_s) else {
            return false;
        };
        self.dbg.ss_wtch.track_gap(arrival_s, ss_s);

        self.apply_ss(records, ss_s);
        true
    }

    /// The moment in the past that should be on screen right now
    #[func]
    fn render_t(&self, now_s: f64) -> f64 { now_s - RENDER_DELAY_S }

    /// Pose to draw remote `sid` at `t`.
    /// Interpolated, moved toward its copy by its blend.
    /// Yaw stays interpolated
    #[func]
    fn remote_pose(&mut self, sid: i64, t: f64) -> PackedFloat32Array {
        let Ok(sid) = u32::try_from(sid) else {
            return PackedFloat32Array::new();
        };

        let t = self.render_t(t);
        let Some(mut pose) = self.players.bind_mut().sample_pose(sid, t)
        else {
            return PackedFloat32Array::new();
        };

        let [x, y, z] = self.toward_copy(sid, [pose.x, pose.y, pose.z]);
        pose.x = x;
        pose.y = y;
        pose.z = z;

        PackedFloat32Array::from(&pose.to_array()[..])
    }

    #[func]
    fn dbg_contact(&self, now_t: f64) {
        let drawn_remotes: Vec<[f32; 3]> = self
            .players
            .bind()
            .remotes_at(self.render_t(now_t))
            .into_iter()
            .map(|(sid, pos)| self.toward_copy(sid, pos))
            .collect();

        let localsim = self.localsim.bind();
        let Some((sim, drawn, copies, k)) = localsim.dbg_contact() else {
            return;
        };

        let sim_d = min_dist(sim, &copies);
        let drawn_d = min_dist(drawn, &drawn_remotes);
        if sim_d.min(drawn_d) > 2.0 * RADIUS + 0.5 {
            return;
        }

        godot_print!(
            "[{}] contact k={} sim_d={:.3} drawn_d={:.3} (touch {:.3})",
            now(),
            k,
            sim_d,
            drawn_d,
            2.0 * RADIUS
        );
    }
}

impl UdpState {
    /// Splits a snapshot packet into its server tick and its records, or
    /// [`None`] when it's too short
    fn split_ss(buf: &[u8]) -> Option<(u16, &[u8])> {
        let &[_, lo, hi] = buf.get(..SS_HEADER_LEN)? else {
            return None;
        };
        Some((u16::from_le_bytes([lo, hi]), buf.get(SS_HEADER_LEN..)?))
    }

    /// Updates every player from the snapshot, then hands the local sim what
    /// it needs from it
    fn apply_ss(&mut self, records: &[u8], ss_s: f64) {
        let (my_server_state, (remote_sids, remotes)) = {
            let mut players = self.players.bind_mut();
            players.apply_ss(records, ss_s);
            (players.take_my_server_state(), players.remotes())
        };

        let mut localsim = self.localsim.bind_mut();
        if let Some(s) = my_server_state {
            localsim.push_my_server_state(s, remote_sids, remotes)
        }
    }

    // @TODO
    //
    // Misleading: it desn't actually move
    //
    /// Moves remote `sid`'s interpolated position toward its copy, by its
    /// blend
    fn toward_copy(&self, sid: u32, pos: [f32; 3]) -> [f32; 3] {
        let Some((r, w)) = self.localsim.bind().remote_drawn(sid) else {
            return pos;
        };
        [
            pos[0] + (r[0] - pos[0]) * w,
            pos[1] + (r[1] - pos[1]) * w,
            pos[2] + (r[2] - pos[2]) * w,
        ]
    }
}

/// Horizontal distance from `p` to the closest of `others`, or infinity
fn min_dist(p: [f32; 3], others: &[[f32; 3]]) -> f32 {
    others
        .iter()
        .map(|o| (o[0] - p[0]).hypot(o[2] - p[2]))
        .fold(f32::INFINITY, f32::min)
}
