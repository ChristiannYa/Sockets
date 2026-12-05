use crate::slog::slog;

/// Pops in a row without a queued intent before it gets a log line
const DRY_QUEUES_WARN: u32 = 1;

pub struct PlayerIntentQueueDbg {
    /// Ticks in a row where the queue was empty
    dry_queues: u32,
}

impl PlayerIntentQueueDbg {
    pub fn new() -> PlayerIntentQueueDbg {
        PlayerIntentQueueDbg { dry_queues: 0 }
    }

    pub fn on_queue_found(&mut self) {
        if self.dry_queues >= DRY_QUEUES_WARN {
            slog!(
                "intents flowing again after {} dry queues",
                self.dry_queues
            );
        }
        self.dry_queues = 0;
    }

    pub fn on_queue_dry(&mut self, simed_seq: u8) {
        self.dry_queues += 1;
        if self.dry_queues == DRY_QUEUES_WARN {
            slog!(
                "intent queue ran dry after seq {}, repeating last input",
                simed_seq
            );
        }
    }
}
