//! Where players are drawn, as opposed to where they are.
//!
//! Remote players: the server sends every player's pose in snapshots 60
//! times a second. Drawing each pose as it arrives would look jittery, so
//! poses are kept with their time and the game asks for the pose at a moment
//! slightly in the past, blended between the two snapshots around that
//! moment.
//!
//! The local player: when the server corrects it, the jump is eased in over
//! a few ticks instead of drawn at once ([`Smoother`]).

mod history;
mod pose;
mod smoothing;

use crate::sim::consts::SS_INTV_S;
pub use history::PresPoseHistories;
pub use pose::PresPose;
pub use smoothing::PresSmoother;

/// Extra lag added on purpose so jitter does not starve interpolation,
/// causing player freezes.
///
/// Time-based: jitter in ms doesn't depend on the snapshot rate. Needs to
/// stay >= ~2 snapshot intervals, one is for the regular interval and the
/// second is so that losing a single snapshot doesn't starve the
/// interpolation.
///
/// Drawing at `T = now - delay` needs the snapshot right AFTER `T` to have
/// arrived by `now`. If it hasn't, there's nothing to interpolate toward
/// ("starved") and the player freezes at its last pose:
///
/// ```text
/// S5 arrived:   S4 ------ S5 ------ S6
///                  ^T     ^ interpolate S4 -> S5, smooth
///
/// S5 lost:      S4 ------ S5 ------ S6
///                  ^T     X         ^ the next "after" snapshot is 2
///                                     intervals past T and must arrive by
///                                     `now`, else: starved, freeze
/// ```
pub const RENDER_DELAY_S: f64 = 0.100;
const _: () = assert!(
    RENDER_DELAY_S >= 2.0 * SS_INTV_S,
    "render delay must be at least 2 snapshot intervals"
);

/// The moment in the past (in seconds) that should be on screen right now
pub fn render_t(t: f64) -> f64 { t - RENDER_DELAY_S }
