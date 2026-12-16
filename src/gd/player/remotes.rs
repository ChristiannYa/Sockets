//! The remote players, as this client draws them.
//!
//! It is the bridge between their poses from the snapshots
//! ([`PlayerUdpStates`]) and their histories ([`PresPoseHistories`]),
//! drawn with the render delay ([`pres::render_t`]): remote players are
//! drawn slightly in the past, blended between the snapshots around that
//! moment.

mod debug;

use super::{
    super::udp::{PlayerDecodedRecord, PlayerPoseRecord, PlayerUdpStates},
    pres::{self, PresPose, PresPoseHistories},
};
use debug::FreezeWatch;
use godot::prelude::{
    Gd, GodotClass, PackedFloat32Array, PackedInt32Array, godot_api,
};

#[derive(GodotClass)]
#[class(base = RefCounted, no_init, rename = RsRemotePlayers)]
pub struct RemotePlayers {
    players: Gd<PlayerUdpStates>,
    histories: PresPoseHistories,
    debug: FreezeWatch,
}

#[godot_api]
impl RemotePlayers {
    #[func]
    fn create(players: Gd<PlayerUdpStates>) -> Gd<RemotePlayers> {
        Gd::from_object(RemotePlayers {
            players,
            histories: PresPoseHistories::default(),
            debug: FreezeWatch::default(),
        })
    }

    #[func]
    fn pose(&mut self, sid: i64, t: f64) -> PackedFloat32Array {
        let Ok(sid) = u32::try_from(sid) else {
            return PackedFloat32Array::new();
        };

        self.take_new_poses();

        let t = pres::render_t(t);
        self.debug.on_sample(t);
        self.histories.at(sid, t).to_f32_array()
    }

    #[func]
    fn sids(&self) -> PackedInt32Array {
        let sids: Vec<i32> = self
            .players
            .bind()
            .remote_sids()
            .into_iter()
            .map(|sid| sid as i32)
            .collect();
        PackedInt32Array::from(sids.as_slice())
    }

    #[func]
    fn latest_pose(&self, sid: i64) -> PackedFloat32Array {
        let Ok(sid) = u32::try_from(sid) else {
            return PackedFloat32Array::new();
        };
        self.players
            .bind()
            .pose(sid)
            .map(|p| p.to_pres())
            .to_f32_array()
    }
}

impl RemotePlayers {
    /// Pushes the poses from the snapshots since the last call into the
    /// histories
    fn take_new_poses(&mut self) {
        let new_poses = self.players.bind_mut().take_new_poses();
        for (sid, t, pose) in new_poses {
            if self.histories.push(sid, t, pose.to_pres()) {
                self.debug.on_push(t);
            }
        }
    }

    /// Every remote player's position as drawn at `t` (local clock)
    pub fn drawn_at(&mut self, t: f64) -> Vec<[f32; 3]> {
        self.take_new_poses();
        self.histories.all_at(pres::render_t(t))
    }
}

// --- Converters ---

impl PlayerPoseRecord<PlayerDecodedRecord> {
    fn to_pres(self) -> PresPose {
        PresPose { coords: self.coords, yaw: self.yaw }
    }
}

trait OptPresPose {
    fn to_f32_array(&self) -> PackedFloat32Array;
}
impl OptPresPose for Option<PresPose> {
    fn to_f32_array(&self) -> PackedFloat32Array {
        self.map_or_else(PackedFloat32Array::new, |p| {
            PackedFloat32Array::from(&p.to_array()[..])
        })
    }
}
