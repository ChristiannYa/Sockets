mod debug;
mod stuck;

use bitp::{
    pkt::Seq,
    sim::{PlayerIntentSim, PlayerIntentSimEdges},
};
use debug::PlayerIntentQueueDbg;
use std::collections::VecDeque;
use stuck::StuckWatch;

const CAPACITY: usize = 8;

pub struct PlayerIntentQueue {
    queue: VecDeque<(Seq, PlayerIntentSim<u8>)>,
    last_sim: PlayerIntentSim<bool>,

    /// Newest sequence that arrived
    latest_seq: Option<Seq>,

    /// The sequence number the simulation most recently simulated.
    pub simed_seq: Seq,

    /// Edge counters from the intent the simulation most recently simulated.
    simed_edge_cts: Option<PlayerIntentSimEdges<u8>>,

    stuck_watch: StuckWatch,

    dbg: PlayerIntentQueueDbg,
}

impl PlayerIntentQueue {
    pub fn new() -> Self {
        PlayerIntentQueue {
            queue: VecDeque::new(),
            last_sim: PlayerIntentSim::<bool>::default(),
            latest_seq: None,
            simed_seq: Seq(0),
            simed_edge_cts: None,
            stuck_watch: StuckWatch::default(),
            dbg: PlayerIntentQueueDbg::new(),
        }
    }

    pub fn queue(&mut self, seq: Seq, sim: PlayerIntentSim<u8>) {
        if self
            .latest_seq
            .is_some_and(|latest| !seq.is_newer_than(latest))
        {
            return; // duplicate or stale
        }

        self.latest_seq = Some(seq);

        if self.queue.len() >= CAPACITY {
            self.queue.pop_front();
            self.dbg.on_overflow();
        }

        self.queue.push_back((seq, sim));
    }

    /// Pops the next queued intent for this tick and returns it.
    /// If the queue is empty it repeats the last intent with the edge fields
    /// reset so a lost packet can't retrigger them
    fn pop_next(&mut self) -> PlayerIntentSim<bool> {
        if let Some(sim) = self.pop() {
            self.dbg.on_queue_found();
            return sim;
        }

        self.dbg.on_queue_dry(self.simed_seq.0);
        self.last_sim = self.last_sim.held_only();
        self.last_sim
    }

    /// Pops the intents to simulate this tick, in order: the next one, plus
    /// one more from the reserve when the queue has stayed stuck too long
    pub fn pop_due(
        &mut self,
    ) -> impl Iterator<Item = PlayerIntentSim<bool>> + use<> {
        let next = self.pop_next();
        let reserve = self.pop_reserve();
        std::iter::once(next).chain(reserve)
    }

    /// Pops a reserved intent when the queue has stayed stuck too long
    fn pop_reserve(&mut self) -> Option<PlayerIntentSim<bool>> {
        self.stuck_watch.record_tick(self.queue.len());

        let reserve = if self.stuck_watch.is_stuck() {
            self.stuck_watch.on_caught_up();
            self.pop()
        } else {
            None
        };
        self.dbg
            .on_tick_len(self.queue.len(), reserve.is_some());
        reserve
    }

    fn pop(&mut self) -> Option<PlayerIntentSim<bool>> {
        let (seq, int) = self.queue.pop_front()?;
        let edges = int.edges.fired(self.simed_edge_cts);
        self.simed_edge_cts = Some(int.edges);
        self.simed_seq = seq;
        self.last_sim = PlayerIntentSim::<bool> { held: int.held, edges };
        Some(self.last_sim)
    }

    pub fn dbg_set_sid(&mut self, sid: u32) { self.dbg.sid = sid; }
}

#[cfg(test)]
mod tests {
    use super::{
        stuck::{INTENT_RESERVE, MAX_STUCK_TICKS},
        *,
    };
    use bitp::sim::PlayerIntentSimHeld;

    fn sim(jump_ct: u8) -> PlayerIntentSim<u8> {
        PlayerIntentSim::<u8> {
            held: PlayerIntentSimHeld::default(),
            edges: PlayerIntentSimEdges { jump: jump_ct },
        }
    }

    #[test]
    fn first_intent_only_seeds() {
        let mut q = PlayerIntentQueue::new();
        // Not 0 on purpose: a joiner's counter can start anywhere
        q.queue(Seq(0), sim(5));
        q.queue(Seq(1), sim(5));

        assert!(!q.pop_next().edges.jump);
        assert!(!q.pop_next().edges.jump);
    }

    #[test]
    fn counter_change_fires_once() {
        let mut q = PlayerIntentQueue::new();
        q.queue(Seq(0), sim(1));
        q.queue(Seq(1), sim(2));
        q.queue(Seq(2), sim(2));

        let jumps: Vec<bool> =
            (0..3).map(|_| q.pop_next().edges.jump).collect();
        assert_eq!(jumps, [false, true, false]);
    }

    #[test]
    fn unstuck_once_after_staying_over_reserve() {
        let mut q = PlayerIntentQueue::new();

        // One over the reserve is left after every pop
        let mut seq: u8 = 0;
        while q.queue.len() < INTENT_RESERVE + 2 {
            q.queue(Seq(seq), sim(0));
            seq += 1;
        }

        let mut extra_at = Vec::new();
        for tick in 1..=MAX_STUCK_TICKS * 2 {
            if q.pop_due().count() == 2 {
                extra_at.push(tick);
            }
            q.queue(Seq(seq), sim(0));
            seq += 1;
        }

        // Once, after the wait, then the queue sits at the reserve
        assert_eq!(extra_at, [MAX_STUCK_TICKS]);
    }
}
