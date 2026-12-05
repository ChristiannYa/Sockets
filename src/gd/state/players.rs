//! Every player's state, by session id (layer 4, see [`super`])

mod debug;
mod player;
mod records;

use super::GAP_WARN_S;
use crate::{
    bits::{DecodeType, PacketSchema},
    pkt::Seq,
    sim::{
        collision::Body,
        consts::player::{HEIGHT, RADIUS},
    },
};
use debug::PlayersStateDbg;
use godot::prelude::{
    GodotClass, PackedByteArray, PackedFloat32Array, PackedInt32Array,
    godot_api,
};
use player::{PlayerDelta, PlayerState, PoseSample};
use std::collections::HashMap;

/// What the newest snapshot said about the local player, as one consistent
/// union for the predictor to reconcile against. Handed over once, see
/// [`PlayerStates::take_my_server_state`]
pub struct MyServerState {
    pub simed_seq: Seq,
    pub pose: PoseSample,
    pub vel: (f32, f32, f32),
}

/// State of every player, by session id
#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct PlayerStates {
    schema: PacketSchema,
    players: HashMap<u32, PlayerState>,
    my_sid: Option<u32>,
    my_server_state: Option<MyServerState>,
    dbg: PlayersStateDbg,
}

#[godot_api]
impl PlayerStates {
    pub fn new(schema: PacketSchema) -> Self {
        PlayerStates {
            schema,
            players: HashMap::new(),
            my_sid: None,
            my_server_state: None,
            dbg: PlayersStateDbg::default(),
        }
    }

    /// This player's own session id, or -1 until the server has sent it
    #[func]
    pub fn my_sid(&self) -> i64 { self.my_sid.map_or(-1, i64::from) }

    /// Session ids of every player seen so far
    #[func]
    pub fn sids(&self) -> PackedInt32Array {
        let sids: Vec<i32> =
            self.players.keys().map(|&sid| sid as i32).collect();
        PackedInt32Array::from(sids.as_slice())
    }

    /// Reads a Data packet and updates the player's fixed data it carries.
    ///
    /// `buf` is `[PacketKind::Data, DecodeType]` followed by one record
    /// (single) or a records buffer (batch, layout in [`records::split`]).
    ///
    /// Poses are not taken from these records: they have no snapshot time,
    /// so only snapshots feed the pose history.
    ///
    /// Malformed records and records without a session id are skipped.
    #[func]
    pub fn ingest_data(&mut self, buf: PackedByteArray) {
        let bytes = buf.as_slice();
        let (Some(&decode_type), Some(body)) = (bytes.get(1), bytes.get(2..))
        else {
            return;
        };

        if decode_type == DecodeType::Single as u8 {
            self.apply_delta(body);
        } else if decode_type == DecodeType::Batch as u8 {
            for record in records::split(body) {
                self.apply_delta(record);
            }
        }
    }

    #[func]
    fn sample(&mut self, sid: i64, t: f64) -> PackedFloat32Array {
        self.dbg.frzw.on_sample(t);
        pose_to_array(
            u32::try_from(sid)
                .ok()
                .and_then(|sid| self.sample_pose(sid, t)),
        )
    }

    #[func]
    fn latest(&mut self, sid: i64) -> PackedFloat32Array {
        self.dbg.frzw.on_latest();
        pose_to_array(
            u32::try_from(sid)
                .ok()
                .and_then(|sid| self.players.get(&sid)?.pose.latest()),
        )
    }

    #[func]
    pub fn forget(&mut self, sid: i64) {
        if let Ok(sid) = u32::try_from(sid) {
            self.players.remove(&sid);
        }
    }
}

fn pose_to_array(pose: Option<PoseSample>) -> PackedFloat32Array {
    pose.map(|p| PackedFloat32Array::from(&p.to_array()[..]))
        .unwrap_or_default()
}

impl PlayerStates {
    fn apply_delta(&mut self, record: &[u8]) {
        let Some(delta) = PlayerDelta::read(&self.schema, record) else {
            return;
        };

        let Some(dev) = delta.dev.decode() else {
            return;
        };

        if dev.im_new {
            self.my_sid = Some(dev.sid)
        }

        let player = self
            .players
            .entry(dev.sid)
            .or_insert_with(PlayerState::new);

        if !player.should_seq_apply(dev.seq) {}
    }

    /// Updates each player's pose from a records buffer (layout in
    /// [`records::split`]).
    ///
    /// `t_s` is the time of the poses decoded from it. [`Self::sample`] looks
    /// poses up on that same clock.
    ///
    /// Malformed records and records without a session id are skipped.
    pub fn apply_ss(&mut self, records_buf: &[u8], t_s: f64) {
        self.dbg.frzw.on_ss(t_s);

        for record in records::split(records_buf) {
            let Some(delta) = PlayerDelta::read(&self.schema, record) else {
                continue;
            };

            let Some(dev) = delta.dev.decode() else {
                continue;
            };

            let player = self
                .players
                .entry(dev.sid)
                .or_insert_with(PlayerState::new);

            let pose = player.pose.apply(&delta.pose, t_s);
            let vel = delta.vel.decode();

            // Only when the pose was pushed, so vel and pose.latest()
            // describe the same server tick
            if pose.is_some()
                && let Some((x, y, z)) = vel
            {
                player.vel = [x, y, z];
            }

            if Some(dev.sid) == self.my_sid
                && let (Some(pose), Some(simed_seq), Some(vel)) =
                    (pose, dev.simed_seq, vel)
            {
                self.my_server_state =
                    Some(MyServerState { simed_seq, vel, pose })
            }
        }
    }

    /// Hand over the newest server state of the local player, and clears it.
    ///
    /// The predictor asks every client tick, but a snapshot arrives only now
    /// and then. Clearing on read makes each snapshot reconcile exactly once:
    /// [`None`] means "nothing new, keep predicting", so a stale snapshot is
    /// never rebased onto again.
    ///
    /// If several snapshots arrive between two asks, only the newest is kept
    pub fn take_my_server_state(&mut self) -> Option<MyServerState> {
        self.my_server_state.take()
    }

    // @TODO
    //
    // Why not return Vec<(u32, Body)>
    //
    /// Every other player's newest known [`Body`], sorted by sid, with their
    /// sids in the same order
    pub fn remotes(&self) -> (Vec<u32>, Vec<Body>) {
        // We can't tell which player is us until our own sid is known, and
        // colliding with our own snapshot would push us around
        let Some(me) = self.my_sid else {
            return (Vec::new(), Vec::new());
        };

        let mut remotes: Vec<(u32, Body)> = self
            .players
            .iter()
            .filter(|(sid, _)| **sid != me)
            .filter_map(|(sid, p)| Some((*sid, p.pose.latest()?, p.vel)))
            // Snapshots carry no height yet: everyone is standing
            .map(|(sid, sn, vel)| {
                (
                    sid,
                    Body {
                        pos: [sn.x, sn.y, sn.z],
                        vel,
                        h: HEIGHT,
                        r: RADIUS,
                    },
                )
            })
            .collect();
        remotes.sort_unstable_by_key(|(sid, _)| *sid);
        remotes.into_iter().unzip()
    }

    /// Every other player's interpolated position at `t`, with its sid
    pub fn remotes_at(&self, t: f64) -> Vec<(u32, [f32; 3])> {
        let Some(me) = self.my_sid else {
            return Vec::new();
        };
        self.players
            .iter()
            .filter(|(sid, _)| **sid != me)
            .filter_map(|(sid, p)| Some((*sid, p.pose.at(t)?)))
            .map(|(sid, s)| (sid, [s.x, s.y, s.z]))
            .collect()
    }

    /// [`PoseSample`] of `sid` at `t` from the snapshots (interpolated), as
    /// [`Self::sample`] draws it
    pub fn sample_pose(&mut self, sid: u32, t: f64) -> Option<PoseSample> {
        self.dbg.frzw.on_sample(t);
        self.players.get(&sid)?.pose.at(t)
    }
}
