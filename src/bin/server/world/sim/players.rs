use crate::world::player::PlayersHM;
use bitp::{
    phy::{self, collision::CollisionBody},
    sim::{SimPlayer, Step},
};

pub fn tick(players: &mut PlayersHM) {
    step(players);
    resolve_collisions(players);
}

fn step(players: &mut PlayersHM) {
    for player in players.values_mut() {
        for due in player.intent_queue.pop_due() {
            Step::new(&mut player.state, &due).run();
        }
    }
}

/// The **authoritative** collision: after every player has stepped,
/// overlapping pairs are split.
/// **Everyone's real position after a collision comes from here**.
///
/// Clients only send intents, never positions, so their own collision
/// prediction has no effect on this
fn resolve_collisions(players: &mut PlayersHM) {
    // Sorted by sid, because HashMap iteration order is random
    let mut states: Vec<(u32, &mut SimPlayer)> = players
        .iter_mut()
        .map(|(sid, p)| (*sid, &mut p.state))
        .collect();
    states.sort_unstable_by_key(|(sid, _)| *sid);

    let mut bodies: Vec<CollisionBody> = states
        .iter()
        .map(|(_, p)| CollisionBody::from(&**p))
        .collect();
    phy::collision::resolve(&mut bodies);

    // Write-back (Body holds its own pos)
    for ((_, p), b) in states.iter_mut().zip(&bodies) {
        p.pos = b.coords
    }
}
