use super::super::super::clog::clog;
use crate::sim::consts::SS_INTV_S;

/// How far the render time (seconds) must be past the newest pose to count as
/// a freez (~1 snapshot interval): 20ms at 60hz, 60ms at 20hz
const FREEZE_MIN_THRESH: f64 = 1.2 * SS_INTV_S;

#[derive(Default)]
pub struct FreezeWatch {
    /// Time (seconds) of the newest pose pushed, on the local clock
    newest_pose: Option<f64>,

    /// Render time when the current freeze began. `None` while smooth.
    t_frozen_since: Option<f64>,
}

impl FreezeWatch {
    /// A pose taken at `t` (local clock) was pushed
    pub fn on_push(&mut self, t: f64) { self.newest_pose = Some(t); }

    /// Logs once when the render time passes the newest snapshot (no more
    /// data to play) and once when it recovers.
    pub fn on_sample(&mut self, t: f64) {
        let Some(newest_pose) = self.newest_pose else {
            return;
        };

        // Seconds
        let t_past = t - newest_pose;

        match (self.t_frozen_since, t_past > FREEZE_MIN_THRESH) {
            (None, true) => {
                self.t_frozen_since = Some(t);
                clog!(
                    "FREEZE: render {:.0}ms past the newest",
                    t_past * 1000.0
                );
            }
            (Some(since), false) => {
                self.t_frozen_since = None;
                clog!("UNFROZEN: after {:.0}ms", (t - since) * 1000.0);
            }
            _ => {}
        }
    }
}
