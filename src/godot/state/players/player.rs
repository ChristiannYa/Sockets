//! One player's state (layer 3, see [`crate::godot::state`]).
//!
//! It is what this client know about one player: its records are decoded
//! ([`PlayerDelta`]), partial fields are merged ([`raw`]) and its pose
//! history is kept ([`pose`])

mod delta;
mod pose;
mod raw;

use crate::pkt::Seq;
pub use delta::PlayerDelta;
pub use pose::PoseSample;
use pose::PoseTrack;
use raw::RawColor;

pub struct PlayerDev {
    pub sid: u32,
    pub seq: Option<Seq>,
    pub simed_seq: Option<Seq>,
    pub im_new: bool,
}

pub struct PlayerState {
    pub pose: PoseTrack,
    pub color: RawColor,
    last_seq: Option<Seq>,
}

impl PlayerState {
    pub fn new() -> Self {
        PlayerState {
            pose: PoseTrack::new(),
            color: RawColor::default(),
            last_seq: None,
        }
    }

    /// Whether a record with this sequence number should be applied.
    ///
    /// Records without one are always applied. Otherwise the record must be
    /// newer than the last one applied, so late or repeated packets get
    /// dropped.
    pub fn apply_seq(&mut self, seq: Option<Seq>) -> bool {
        let Some(seq) = seq else {
            return true;
        };

        if self
            .last_seq
            .is_some_and(|last| !seq.is_newer_than(last))
        {
            return false;
        }

        self.last_seq = Some(seq);
        true
    }
}
