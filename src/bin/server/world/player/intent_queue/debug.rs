use bitp::logt;

/// Pops in a row without a queued intent before it gets a log line
const DRY_QUEUES_WARN: u32 = 3;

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
            logt!(
                "intents flowing again after {} dry queues",
                self.dry_queues
            );
        }
        self.dry_queues = 0;
    }

    pub fn on_queue_dry(&mut self) {
        self.dry_queues += 1;
        if self.dry_queues == DRY_QUEUES_WARN {
            logt!(
                "intent queue ran dry {} times, repeating last input",
                DRY_QUEUES_WARN
            );
        }
    }
}
