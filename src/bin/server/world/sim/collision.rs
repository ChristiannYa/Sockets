use bitp::sim::{
    PlayerState,
    collision::{Body, overlap, relax},
};

/// The **authoritative** collision: after very player has stepped,
/// overlapping pairs are split evenly. **Everyone's real position after a
/// collision comes from here**.
///
/// Clients only send intents, never positions, so their own collision
/// prediction has no effect on this
pub struct Collision<'c> {
    ps: Vec<&'c mut PlayerState>,
}

impl<'c> Collision<'c> {
    pub fn new(ps: Vec<&'c mut PlayerState>) -> Self { Collision { ps } }

    pub fn resolve(&mut self) {
        relax(|| {
            let mut moved = false;
            for j in 1..self.ps.len() {
                let (head, tail) = self.ps.split_at_mut(j);
                let b = &mut *tail[0];
                for a in head.iter_mut() {
                    moved |= split(a, b);
                }
            }
            moved
        });
    }
}

/// Pushes 2 overlapping players apart along the x/z line between them.
/// Returns wether anything moved.
fn split(a: &mut PlayerState, b: &mut PlayerState) -> bool {
    let Some(o) = overlap(&Body::from(&*a), &Body::from(&*b)) else {
        return false;
    };

    let push = o.depth * 0.5;

    a.pos[0] -= o.n[0] * push;
    a.pos[2] -= o.n[1] * push;
    b.pos[0] += o.n[0] * push;
    b.pos[2] += o.n[1] * push;

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitp::sim::{PlayerState, consts::player::RADIUS};

    fn dist(p_a: &PlayerState, p_b: &PlayerState) -> f32 {
        (p_b.pos[0] - p_a.pos[0]).hypot(p_b.pos[2] - p_a.pos[2])
    }

    #[test]
    fn overlapping_pair_is_separated_symmetrically() {
        let mut p_a = PlayerState::spawn(0.0, 0.0);
        let mut p_b = PlayerState::spawn(0.4, 0.0);

        Collision::new(vec![&mut p_a, &mut p_b]).resolve();

        assert!((dist(&p_a, &p_b) - 2.0 * RADIUS).abs() < 1e-3);
        // Midpoint (0.2) is preserved: both moved by the same amount
        assert!((p_a.pos[0] + p_b.pos[0] - 0.4).abs() < 1e-3);
    }

    #[test]
    fn non_overlapping_pair_is_untouched() {
        let mut p_a = PlayerState::spawn(0.0, 0.0);
        let mut p_b = PlayerState::spawn(3.0, 0.0);

        Collision::new(vec![&mut p_a, &mut p_b]).resolve();

        assert_eq!(p_a.pos, [0.0, 0.0, 0.0]);
        assert_eq!(p_b.pos, [3.0, 0.0, 0.0]);
    }

    #[test]
    fn exact_overlap_is_deterministic() {
        let mut p_a = PlayerState::spawn(0.0, 0.0);
        let mut p_b = PlayerState::spawn(0.0, 0.0);

        Collision::new(vec![&mut p_a, &mut p_b]).resolve();

        assert!((p_a.pos[0] + RADIUS).abs() < 1e-3);
        assert!((p_b.pos[0] - RADIUS).abs() < 1e-3);
    }

    #[test]
    fn players_at_different_heights_dont_collide() {
        let mut p_a = PlayerState::spawn(0.0, 0.0);
        let mut p_b = PlayerState::spawn(0.1, 0.0);
        p_b.pos[1] = 5.0; // well above a's head

        Collision::new(vec![&mut p_a, &mut p_b]).resolve();

        assert_eq!(p_a.pos[0], 0.0);
        assert_eq!(p_b.pos[0], 0.1);
    }
}
