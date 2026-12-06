use bitp::sim::consts::SIM_HZ;

use crate::slog::slog;

/// Pops in a row without a queued intent before it gets a log line
const DRY_QUEUES_WARN: u32 = 1;

/// Ticks between two queue length lines (1 s)
const LEN_REPORT_TICKS: u32 = SIM_HZ;

pub struct PlayerIntentQueueDbg {
    /// Ticks in a row where the queue was empty
    dry_queues: u32,

    /// Owner's sid, only for the log lines
    pub sid: u32,

    // @TODO
    //
    // Wrap in struct for decouple
    //
    /// Intents left in the queue after each pop, over the current window
    len_ticks: u32,
    len_sum: u32,
    len_min: usize,
    len_max: usize,

    /// Intents thrown away because the queue was full, over the window
    dropped: u32,
}

impl PlayerIntentQueueDbg {
    pub fn new() -> PlayerIntentQueueDbg {
        PlayerIntentQueueDbg {
            dry_queues: 0,
            sid: 0,
            len_ticks: 0,
            len_sum: 0,
            len_min: usize::MAX,
            len_max: 0,
            dropped: 0,
        }
    }

    pub fn on_overflow(&mut self) { self.dropped += 1; }

    /// Called once per tick, after the popup, with whjat is still queued:
    /// how many ticks the newest intent will still wait
    pub fn on_tick_len(&mut self, len: usize) {
        self.len_ticks += 1;
        self.len_sum += len as u32;
        self.len_min = self.len_min.min(len);
        self.len_max = self.len_max.max(len);

        if self.len_ticks < LEN_REPORT_TICKS {
            return;
        }

        slog!(
            "queue sid={} waiting min={} avg={:.1} max={} dropped={}",
            self.sid,
            self.len_min,
            self.len_sum as f32 / self.len_ticks as f32,
            self.len_max,
            self.dropped
        );

        self.len_ticks = 0;
        self.len_sum = 0;
        self.len_min = usize::MAX;
        self.len_max = 0;
        self.dropped = 0;
    }

    pub fn on_queue_found(&mut self) {
        if self.dry_queues >= DRY_QUEUES_WARN {
            slog!(
                "sid={} intents flowing again after {} dry queues",
                self.sid,
                self.dry_queues
            );
        }
        self.dry_queues = 0;
    }

    pub fn on_queue_dry(&mut self, simed_seq: u8) {
        self.dry_queues += 1;
        if self.dry_queues == DRY_QUEUES_WARN {
            slog!(
                "sid={} intent queue ran dry after seq {}, repeating last input",
                self.sid,
                simed_seq
            );
        }
    }
}
