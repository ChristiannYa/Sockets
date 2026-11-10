use super::super::consts::{
    CROUCH_HEIGHT, CROUCH_SPEED, HEIGHT, JUMP_VEL, TICK_DT_F32,
};
use super::Step;

pub struct VerticalStep<'s, 'st> {
    s: &'s mut Step<'st>,
}

impl<'s, 'st> VerticalStep<'s, 'st> {
    pub fn new(step: &'s mut Step<'st>) -> VerticalStep<'s, 'st> {
        VerticalStep { s: step }
    }

    pub fn run(&mut self) {
        self.jump();
        self.crouch();
    }

    fn jump(&mut self) {
        if self.s.sim_intent.edges.jump && self.s.p.is_on_floor {
            self.s.p.vel[1] = JUMP_VEL
        }
    }

    fn crouch(&mut self) {
        if !self.s.p.is_on_floor {
            return;
        }

        self.s.p.is_crouching = self.s.sim_intent.held.is_crouching;
        let dir = if self.s.p.is_crouching { -1.0 } else { 1.0 };
        let h = self.s.p.height + dir * CROUCH_SPEED * TICK_DT_F32;
        self.s.p.height = h.clamp(CROUCH_HEIGHT, HEIGHT);
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::{
        PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld,
        PlayerState, Step,
        consts::{CROUCH_HEIGHT, FLOOR_Y, HEIGHT},
        step::tests::approx,
    };

    #[test]
    // "Apex": Highest point of a jump
    fn jump_airtime_and_apex() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        let inp = PlayerIntentSim::<bool> {
            edges: PlayerIntentSimEdges { jump: true },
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
    fn jump_ignored_in_air() {
        let mut p = PlayerState::spawn(0.0, 0.0);
        p.pos[1] = FLOOR_Y + 5.0;
        p.is_on_floor = false;

        let inp = PlayerIntentSim::<bool> {
            edges: PlayerIntentSimEdges { jump: true },
            ..Default::default()
        };

        Step::new(&mut p, &inp).run();

        // Only gravity applied: -30 * (1/60)
        assert!(approx(p.vel[1], -0.5));
    }

    #[test]
    fn crouch_takes_ten_ticks() {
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
    fn crouch_release_regrows() {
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
    fn crouch_ignored_in_air() {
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
