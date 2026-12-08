pub mod collision;

use crate::sim::consts::{TICK_DT_F32, player::GRAVITY, world::FLOOR_Y};

pub fn apply_gravity(vel: &mut [f32; 3]) { vel[1] -= GRAVITY * TICK_DT_F32; }

pub fn integrate(pos: &mut [f32; 3], vel: &[f32; 3]) {
    pos[0] += vel[0] * TICK_DT_F32;
    pos[1] += vel[1] * TICK_DT_F32;
    pos[2] += vel[2] * TICK_DT_F32;
}

/// Returns whether `pos` is on the floor
pub fn clamp_floor(pos: &mut [f32; 3], vel: &mut [f32; 3]) -> bool {
    if pos[1] <= FLOOR_Y {
        pos[1] = FLOOR_Y;
        vel[1] = 0.0;
        true
    } else {
        false
    }
}
