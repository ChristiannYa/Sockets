use crate::{
    phy::{self, collision::CollisionBody},
    sim::{
        SimPlayer,
        consts::{
            SS_INTV_S,
            player::{RADIUS, SPEED},
        },
    },
};

/// How far past touching a remote can be and still count as near contact:
/// both bodies can close in by it before the next snapshot
const NEAR_MARGIN: f32 = 2.0 * SPEED * SS_INTV_S as f32;

#[derive(Default)]
pub struct SimRemotes(Vec<CollisionBody>);

impl SimRemotes {
    pub fn new(bodies: Vec<CollisionBody>) -> SimRemotes { SimRemotes(bodies) }

    pub fn dbg_positions(&self) -> Vec<[f32; 3]> {
        self.0.iter().map(|r| r.coords).collect()
    }

    // @TODO
    //
    //  Should be done once `Remotes` exists
    // - Should not mention the overlapping logic, it should not care about
    //   it because that logic is not written here
    // - Why document "With us at index 0"? shouldn't it be commented in the
    //   body?
    // - It doesn't actually predict the server's collision, right? isn't it
    //   a wrapper?
    // - Index 0 doesn't match the server's order: it sorts by sid before
    //  `resolve`, and order matters with 3+ players. `remotes()` in
    //  `players.rs` already sorts by sid, but drops the sids. Have it also
    //  return our own index (how many remotes have a lower sid than ours),
    //  and insert/remove at that index.
    //
    /// Predicts the server's collision.
    ///
    /// The remotes move by their last known velocity (with gravity, see
    /// [`Self::advance`]), then every overlapping pair is split 50/50 like
    /// on the server, with us at index 0
    ///
    pub fn collide(&mut self, player: &mut SimPlayer) {
        self.run_phy();
        self.0.insert(0, CollisionBody::from(&*player));
        phy::collision::resolve(&mut self.0);
        player.pos = self.0.remove(0).coords;
    }

    pub fn run_phy(&mut self) {
        for r in &mut self.0 {
            phy::apply_gravity(&mut r.vel);
            phy::integrate(&mut r.coords, &r.vel);
            phy::clamp_floor(&mut r.coords, &mut r.vel);
        }
    }

    /// Whether any [`Body`] is touching `me` or could touch it before the
    /// next snapshot.
    /// _Horizontal only_
    pub fn is_anybody_near(&self, pos: [f32; 3]) -> bool {
        self.0.iter().any(|r| Self::is_body_near(pos, r))
    }

    /// Whether `body` is touching `me` or could touch it before the next
    /// snapshot.
    /// _Horizontal only_
    fn is_body_near(pos: [f32; 3], body: &CollisionBody) -> bool {
        let dist = (body.coords[0] - pos[0]).hypot(body.coords[2] - pos[2]);

        // @TODO
        //
        // - Why hardcode `RADIUS` instead of being dynamic? upper level
        //   functions should be the one to provide const, or any values
        // - Shouldn't it be a method from Body?
        dist < RADIUS + body.r + NEAR_MARGIN
    }
}
