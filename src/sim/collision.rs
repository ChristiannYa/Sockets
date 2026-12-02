use super::PlayerState;
use crate::sim::consts::player::DIAM;

pub const PASSES: usize = 4;
const EPS: f32 = 1e-4;

pub struct Object {
    pub pos: [f32; 3],
    pub h: f32,
}

impl From<&PlayerState> for Object {
    fn from(p: &PlayerState) -> Self { Object { pos: p.pos, h: p.height } }
}

/// How two overlapping players should be pushed apart
pub struct Overlap {
    /// Unit (x, z) direction from `a` to `b`
    pub n: [f32; 2],

    /// How far they overlap, in meters
    pub depth: f32,
}

/// [`None`] when they don't overlap, either vertically or on x/z
pub fn overlap(a: &Object, b: &Object) -> Option<Overlap> {
    // No vertical overlap (feet are pos[1], top is pos[1] + height): one
    // player is above the other, so they don't collide
    if a.pos[1] >= b.pos[1] + b.h || b.pos[1] >= a.pos[1] + a.h {
        return None;
    }

    // Offset from a to b on x/z
    let (dx, dz) = (b.pos[0] - a.pos[0], b.pos[2] - a.pos[2]);
    let dist = dx.hypot(dz);

    // Space between players
    if dist >= DIAM - EPS {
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

    Some(Overlap { n, depth: DIAM - dist })
}

/// Pushes `pos` fully out of every object. The objects don't move
pub fn push_out(pos: &mut [f32; 3], h: f32, objects: &[Object]) {
    for _ in 0..PASSES {
        let mut moved = false;
        for obj in objects {
            let me = Object { pos: *pos, h };
            if let Some(o) = overlap(&me, obj) {
                // n points from us to the object, so go the other way
                pos[0] -= o.n[0] * o.depth;
                pos[2] -= o.n[1] * o.depth;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}
