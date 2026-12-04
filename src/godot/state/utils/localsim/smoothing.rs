use godot::global::godot_print;

use crate::{
    sim::consts::{TICK_DT_F32, player::SPEED},
    util::now,
};

/// Corrections bigger than this (meters) are snapped instead of smoothed
const SNAP_DIST: f32 = SPEED * TICK_DT_F32 * 10.0;

/// Fraction of the offset kept after each tick.
/// 0.5^(1/8) means the offset halves every 8 ticks.
const DECAY: f32 = 0.917;

/// Below this, the offset is set to zero, so it doesn't shrink forever
const EPS: f32 = 0.001;

pub struct Smoother {
    /// Horizontal only: `[x, z]`. Y is not smoothed, so the render y is the
    /// sim y.
    ///
    /// render pos = sim pos + offset
    ofs: [f32; 2],
}

impl Smoother {
    pub fn new() -> Smoother { Smoother { ofs: [0.0; 2] } }

    /// Takes in the jump of one correction.
    ///
    /// It adds to whatever offset is left from earlier corrections, so two
    /// corrections close together don't throw away the first one's smoothing
    pub fn correct(&mut self, before: [f32; 3], after: [f32; 3]) {
        self.ofs[0] += before[0] - after[0];
        self.ofs[1] += before[2] - after[2];

        // Checked on the total, not this one jump: corrections that pile up
        // past SNAP_DIST snap, so a bad connection shows as a teleport rather
        // than a long slide
        if self.ofs[0].hypot(self.ofs[1]) > SNAP_DIST {
            godot_print!(
                "[{}] SNAP ofs={:.3}",
                now(),
                self.ofs[0].hypot(self.ofs[1])
            );
            self.ofs = [0.0; 2];
        }
    }

    /// Once per tick
    pub fn decay(&mut self) {
        self.ofs = self.ofs.map(|o| o * DECAY);
        if self.ofs[0].hypot(self.ofs[1]) < EPS {
            self.ofs = [0.0; 2];
        }
    }

    /// Where to draw: the sim pos with the horizontal offset added. Y
    /// unchanged
    pub fn apply(&self, pos: [f32; 3]) -> [f32; 3] {
        [pos[0] + self.ofs[0], pos[1], pos[2] + self.ofs[1]]
    }

    /// Drops any offset, e.g. on respawn
    pub fn reset(&mut self) { self.ofs = [0.0; 2]; }
}
