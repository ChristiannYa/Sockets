use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct PresPose {
    pub coords: [f32; 3],
    pub yaw: f32,
}

impl PresPose {
    pub fn to_array(self) -> [f32; idx::STRIDE] {
        let mut a = [0.0; idx::STRIDE];
        a[idx::X] = self.coords[0];
        a[idx::Y] = self.coords[1];
        a[idx::Z] = self.coords[2];
        a[idx::YAW] = self.yaw;
        a
    }

    /// Slide from `older` to `newer`, `w` being the fraction of the way (0..1)
    pub fn blend(older: Self, newer: Self, w: f32) -> Self {
        PresPose {
            coords: std::array::from_fn(|idx| {
                lerp(older.coords[idx], newer.coords[idx], w)
            }),
            yaw: lerp_angle(older.yaw, newer.yaw, w),
            // A bool can't be blended, so hold the older value until the
            // newer sample's time arrives
            // is_condition: older.is_condition,
        }
    }
}

fn lerp(from: f32, to: f32, w: f32) -> f32 { from + (to - from) * w }

/// Take the shortest way around the circle
fn lerp_angle(from: f32, to: f32, w: f32) -> f32 {
    let diff = (to - from) % TAU;
    let dist = (2.0 * diff) % TAU - diff;
    from + dist * w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_takes_shortest_path() {
        // 350deg -> 10deg should pass through 0, not 180
        let a = 350f32.to_radians();
        let b = 10f32.to_radians();
        let mid = lerp_angle(a, b, 0.5);
        assert!(mid.cos() > 0.99, "mid = {mid}");
    }
}

/// Godot reads the pose array with these
mod idx {
    use godot::prelude::{GodotClass, godot_api};

    /// Floats per pose (x, y, z, yaw, ...).
    pub const STRIDE: usize = 4;

    pub const X: usize = 0;
    pub const Y: usize = 1;
    pub const Z: usize = 2;
    pub const YAW: usize = 3;

    #[derive(GodotClass)]
    #[class(base = Object, no_init, rename = RsPlayerPoseIdx)]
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
}
