use crate::sim::consts::SIM_HZ;

// @TODO
//
// Document what each value represents, as well as the struct
#[derive(Default)]
struct PerSecondSummary {
    ticks: u32,
    acks: u32,
    corrs: u32,
    nears: u32,
    max_err: f32,
}

#[derive(Default)]
pub struct LocalSimDbg {
    /// `simed_seq` of the previous snapshot
    last_ack: Option<u8>,

    /// Ticks since the last correction
    ticks_since_corr: u32,

    per_sec_sumry: PerSecondSummary,
    k_sec: KPerSecond,
}

impl LocalSimDbg {
    /// Call once per snapshot reconciled.
    /// Returns how many seqs the ack moved since the previous snapshot:
    /// 3 is normal (a snapshot every 3 ticks), under 3 means the server had
    /// dry ticks, over 3 means a snapshot or intents were lost
    pub fn on_ack(&mut self, simed_seq: u8, err: Option<f32>) -> Option<u8> {
        self.per_sec_sumry.acks += 1;
        if let Some(err) = err {
            self.per_sec_sumry.max_err = self.per_sec_sumry.max_err.max(err);
        }
        self.last_ack
            .replace(simed_seq)
            .map(|prev| simed_seq.wrapping_sub(prev))
    }

    /// Call once per correction.
    /// Returns the ticks since the previous one
    pub fn on_corr(&mut self) -> u32 {
        self.per_sec_sumry.corrs += 1;
        std::mem::take(&mut self.ticks_since_corr)
    }

    /// Call once per tick.
    /// Returns a line once per second, but only for seconds with a correction
    /// or an error close to the tolerance
    pub fn on_tick(&mut self, tol: f32) -> Option<String> {
        self.ticks_since_corr += 1;
        self.per_sec_sumry.ticks += 1;
        if self.per_sec_sumry.ticks < SIM_HZ {
            return None;
        }

        let line = (self.per_sec_sumry.corrs > 0
            || self.per_sec_sumry.max_err > 0.05)
            .then(|| {
                format!(
                    "acks={} corrs={} nears={} max_err={:.3} (tol {:.3})",
                    self.per_sec_sumry.acks,
                    self.per_sec_sumry.corrs,
                    self.per_sec_sumry.nears,
                    self.per_sec_sumry.max_err,
                    tol
                )
            });

        self.per_sec_sumry.ticks = 0;
        self.per_sec_sumry.acks = 0;
        self.per_sec_sumry.corrs = 0;
        self.per_sec_sumry.nears = 0;
        self.per_sec_sumry.max_err = 0.0;
        line
    }

    /// Call once per tick, after `record`, with the predictor's length.
    /// Returns a line every second
    pub fn on_tick_k(&mut self, k: usize) -> Option<String> {
        let s = &mut self.k_sec;
        s.ticks += 1;
        s.sum += k as u32;
        s.min = Some(s.min.map_or(k, |m| m.min(k)));
        s.max = s.max.max(k);

        if s.ticks < SIM_HZ {
            return None;
        }

        let line = format!(
            "k min={} avg={:.1} max={}",
            s.min.unwrap_or(0),
            s.sum as f32 / s.ticks as f32,
            s.max
        );
        *s = KPerSecond::default();
        Some(line)
    }

    /// Call once per rebase done only because a remote was newar contact
    pub fn on_near(&mut self) { self.per_sec_sumry.nears += 1; }
}

// @TODO
//
// Change it to a descriptive name
/// `k`, unacked predicted ticks, over one second
#[derive(Default)]
struct KPerSecond {
    ticks: u32,
    sum: u32,
    min: Option<usize>,
    max: usize,
}
