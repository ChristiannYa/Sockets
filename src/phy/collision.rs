use crate::sim::{SimPlayer, consts::player::RADIUS};

/// Max collision passes per tick.
///
/// One push can shove a body into another one, so it repeats until nothing
/// moves. The cap keeps a tight crowd from looping forever: whatever overlap
/// remains is left for the next tick
const PASSES: usize = 4;

/// Distances under this (meters) count as zero.
///
/// - Bodies closerr than `reach` by less than this count as just touching,
///   so float noise doesn't cause tiny pushes that keep every pass "moving"
/// - Centers closer than this have no usable direction between them, so a
///   fixed one is used
const EPS: f32 = 1e-4;

/// An upright cylinder: feet at `pos[1]`, `h` tall, `r` wide.
///
/// Fits players and round props (trees, posts). Walls and other box shapes
/// don't fit: they would need their own shape and box-vs-cylinder overlap
pub struct CollisionBody {
    pub vel: [f32; 3],

    // @TODO
    //
    // Only used to move local copies of other players between snapshots.
    // Check if its needs a relocation
    pub coords: [f32; 3],

    pub h: f32,
    pub r: f32,
}

impl From<&SimPlayer> for CollisionBody {
    fn from(p: &SimPlayer) -> Self {
        CollisionBody { coords: p.pos, vel: p.vel, h: p.height, r: RADIUS }
    }
}

/// How two overlapping bodies should be pushed apart
pub struct Overlap {
    /// Unit (x, z) direction from `a` to `b`
    pub n: [f32; 2],

    /// How far they overlap, in meters
    pub depth: f32,
}

/// `None` when they don't overlap, either vertically or on x/z
pub fn overlap(a: &CollisionBody, b: &CollisionBody) -> Option<Overlap> {
    // No vertical overlap (feet are pos[1], top is pos[1] + height): one
    // body is above the other, so they don't collide
    if a.coords[1] >= b.coords[1] + b.h || b.coords[1] >= a.coords[1] + a.h {
        return None;
    }

    // Offset from a to b on x/z
    let (dx, dz) = (b.coords[0] - a.coords[0], b.coords[2] - a.coords[2]);
    let dist = dx.hypot(dz);

    // Center-to-center distance at which they touch
    let reach = a.r + b.r;

    // Space between bodies
    if dist >= reach - EPS {
        return None;
    }

    // By this point, they overlap vertically and horizontally

    let n = if dist > EPS {
        // Direction from a's center to b's center
        [dx / dist, dz / dist]
    } else {
        // Centers practically on the same spot.
        // Fixed since there is no meaningful "from a to b" direction and
        // keeps the result deterministic
        [1.0, 0.0]
    };

    Some(Overlap { n, depth: reach - dist })
}

/// Runs `pass` until it moves nothing, at most `PASSES` times.
///
/// `pass` returns whether it moved anything
pub fn relax(mut pass: impl FnMut() -> bool) {
    for _ in 0..PASSES {
        if !pass() {
            break;
        }
    }
}

/// Splits every overlapping pair until nothing moves (at most `PASSES`).
/// Order of `bodies` matters for determinism
pub fn resolve(bodies: &mut [CollisionBody]) {
    relax(|| {
        let mut moved = false;
        for j in 1..bodies.len() {
            let (head, tail) = bodies.split_at_mut(j);
            let b = &mut tail[0];
            for a in head.iter_mut() {
                moved |= split(a, b);
            }
        }
        moved
    });
}

/// Pushes two overlapping bodies apart along the x/z line between them.
/// Returns whether anything moved
fn split(a: &mut CollisionBody, b: &mut CollisionBody) -> bool {
    let Some(o) = overlap(a, b) else {
        return false;
    };
    let push = o.depth * 0.5;
    a.coords[0] -= o.n[0] * push;
    a.coords[2] -= o.n[1] * push;
    b.coords[0] += o.n[0] * push;
    b.coords[2] += o.n[1] * push;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(x: f32, z: f32) -> CollisionBody {
        CollisionBody::from(&SimPlayer::spawn(x, z))
    }

    fn dist(a: &CollisionBody, b: &CollisionBody) -> f32 {
        (b.coords[0] - a.coords[0]).hypot(b.coords[2] - a.coords[2])
    }

    #[test]
    fn overlapping_pair_is_separated_symmetrically() {
        let mut bs = [body(0.0, 0.0), body(0.4, 0.0)];

        resolve(&mut bs);

        let [a, b] = &bs;
        assert!((dist(a, b) - 2.0 * RADIUS).abs() < 1e-3);
        // Midpoint (0.2) is preserved: both moved by the same amount
        assert!((a.coords[0] + b.coords[0] - 0.4).abs() < 1e-3);
    }

    #[test]
    fn non_overlapping_pair_is_untouched() {
        let mut bs = [body(0.0, 0.0), body(3.0, 0.0)];

        resolve(&mut bs);

        assert_eq!(bs[0].coords, [0.0, 0.0, 0.0]);
        assert_eq!(bs[1].coords, [3.0, 0.0, 0.0]);
    }

    #[test]
    fn exact_overlap_is_deterministic() {
        let mut bs = [body(0.0, 0.0), body(0.0, 0.0)];

        resolve(&mut bs);

        assert!((bs[0].coords[0] + RADIUS).abs() < 1e-3);
        assert!((bs[1].coords[0] - RADIUS).abs() < 1e-3);
    }

    #[test]
    fn bodies_at_different_heights_dont_collide() {
        let mut bs = [body(0.0, 0.0), body(0.1, 0.0)];
        bs[1].coords[1] = 5.0; // well above a's head

        resolve(&mut bs);

        assert_eq!(bs[0].coords[0], 0.0);
        assert_eq!(bs[1].coords[0], 0.1);
    }
}
