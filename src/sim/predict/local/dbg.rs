use super::predictor::pos_tolerance;
use crate::sim::consts::SIM_HZ;
use std::fmt::Arguments;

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

pub struct LocalSimDbg {
    /// Where the lines go
    log: fn(Arguments),

    /// `simed_seq` of the previous snapshot
    last_ack: Option<u8>,

    /// How many seqs the ack moved since the previous snapshot:
    /// 3 is normal (a snapshot every 3 ticks), under 3 means the server had
    /// dry ticks, over 3 means a snapshot or intents were lost
    ack_step: Option<u8>,

    /// Ticks since the last correction
    ticks_since_corr: u32,

    per_sec_sumry: PerSecondSummary,
    k_sec: KPerSecond,
}

impl LocalSimDbg {
    pub fn new(log: fn(Arguments)) -> LocalSimDbg {
        LocalSimDbg {
            log,
            last_ack: None,
            ack_step: None,
            ticks_since_corr: 0,
            per_sec_sumry: PerSecondSummary::default(),
            k_sec: KPerSecond::default(),
        }
    }

    /// Call once per snapshot reconciled, with the prediction's error
    pub fn on_ack(&mut self, simed_seq: u8, err: Option<f32>) {
        self.per_sec_sumry.acks += 1;
        if let Some(err) = err {
            self.per_sec_sumry.max_err = self.per_sec_sumry.max_err.max(err);
        }
        self.ack_step = self
            .last_ack
            .replace(simed_seq)
            .map(|prev| simed_seq.wrapping_sub(prev));
    }

    /// Call once per rebase, with the acked `seq`, the prediction's error,
    /// and where the player was before the rebase and after the replay.
    ///
    /// A rebase with the error within the tolerance was done only because a
    /// remote was near contact. Logs it as a correction when the error was
    /// past the tolerance, or the rebase moved the player past it
    pub fn on_rebase(
        &mut self,
        seq: u8,
        err: Option<f32>,
        before: [f32; 3],
        after: [f32; 3],
        vel_bef: [f32; 3],
    ) {
        let tol = pos_tolerance();
        let off = err.is_none_or(|e| e > tol);
        if !off {
            self.per_sec_sumry.nears += 1;
        }

        // Horizontal correction
        let hor_corr = [after[0] - before[0], after[2] - before[2]];
        if !off && hor_corr[0].hypot(hor_corr[1]) <= tol {
            return;
        }

        self.per_sec_sumry.corrs += 1;
        let since_last = std::mem::take(&mut self.ticks_since_corr);

        // How much of hor_corr points along the motion the client was
        // predicting.
        // Negative: the player was pulled back
        let along = hor_corr[0] * vel_bef[0] + hor_corr[1] * vel_bef[2];

        (self.log)(format_args!(
            "corr seq={} err={:?} ack_step={:?} since_last={} \
            d=({:+.3}, {:+.3}) along={:+.3} vel=({:+.2}, {:+.2})",
            seq,
            err,
            self.ack_step,
            since_last,
            hor_corr[0],
            hor_corr[1],
            along,
            vel_bef[0],
            vel_bef[2]
        ));
    }

    /// Call once per tick, after `record`, with the predictor's length.
    /// Logs once per second: the predictor's length, and a summary, but only
    /// for seconds with a correction or an error close to the tolerance
    pub fn on_tick(&mut self, k: usize) {
        if let Some(line) = self.sumry_line() {
            (self.log)(format_args!("1s: {}", line));
        }
        if let Some(line) = self.k_line(k) {
            (self.log)(format_args!("1s: {}", line));
        }
    }

    /// Returns a line once per second, but only for seconds with a correction
    /// or an error close to the tolerance
    fn sumry_line(&mut self) -> Option<String> {
        let tol = pos_tolerance();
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

    /// Returns a line every second, about the predictor's length
    fn k_line(&mut self, k: usize) -> Option<String> {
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
