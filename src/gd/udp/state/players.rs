//! Every player's state, by session id (layer 4, see [`super`])

mod debug;
mod player;

use super::GAP_WARN_S;
use crate::{
    phy::collision::CollisionBody,
    sim::{
        consts::player::{HEIGHT, RADIUS},
        predict::LocalAckedState,
    },
};
use debug::PlayersStateDbg;
use godot::prelude::GodotClass;
use player::PlayerUdpState;
pub use player::{
    PlayerDecodedRecord, PlayerPoseRecord, PlayerRawRecord, PlayerRecord,
};
use std::collections::{HashMap, VecDeque};

/// Most poses [`PlayerUdpStates::new_poses`] holds.
/// Nothing takes them until a remote player is drawn, so this bounds them
/// meanwhile
const NEW_POSES_CAP: usize = 256;

/// State of every player, by session id
#[derive(GodotClass)]
#[class(base = RefCounted, no_init, rename = RsPlayerUdpStates)]
pub struct PlayerUdpStates {
    debug: PlayersStateDbg,

    /// Every player seen so far, by session id
    players: HashMap<u32, PlayerUdpState>,

    /// Our own session id. `None` until the server has sent it
    my_sid: Option<u32>,

    /// Our newest acked state, with every other player's body as of the same
    /// snapshot
    ///
    my_ack: Option<(LocalAckedState, Vec<CollisionBody>)>,

    /// Other players' poses from the snapshot, not taken yet, oldest first,
    /// and with their sid and time
    new_poses: VecDeque<(u32, f64, PlayerPoseRecord<PlayerDecodedRecord>)>,
}

impl PlayerUdpStates {
    pub fn new() -> Self {
        PlayerUdpStates {
            debug: PlayersStateDbg::default(),
            players: HashMap::new(),
            my_sid: None,
            my_ack: None,
            new_poses: VecDeque::new(),
        }
    }

    /// Our own session id. `None` until the server has sent it
    pub fn my_sid(&self) -> Option<u32> { self.my_sid }

    /// Every other player's session id.
    ///
    /// Empty until our own sid is known. Players are added from snapshots,
    /// which carry every player (us included), so until then our own sid
    /// can't be told apart from the others.
    pub fn remote_sids(&self) -> Vec<u32> {
        let Some(me) = self.my_sid else {
            return Vec::new();
        };
        self.players
            .keys()
            .copied()
            .filter(|&sid| sid != me)
            .collect()
    }

    /// Logs once when no snapshot has arrived for a while
    pub fn watch_stall(&mut self) { self.debug.stall.on_frame(); }

    /// Updates each player's pose from a records buffer.
    /// `t` (in seconds) is the time of the poses decoded from it.
    ///
    /// Malformed records are skipped.
    pub fn apply_ss(
        &mut self,
        records: impl IntoIterator<Item = PlayerRecord<PlayerRawRecord>>,
        t: f64,
    ) {
        self.debug.stall.on_ss();

        let mut acked = None;

        for r in records {
            if let Some(a) = self.apply_ss_record(&r, t) {
                acked = Some(a);
            }
        }

        if let Some(a) = acked {
            self.my_ack = Some((a, self.remotes()));
        }
    }

    /// Applies one snapshot record to the player it's about (created if
    /// new), as of `t` (in seconds).
    /// When that player is us, it keeps what it now holds as the acked
    /// state, else it queues its pose for [`Self::take_new_poses`]
    ///
    /// Malformed records are skipped.
    fn apply_ss_record(
        &mut self,
        record: &PlayerRecord<PlayerRawRecord>,
        t: f64,
    ) -> Option<LocalAckedState> {
        let dec = record.decode()?;

        let player = self
            .players
            .entry(dec.dev.sid)
            .or_insert_with(PlayerUdpState::new);

        if !player.is_pose_newer(t) {
            return None;
        }

        player.apply_record(&dec, t);
        let pose = dec.pose;

        // Until our own sid is known, any pose could be ours (see
        // `remote_sids`), so none is queued
        let me = self.my_sid?;
        if dec.dev.sid != me {
            self.q_new_pose(dec.dev.sid, t, pose);
            return None;
        }

        Some(LocalAckedState {
            seq: dec.dev.simed_seq?,
            coords: pose.coords,
            yaw: pose.yaw,
            vel: player.vel,
        })
    }

    /// Updates the players from a Data packet's body.
    ///
    /// Poses are not taken from these records: they have no snapshot time,
    /// so poses only come from snapshots
    ///
    /// Malformed records are skipped
    pub fn apply_data(
        &mut self,
        records: impl IntoIterator<Item = PlayerRecord<PlayerRawRecord>>,
    ) {
        for rec in records {
            let Some(dev) = rec.dev.decode() else {
                continue;
            };

            let player = self
                .players
                .entry(dev.sid)
                .or_insert_with(PlayerUdpState::new);

            if dev.im_new {
                self.my_sid = Some(dev.sid)
            }

            if let Some(seq) = dev.seq
                && player.is_seq_newer(seq)
            {
                player.apply_seq(seq);
            }
        }
    }

    /// Hand over the newest server acked state of the local player, along
    /// wit the orher players' bodies from the same snapshot, and clears it.
    ///
    /// The predictor asks every client tick, but a snapshot arrives only now
    /// and then. Clearing on read makes each snapshot reconcile exactly
    /// once: `None` means "nothing new, keep predicting", so a stale
    /// snapshot is never rebased onto again.
    ///
    /// If several snapshots arrive between two asks, only the newest is kept
    pub fn take_my_ack(
        &mut self,
    ) -> Option<(LocalAckedState, Vec<CollisionBody>)> {
        self.my_ack.take()
    }

    /// Every other player's newest known [`Body`], sorted by sid
    pub fn remotes(&self) -> Vec<CollisionBody> {
        // We can't tell which player is us until our own sid is known, and
        // colliding with our own snapshot would push us around
        let Some(me) = self.my_sid else {
            return Vec::new();
        };

        let mut remotes: Vec<(u32, CollisionBody)> = self
            .players
            .iter()
            .filter(|(sid, _)| **sid != me)
            .filter_map(|(sid, p)| Some((*sid, p.pose()?, p.vel)))
            // Snapshots carry no height yet: everyone is standing
            .map(|(sid, sn, vel)| {
                (
                    sid,
                    CollisionBody {
                        coords: sn.coords,
                        vel,
                        h: HEIGHT,
                        r: RADIUS,
                    },
                )
            })
            .collect();
        remotes.sort_unstable_by_key(|(sid, _)| *sid);
        remotes.into_iter().map(|(_, b)| b).collect()
    }

    /// Newest pose of `sid` from the snapshots. `None` when no snapshot
    /// has carried it yet
    pub fn pose(
        &self,
        sid: u32,
    ) -> Option<PlayerPoseRecord<PlayerDecodedRecord>> {
        self.players.get(&sid)?.pose()
    }

    /// Queues another player's pose for [`Self::take_new_poses`].
    /// When full, the oldest one is dropped
    fn q_new_pose(
        &mut self,
        sid: u32,
        t: f64,
        pose: PlayerPoseRecord<PlayerDecodedRecord>,
    ) {
        if self.new_poses.len() >= NEW_POSES_CAP {
            self.new_poses.pop_front();
        }
        self.new_poses.push_back((sid, t, pose));
    }

    /// Hands over every other player's pose from the snapshots since the
    /// last call, oldest first, with its sid and time (seconds), and clears
    /// them
    pub fn take_new_poses(
        &mut self,
    ) -> VecDeque<(u32, f64, PlayerPoseRecord<PlayerDecodedRecord>)> {
        std::mem::take(&mut self.new_poses)
    }
}
