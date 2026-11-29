//! One player's groups: fields that haven't been decoded yet (layer 1, see
//! [`crate::godot::state`])

mod color;
mod dev;
mod pose;
mod vel;

pub use color::RawColor;
pub use dev::RawDev;
pub use pose::RawPose;
pub use vel::RawVel;
