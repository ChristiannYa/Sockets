use crate::world::player::PlayersHM;
use bitp::sim::{
    PlayerState, Step,
    collision::{Body, resolve},
};

pub fn tick(hm: &mut PlayersHM) {
    step(hm);
    resolve_collisions(hm);
}

fn step(hm: &mut PlayersHM) {
    for player in hm.values_mut() {
        let sim_intent = player.intent_queue.next();
        Step::new(&mut player.state, &sim_intent).run();
    }
}

/// The **authoritative** collision: after every player has stepped,
/// overlapping pairs are split.
/// **Everyone's real position after a collision comes from here**.
///
/// Clients only send intents, never positions, so their own collision
/// prediction has no effect on this
fn resolve_collisions(hm: &mut PlayersHM) {
    // Sorted by sid, because HashMap iteration order is random
    let mut states: Vec<(u32, &mut PlayerState)> = hm
        .iter_mut()
        .map(|(sid, p)| (*sid, &mut p.state))
        .collect();
    states.sort_unstable_by_key(|(sid, _)| *sid);

    let mut bodies: Vec<Body> =
        states.iter().map(|(_, p)| Body::from(&**p)).collect();
    resolve(&mut bodies);

    // Write-back (Body holds its own pos)
    for ((_, p), b) in states.iter_mut().zip(&bodies) {
        p.pos = b.pos
    }
}
