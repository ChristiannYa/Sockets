use bitp::sim::consts::SIM_HZ;

/// Intents kept waiting in the queue, on purpose, in reserve for when a
/// packet arrives late.
pub const INTENT_RESERVE: usize = 2;

/// Ticks in a row the queue may stay above [`INTENT_RESERVE`] before one
/// extra intent is simulated
pub const MAX_STUCK_TICKS: u32 = SIM_HZ / 2;

/// Watches how many intents are left waiting afer each tick's pop
#[derive(Default)]
pub struct StuckWatch {
    /// Ticks in a row with more than [`INTENT_RESERVE`] intents waiting
    ticks: u32,
}

impl StuckWatch {
    /// Counts the tick as stuck when more than [`INTENT_RESERVE`] intents
    /// are waiting, otherwise starts the count over
    pub fn record_tick(&mut self, waiting_intents: usize) {
        if waiting_intents <= INTENT_RESERVE {
            self.ticks = 0;
        } else {
            self.ticks += 1;
        }
    }

    /// `true` when the queue has stayed above [`INTENT_RESERVE`] for
    /// [`MAX_STUCK_TICKS`] ticks in a row
    pub fn is_stuck(&self) -> bool { self.ticks >= MAX_STUCK_TICKS }

    /// Starts the count over, so the next extra intent waits another
    /// [`MAX_STUCK_TICKS`]
    pub fn on_caught_up(&mut self) { self.ticks = 0; }
}
