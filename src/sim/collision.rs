use super::PlayerState;
use crate::sim::consts::player::RADIUS;

pub const PASSES: usize = 4;
const EPS: f32 = 1e-4;

/// An upright cylinder: feet at `pos[1]`, `h` tall, `r` wide.
///
/// Fits players and round props (trees, posts). Walls and other box shapes
/// don't fit: they would need their own shape and box-vs-cylinder overlap
pub struct Body {
    pub pos: [f32; 3],
    pub h: f32,
    pub r: f32,
}

impl From<&PlayerState> for Body {
    fn from(p: &PlayerState) -> Self {
        Body { pos: p.pos, h: p.height, r: RADIUS }
    }
}

/// How two overlapping bodies should be pushed apart
pub struct Overlap {
    /// Unit (x, z) direction from `a` to `b`
    pub n: [f32; 2],

    /// How far they overlap, in meters
    pub depth: f32,
}

/// [`None`] when they don't overlap, either vertically or on x/z
pub fn overlap(a: &Body, b: &Body) -> Option<Overlap> {
    // No vertical overlap (feet are pos[1], top is pos[1] + height): one
    // body is above the other, so they don't collide
    if a.pos[1] >= b.pos[1] + b.h || b.pos[1] >= a.pos[1] + a.h {
        return None;
    }

    // Offset from a to b on x/z
    let (dx, dz) = (b.pos[0] - a.pos[0], b.pos[2] - a.pos[2]);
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

/// Pushes `body` fully out of every body. The bodies don't move
pub fn push_out(body: &mut Body, bodies: &[Body]) {
    for _ in 0..PASSES {
        let mut moved = false;
        for bod in bodies {
            if let Some(o) = overlap(body, bod) {
                // n points from us to the body, so go the other way
                body.pos[0] -= o.n[0] * o.depth;
                body.pos[2] -= o.n[1] * o.depth;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}
