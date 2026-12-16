use super::super::super::clog::clog;
use crate::sim::consts::player::RADIUS;

/// Logs when the player is close to touching another one: in the sim, against
/// its copies of the remotes, or on screen, against the drawn remotes.
/// `k` is how many predicted ticks are not acked yet
pub fn contact(
    sim: [f32; 3],
    drawn: [f32; 3],
    copies: &[[f32; 3]],
    drawn_remotes: &[[f32; 3]],
    k: usize,
) {
    let sim_d = min_dist(sim, copies);
    let drawn_d = min_dist(drawn, drawn_remotes);
    if sim_d.min(drawn_d) > 2.0 * RADIUS + 0.5 {
        return;
    }

    clog!(
        "contact k={} sim_d={:.3} drawn_d={:.3} (touch {:.3})",
        k,
        sim_d,
        drawn_d,
        2.0 * RADIUS
    );
}

/// Horizontal distance from `p` to the closest of `others`, or infinity
fn min_dist(p: [f32; 3], others: &[[f32; 3]]) -> f32 {
    others
        .iter()
        .map(|o| (o[0] - p[0]).hypot(o[2] - p[2]))
        .fold(f32::INFINITY, f32::min)
}
