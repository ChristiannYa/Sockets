use crate::sim::{
    consts::{
        CROUCH_HEIGHT, CROUCH_SPEED, DECC, FLOOR_Y, GRAVITY, HEIGHT, JUMP_VEL,
        SPEED, TICK_DT_F32,
    },
    intent::PlayerIntentSim,
    state::PlayerState,
};

pub struct Step<'a> {
    p: &'a mut PlayerState,
    sim_intent: &'a PlayerIntentSim<bool>,
}

impl<'a> Step<'a> {
    pub fn new(
        p: &'a mut PlayerState,
        sim_intent: &'a PlayerIntentSim<bool>,
    ) -> Self {
        Step { p, sim_intent }
    }

    pub fn run(&mut self) {
        self.apply_gravity();

        self.mv_hor_face();
        self.mv_hor_vel();
        self.mv_ver_jump();
        self.mv_ver_crouch();

        self.integrate();
        self.temp_floor();
    }

    fn apply_gravity(&mut self) { self.p.vel[1] -= GRAVITY * TICK_DT_F32; }

    fn mv_hor_vel(&mut self) {
        let (x, z) = wish_dir(
            self.sim_intent.held.x,
            self.sim_intent.held.z,
            self.sim_intent.held.yaw,
        );

        if x.hypot(z) > 0.01 {
            self.p.vel[0] = x * SPEED;
            self.p.vel[2] = z * SPEED;
        } else {
            // Slow the speed down (the length of the velocity), not each
            // axis separately.
            //
            // See `mv_hor_release_keeps_direction`
            let (vx, vz) = (self.p.vel[0], self.p.vel[2]);
            let speed = vx.hypot(vz);

            // Fraction of the speed kept this tick.
            //
            // Multiplying both axes by it keeps their ratio, and so the
            // direction. It's 0 when already stopped (also avoids dividing
            // by 0) or when this tick would brake past 0
            let k = if speed > 0.0 {
                // speed = hypot(5.0, 3.3) = 5.99
                // new   = 5.99 - 0.333    = 5.66
                // k     = 5.66 / 5.99     = 0.944 -> keep 94.4% of the speed
                let new = (speed - DECC * TICK_DT_F32).max(0.0);
                new / speed
            } else {
                0.0 // player stops completely
            };

            self.p.vel[0] = vx * k;
            self.p.vel[1] = vz * k;
        }
    }

    fn mv_hor_face(&mut self) { self.p.yaw = self.sim_intent.held.yaw; }

    fn mv_ver_jump(&mut self) {
        if self.sim_intent.edges.jump && self.p.is_on_floor {
            self.p.vel[1] = JUMP_VEL
        }
    }

    fn mv_ver_crouch(&mut self) {
        if !self.p.is_on_floor {
            return;
        }

        self.p.is_crouching = self.sim_intent.held.is_crouching;
        let dir = if self.p.is_crouching { -1.0 } else { 1.0 };
        let h = self.p.height + dir * CROUCH_SPEED * TICK_DT_F32;
        self.p.height = h.clamp(CROUCH_HEIGHT, HEIGHT);
    }

    fn integrate(&mut self) {
        self.p.pos[0] += self.p.vel[0] * TICK_DT_F32;
        self.p.pos[1] += self.p.vel[1] * TICK_DT_F32;
        self.p.pos[2] += self.p.vel[2] * TICK_DT_F32;
    }

    fn temp_floor(&mut self) {
        if self.p.pos[1] <= FLOOR_Y {
            self.p.pos[1] = FLOOR_Y;
            self.p.vel[1] = 0.0;
            self.p.is_on_floor = true;
        } else {
            self.p.is_on_floor = false;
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
    use crate::sim::{PlayerIntentSimEdges, PlayerIntentSimHeld};

    use super::*;

    fn approx(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }

    #[test]
    fn gravity_spawned_stays_put() {
        let mut p = PlayerState::spawn(3.0, -2.0);
        let inp = PlayerIntentSim::<bool>::default();

        for _ in 0..60 {
            Step::new(&mut p, &inp).run();
        }

        assert_eq!(p.pos, [3.0, FLOOR_Y, -2.0]);
        assert!(p.is_on_floor);
    }

    #[test]
    fn gravity_lands_on_time() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        p.pos[1] = FLOOR_Y + 5.0;
        p.is_on_floor = false;
        let inp = PlayerIntentSim::<bool>::default();

        let mut ticks = 0;
        while !p.is_on_floor && ticks < 1000 {
            Step::new(&mut p, &inp).run();
            ticks += 1;
        }

        // Free fall from 5m at g=30: sqrt(2*5/30) = 0.577s. ~35 ticks
        assert!((34..=37).contains(&ticks), "landed after {ticks} ticks");
        assert_eq!(p.pos[1], FLOOR_Y)
    }

    #[test]
    fn mv_hor_fwd_inp_reaches_full_speed_immediately() {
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
    fn mv_hor_yaw_rotates_movemente() {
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
    fn mv_hor_diagonal_input_is_clamped() {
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
    fn mv_hor_inp_release_stops_in_about_a_third_of_a_second() {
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
    fn mv_hor_face_stores_held_yaw() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld { yaw: 1.2, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        assert!(approx(p.yaw, 1.2));
    }

    #[test]
    fn mv_hor_face_yaw_survives_a_missing_intent() {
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
    fn mv_hor_release_keeps_direction() {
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

    #[test]
    // "Apex": Highest point of a jump
    fn mv_ver_jump_airtime_and_apex() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            edges: PlayerIntentSimEdges { jump: true, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();
        assert!(!p.is_on_floor);

        let mut ticks = 1;
        let mut apex = p.pos[1];
        while !p.is_on_floor && ticks < 200 {
            Step::new(&mut p, &PlayerIntentSim::<bool>::default()).run();
            apex = apex.max(p.pos[1]);
            ticks += 1;
        }

        // Analytic 2*14/30 = 0.93s (56s); this stepping order lands a bit
        // later
        assert!((55..=59).contains(&ticks), "landed after {ticks} ticks");

        // Analytic 14^2/(2*30) = 3.27m; discrete stepping overshoots
        // slightly
        assert!((3.2..=3.5).contains(&apex), "apex was {apex}");
    }

    #[test]
    fn mv_ver_jump_ignored_in_air() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        p.pos[1] = FLOOR_Y + 5.0;
        p.is_on_floor = false;

        let inp = PlayerIntentSim::<bool> {
            edges: PlayerIntentSimEdges { jump: true, ..Default::default() },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        // Only gravity applied: -30 * (1/60)
        assert!(approx(p.vel[1], -0.5));
    }

    #[test]
    fn mv_ver_crouch_takes_ten_ticks() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                is_crouching: true,
                ..Default::default()
            },
            ..Default::default()
        };

        for _ in 0..9 {
            Step::new(&mut p, &inp).run();
        }
        assert!(p.height > CROUCH_HEIGHT + 0.05);

        Step::new(&mut p, &inp).run();
        assert!(approx(p.height, CROUCH_HEIGHT));

        // Further cruching can't go below the minimum
        Step::new(&mut p, &inp).run();
        assert!(approx(p.height, CROUCH_HEIGHT))
    }

    #[test]
    fn mv_ver_crouch_release_regrows() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                is_crouching: true,
                ..Default::default()
            },
            ..Default::default()
        };
        for _ in 0..15 {
            Step::new(&mut p, &inp).run();
        }

        for _ in 0..15 {
            Step::new(&mut p, &PlayerIntentSim::<bool>::default()).run();
        }

        assert!(approx(p.height, HEIGHT));
    }

    #[test]
    fn mv_ver_crouch_ignored_in_air() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        p.pos[1] = FLOOR_Y + 5.0;
        p.is_on_floor = false;
        let inp = PlayerIntentSim::<bool> {
            held: PlayerIntentSimHeld {
                is_crouching: true,
                ..Default::default()
            },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        assert!(approx(p.height, HEIGHT));
    }
}
