//! One player's groups: fields that haven't been decoded yet, and their
//! decoded counterparts (layer 1, see [`crate::gd::udp::state`])

mod dev;
mod pose;
mod vel;

pub use dev::PlayerDevRecord;
pub use pose::PlayerPoseRecord;
pub use vel::PlayerVelRecord;

/// Which form a record's fields are in
pub trait PlayerFormRecord {
    type Of<T>;
}

/// As read from the wire: every field is a `u32` that a record may not set
pub struct PlayerRawRecord;
impl PlayerFormRecord for PlayerRawRecord {
    type Of<T> = Option<u32>;
}

/// Decoded: each field has its own type
pub struct PlayerDecodedRecord;
impl PlayerFormRecord for PlayerDecodedRecord {
    type Of<T> = T;
}
