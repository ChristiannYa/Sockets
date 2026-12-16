use super::{PresPose, RENDER_DELAY_S};
use crate::sim::consts::SS_INTV_S;
use std::collections::VecDeque;

use std::collections::HashMap;

#[derive(Default)]
pub struct PresPoseHistories(HashMap<u32, PresPoseHistory>);

impl PresPoseHistories {
    /// Adds `sid`'s pose taken at `t` (seconds), starting its history if new.
    /// Returns whether it was pushed
    pub fn push(&mut self, sid: u32, t: f64, pose: PresPose) -> bool {
        self.0
            .entry(sid)
            .or_insert_with(|| {
                PresPoseHistory::new(POSE_HISTORY_CAPACITY)
            })
            .push(t, pose)
    }

    /// `sid`'s pose at `t` (seconds). `None` when no pose was pushed
    pub fn at(&self, sid: u32, t: f64) -> Option<PresPose> {
        self.0.get(&sid)?.at(t)
    }

    /// Every player's position at `t` (seconds)
    pub fn all_at(&self, t: f64) -> Vec<[f32; 3]> {
        self.0
            .values()
            .filter_map(|h| h.at(t))
            .map(|p| p.coords)
            .collect()
    }
}

/// Samples kept per player. Enough to cover the render delay, +2 for the
/// pair that brackets the render time.
///
/// The capacity is a count and the delay is a time, so compare them by the
/// time the list spans: `(cap - 1) * SS_INTV_S` (N samples span N - 1 gaps).
///
/// ```text
/// 60hz, delay 100ms:
/// cap 8 -> spans 7 * 16.7 = 116.7ms  (covers the delay)
/// cap 4 -> spans 3 * 16.7 =  50.0ms  (too small)
/// ```
///
/// If the list spans less than [`RENDER_DELAY_S`], the render time falls
/// before the oldest sample, so [`PresPoseHistory::at`] returns that oldest
/// pose as is, with no interpolation, and the player would look stuck.
pub const POSE_HISTORY_CAPACITY: usize =
    ((RENDER_DELAY_S / SS_INTV_S).ceil() as usize) + 2;

/// Time-ordered pose samples of one player, oldest first
pub struct PresPoseHistory {
    cap: usize,
    samples: VecDeque<(f64, PresPose)>,
}

impl PresPoseHistory {
    pub fn new(cap: usize) -> Self {
        PresPoseHistory { cap, samples: VecDeque::new() }
    }

    /// Adds a sample taken at `t` (seconds). Returns `true` if it was
    /// pushed.
    ///
    /// Times must strictly increase: a sample that is not newer than the
    /// newest stored one (stale or duplicate) is ignored.
    ///
    /// When full, the oldest sample is dropped to make room.
    ///
    /// ```text
    /// stored times: 1.0, 2.0
    /// push 3.0 -> stored: 1.0, 2.0, 3.0
    /// push 2.5 -> ignored: (older than 3.0)
    /// push 3.0 -> ignored: (same time as 3.0)
    /// ```
    pub fn push(&mut self, s: f64, pose: PresPose) -> bool {
        // self.samples.back() is newest stored sample and returns None while
        // the history is empty.
        //
        // is_some_and(...) is `true` when a newest sample exists and the
        // time_s is not strictly later than t
        if self.samples.back().is_some_and(|(t, _)| s <= *t) {
            return false; // stale or suplicate
        }

        if self.samples.len() >= self.cap {
            self.samples.pop_front();
        }
        self.samples.push_back((s, pose));

        true
    }

    /// Pose at `t` (seconds), or `None` while the history is empty.
    ///
    /// If `t` falls between two stored samples the pose is blended in
    /// proportion to how far `t` is between them.
    /// Before the oldest or after the newest sample there is nothing to blend
    /// with, so that sample's pose is returned as is (no extrapolation).
    ///
    /// ```text
    /// samples: t=1.0 x=10, t=2.0 x=20
    /// at(0.0) -> x=10 (before the oldest: oldest sample)
    /// at(1.5) -> x=15 (halfway between the two)
    /// at(5.0) -> x=20 (after the newest: newest sample)
    /// ```
    pub fn at(&self, t: f64) -> Option<PresPose> {
        let &(f_t, f_p) = self.samples.front()?;
        let &(b_t, b_p) = self.samples.back()?;

        if t <= f_t {
            return Some(f_p); // clamp: no extrapolation
        }
        if t >= b_t {
            return Some(b_p);
        }

        // Find the pair of samples that bracket t, so that
        // lo_t < t <= hi_t.
        //
        // hi_i is the index of the first sample at or after t (the
        // partition point), and lo_i = hi_i - 1 is the sample before it.
        // Both are valid because the early returns above guarantee
        // f_t < t < b_t, so hi_i is neither 0 nor past the end.
        //
        // Ex:
        // times = [1.0, 2.0, 3.0]
        // t     = 2.5
        // hi_i  = 2 -> (lo = (2.0, _), hi = (3.0, _))
        //
        // times = [1.0, 2.0, 3.0, 5.0, 8.0]
        // t     = 5.0
        // hi_i  = 3 -> (lo = (3.0, _), hi = (5.0, _))
        let hi_i = self.samples.partition_point(|(v, _)| *v < t);
        let (hi_t, hi_p) = self.samples[hi_i];
        let (lo_t, lo_p) = self.samples[hi_i - 1];

        // hi_t > lo_t is guaranteed since `push` only accepts
        // strictly increasing times, so the division below is safe.
        let w = ((t - lo_t) / (hi_t - lo_t)) as f32;

        Some(PresPose::blend(lo_p, hi_p, w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32) -> PresPose {
        PresPose { coords: [x, 0.0, 0.0], yaw: 0.0 }
    }

    fn history(items: &[(f64, PresPose)]) -> PresPoseHistory {
        let mut h = PresPoseHistory::new(16);
        for &(t, p) in items {
            h.push(t, p);
        }
        h
    }

    #[test]
    fn empty_is_none() {
        assert!(PresPoseHistory::new(4).at(1.0).is_none());
    }

    #[test]
    fn holds_nearest_outside_range() {
        let h = history(&[(1.0, pose(10.0)), (2.0, pose(20.0))]);
        assert_eq!(h.at(0.0).unwrap().coords[0], 10.0);
        assert_eq!(h.at(5.0).unwrap().coords[0], 20.0);
    }

    #[test]
    fn blends_between_samples() {
        let h = history(&[
            (1.0, pose(10.0)),
            (2.0, pose(20.0)),
            (3.0, pose(40.0)),
        ]);

        let p = h.at(1.5).unwrap();
        assert!((p.coords[0] - 15.0).abs() < 1e-4);

        let p = h.at(2.5).unwrap();
        assert!((p.coords[0] - 30.0).abs() < 1e-4);
    }

    #[test]
    fn drops_oldest_past_capacity() {
        let mut h = PresPoseHistory::new(2);
        h.push(1.0, pose(1.0));
        h.push(2.0, pose(2.0));
        h.push(3.0, pose(3.0));
        assert_eq!(h.at(0.0).unwrap().coords[0], 2.0);
    }
}
