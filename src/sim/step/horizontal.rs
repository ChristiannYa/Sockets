use super::super::consts::{
    TICK_DT_F32,
    player::{DECC, SPEED},
};
use super::Step;

pub struct HorizontalStep<'s, 'st> {
    s: &'s mut Step<'st>,
}

impl<'s, 'st> HorizontalStep<'s, 'st> {
    pub fn new(step: &'s mut Step<'st>) -> HorizontalStep<'s, 'st> {
        HorizontalStep { s: step }
    }

    pub fn run(&mut self) {
        self.face();
        self.vel();
    }

    fn face(&mut self) { self.s.p.yaw = self.s.sim_intent.held.yaw; }

    fn vel(&mut self) {
        let (x, z) = wish_dir(
            self.s.sim_intent.held.x,
            self.s.sim_intent.held.z,
            self.s.sim_intent.held.yaw,
        );

        if x.hypot(z) > 0.01 {
            self.s.p.vel[0] = x * SPEED;
            self.s.p.vel[2] = z * SPEED;
        } else {
            // Decelerate along the current direction, not per axis: per-axis
            // bends diagonal stops

            let (vx, vz) = (self.s.p.vel[0], self.s.p.vel[2]);
            let speed = vx.hypot(vz);

            // Fraction of the speed kept this tick.
            //
            // Multiplying both axes by it keeps their ratio, and so the
            // direction
            let k = if speed > 0.0 {
                // speed = hypot(5.0, 3.3) = 5.99
                // new   = 5.99 - 0.333    = 5.66
                // k     = 5.66 / 5.99     = 0.944 -> keep 94.4% of the speed
                let new = (speed - DECC * TICK_DT_F32).max(0.0);
                new / speed
            } else {
                0.0 // player stops completely
            };

            self.s.p.vel[0] = vx * k;
            self.s.p.vel[2] = vz * k;
        }
    }
}

fn wish_dir(x: f32, z: f32, yaw: f32) -> (f32, f32) {
    let mag = x.hypot(z);

    let (x, z) = if mag > 1.0 { (x / mag, z / mag) } else { (x, z) };

    let (yaw_sin, yaw_cos) = yaw.sin_cos();
    (yaw_cos * x + yaw_sin * z, -yaw_sin * x + yaw_cos * z)
}

// fn move_toward(from: f32, to: f32, delta: f32) -> f32 {
//     if (to - from).abs() <= delta {
//         to
//     } else {
//         from + (to - from).signum() * delta
//     }
// }

#[cfg(test)]
mod tests {
    use crate::sim::{
        PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld,
        PlayerState, Step, consts::TICK_DT_F32, step::tests::approx,
    };

    #[test]
    fn fwd_inp_reaches_full_speed_immediately() {
        let mut p = PlayerState::spawn(0.0, 0.0);

        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                // In Godot, "forward" is -z
                z: -1.0,
                ..Default::default()
            },
            edges: PlayerIntentSimEdges { ..Default::default() },
        };

        Step::new(&mut p, &inp).run();

        assert!(approx(p.vel[2], -6.0));
        assert!(approx(p.pos[2], -6.0 * TICK_DT_F32));
    }

    #[test]
    fn yaw_rotates_movemente() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                z: -1.0,
                yaw: std::f32::consts::FRAC_PI_2,
                ..Default::default()
            },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        // Facing +90deg around y, "forward" points along -x
        assert!(approx(p.vel[0], -6.0));
        assert!(approx(p.vel[2], 0.0));
    }

    #[test]
    fn diagonal_input_is_clamped() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld { x: 1.0, z: 1.0, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        let speed = (p.vel[0].powi(2) + p.vel[2].powi(2)).sqrt();
        assert!(approx(speed, 6.0), "speed was {speed}");
    }

    #[test]
    fn inp_release_stops_in_about_a_third_of_a_second() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld { z: -1.0, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        let mut ticks = 0;
        while p.vel[2] != 0.0 && ticks < 100 {
            Step::new(&mut p, &PlayerIntentSim::<bool>::default()).run();
            ticks += 1;
        }

        // 6 / 20 = 0.3s = 18 ticks
        assert!((17..=19).contains(&ticks), "stopped after {ticks} ticks");
    }

    #[test]
    fn face_stores_held_yaw() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld { yaw: 1.2, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        assert!(approx(p.yaw, 1.2));
    }

    #[test]
    fn face_yaw_survives_a_missing_intent() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld { yaw: 1.2, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();
        Step::new(&mut p, &inp.held_only()).run();

        assert!(approx(p.yaw, 1.2));
    }

    #[test]
    fn release_keeps_direction() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                z: -1.0,
                yaw: 0.4,
                ..Default::default()
            },
            ..Default::default()
        };
        Step::new(&mut p, &inp).run();
        let dir = p.vel[2].atan2(p.vel[0]);

        while p.vel[0] != 0.0 || p.vel[2] != 0.0 {
            Step::new(&mut p, &PlayerIntentSim::<bool>::default()).run();
            if p.vel[0] != 0.0 || p.vel[2] != 0.0 {
                assert!(
                    approx(p.vel[2].atan2(p.vel[0]), dir),
                    "direction bent"
                );
            }
        }
    }
}
