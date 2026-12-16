//! Debug logging for stalls: notices when snapshots stop arriving

use super::{super::super::super::super::clog::clog, GAP_WARN_S};
use std::time::Instant;

#[derive(Default)]
pub struct StallWatch {
    /// When the newest snapshot was applied
    last_ss_at: Option<Instant>,

    /// When [`Self::on_frame`] last ran
    last_frame_at: Option<Instant>,

    /// A STALL line was already logged for the current silence
    stall_logged: bool,
}

impl StallWatch {
    /// A snapshot was just applied.
    pub fn on_ss(&mut self) {
        self.last_ss_at = Some(Instant::now());
        self.stall_logged = false;
    }

    /// Logs once, while it is happening, when no snapshot has arrived for
    /// longer than [`GAP_WARN_S`], along with how long ago the previous
    /// frame was.
    pub fn on_frame(&mut self) {
        let now = Instant::now();
        let frame_gap_s = self
            .last_frame_at
            .replace(now)
            .map(|prev| now.duration_since(prev).as_secs_f64());

        let Some(ss_at) = self.last_ss_at else {
            return;
        };
        let since_ss_s = now.duration_since(ss_at).as_secs_f64();

        if since_ss_s > GAP_WARN_S && !self.stall_logged {
            self.stall_logged = true;
            clog!(
                "STALL: no ss for {:.0}ms and counting (last frame took {:.0}ms)",
                since_ss_s * 1000.0,
                frame_gap_s.unwrap_or(0.0) * 1000.0
            );
        }
    }
}
