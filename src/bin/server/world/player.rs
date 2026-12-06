mod intent_queue;

use super::{player::intent_queue::PlayerIntentQueue, sim};
use bitp::{pkt::FieldName, qua, sim::PlayerState};
use std::collections::HashMap;

pub type PlayersHM = HashMap<u32, Player>;

/// Debug: players spawn in a line along -z, the way the camera faces at yaw
/// 0, this far apart, in join order
const DBG_SPAWN_GAP: f32 = 6.0;

/// Debug: sideways shift per sid, so walking forward passes the next player
/// within the blend range without touching
const DBG_SPAWN_SIDE: f32 = 1.5;

#[derive(Default)]
pub struct Players {
    hm: PlayersHM,
}

impl Players {
    pub fn iter(&self) -> impl Iterator<Item = (&u32, &Player)> {
        self.hm.iter()
    }

    pub fn by_sid_mut_ref(&mut self, sid: u32) -> Option<&mut Player> {
        self.hm.get_mut(&sid)
    }

    pub fn insert_new(&mut self, mut player: Player, sid: u32) {
        player.intent_queue.dbg_set_sid(sid);
        self.hm.insert(sid, player);
    }

    pub fn sim_tick(&mut self) { sim::players::tick(&mut self.hm); }
}

pub struct Player {
    pub state: PlayerState,
    pub intent_queue: PlayerIntentQueue,
}

impl Player {
    pub fn new(x: f32, z: f32) -> Self {
        Player {
            state: PlayerState::spawn(x, z),
            intent_queue: PlayerIntentQueue::new(),
        }
    }

    /// Returns a new player along with essential spawn information fields
    /// encoded
    pub fn spawn(sid: u32) -> (Player, [(FieldName, u32); 2]) {
        let ((spawn_x, spawn_z), spawn_codec) =
            (dbg_line_spawn_pt(sid), qua::player::LOC_HOR);

        let (enc_x, enc_z) =
            (spawn_codec.encode(spawn_x), spawn_codec.encode(spawn_z));

        let fields =
            [(FieldName::LocationX, enc_x), (FieldName::LocationZ, enc_z)];

        let player =
            Player::new(spawn_codec.decode(enc_x), spawn_codec.decode(enc_z));

        (player, fields)
    }
}

fn dbg_line_spawn_pt(sid: u32) -> (f32, f32) {
    (sid as f32 * DBG_SPAWN_SIDE, -(sid as f32) * DBG_SPAWN_GAP)
}
