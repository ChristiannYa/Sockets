//! One player's state (layer 3, see [`crate::gd::udp::state`]): the latest
//! values known about the player, taken from its records

mod record;

use crate::pkt::Seq;
pub use record::{
    PlayerDecodedRecord, PlayerPoseRecord, PlayerRawRecord, PlayerRecord,
};

pub struct PlayerUdpState {
    last_seq: Option<Seq>,

    /// Newest pose from the snapshots, with its time (seconds)
    pose: Option<(f64, PlayerPoseRecord<PlayerDecodedRecord>)>,

    pub vel: [f32; 3],
}

impl PlayerUdpState {
    pub fn new() -> Self {
        PlayerUdpState { last_seq: None, pose: None, vel: [0.0; 3] }
    }

    /// Stores `seq` as the last one applied
    pub fn apply_seq(&mut self, seq: Seq) { self.last_seq = Some(seq); }

    /// Whether `seq` is newer than the last one applied. Always `true` while
    /// none is applied.
    ///
    /// `false` if late or repeated
    pub fn is_seq_newer(&self, seq: Seq) -> bool {
        self.last_seq.is_none_or(|last| seq.is_newer_than(last))
    }

    /// Replaces the player's pose and velocity with the ones from `record`,
    /// as of `t` (seconds)
    pub fn apply_record(
        &mut self,
        record: &PlayerRecord<PlayerDecodedRecord>,
        t: f64,
    ) {
        self.pose = Some((t, record.pose));
        self.vel = record.vel.0;
    }

    /// Whether a pose taken at `t` (seconds, the time of its snapshot) is
    /// newer than the one stored. Always `true` while none is stored.
    ///
    /// `false` if stale or duplicate
    pub fn is_pose_newer(&self, t: f64) -> bool {
        self.pose.is_none_or(|(newest_t, _)| t > newest_t)
    }

    /// Newest pose from the snapshots. `None` until one has carried it
    pub fn pose(&self) -> Option<PlayerPoseRecord<PlayerDecodedRecord>> {
        self.pose.map(|(_, p)| p)
    }
}
