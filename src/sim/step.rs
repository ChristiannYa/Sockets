mod horizontal;
mod vertical;

use super::{
    consts::{TICK_DT_F32, player::GRAVITY, world::FLOOR_Y},
    intent::PlayerIntentSim,
    state::PlayerState,
};
use horizontal::HorizontalStep;
use vertical::VerticalStep;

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
        HorizontalStep::new(self).run();
        VerticalStep::new(self).run();
        self.integrate();
        self.temp_floor();
    }

    fn apply_gravity(&mut self) { self.p.vel[1] -= GRAVITY * TICK_DT_F32; }

    fn integrate(&mut self) {
        self.p.pos[0] += self.p.vel[0] * TICK_DT_F32;
        self.p.pos[1] += self.p.vel[1] * TICK_DT_F32;
        self.p.pos[2] += self.p.vel[2] * TICK_DT_F32;
    }

    // @TODO
    //
    // When terrain replaces the flat floor, the local sim's `advance` fn
    // needs the same change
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

#[cfg(test)]
mod tests {
    use super::*;

    pub fn approx(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }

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
}
