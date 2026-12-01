//! Godot reads the pose array with these

use godot::prelude::{GodotClass, godot_api};

/// Floats per pose (x, y, z, yaw, ...).
pub const STRIDE: usize = 4;

pub const X: usize = 0;
pub const Y: usize = 1;
pub const Z: usize = 2;
pub const YAW: usize = 3;

#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct PlayerPoseIdx;

#[rustfmt::skip]
#[godot_api]
impl PlayerPoseIdx {
    #[constant] const X: i64 = X as i64;
    #[constant] const Y: i64 = Y as i64;
    #[constant] const Z: i64 = Z as i64;
    #[constant] const YAW: i64 = YAW as i64;

    #[constant] const STRIDE: i64 = STRIDE as i64;
}
