use super::{PlayerDecodedRecord, PlayerFormRecord, PlayerRawRecord};
use crate::{pkt::FieldName, qua};

/// The pose a record carried, in either [`Form`]
pub struct PlayerPoseRecord<F: PlayerFormRecord> {
    pub coords: [F::Of<f32>; 3],
    pub yaw: F::Of<f32>,
}

impl Default for PlayerPoseRecord<PlayerRawRecord> {
    fn default() -> Self { PlayerPoseRecord { coords: [None; 3], yaw: None } }
}

impl Clone for PlayerPoseRecord<PlayerDecodedRecord> {
    fn clone(&self) -> Self { *self }
}

impl Copy for PlayerPoseRecord<PlayerDecodedRecord> {}

impl PlayerPoseRecord<PlayerRawRecord> {
    pub fn set(&mut self, name: &FieldName, val: u32) {
        match name {
            FieldName::LocationX => self.coords[0] = Some(val),
            FieldName::LocationY => self.coords[1] = Some(val),
            FieldName::LocationZ => self.coords[2] = Some(val),
            FieldName::Yaw => self.yaw = Some(val),
            _ => {}
        }
    }

    pub fn decode(&self) -> Option<PlayerPoseRecord<PlayerDecodedRecord>> {
        Some(PlayerPoseRecord {
            coords: [
                qua::player::LOC_HOR.decode(self.coords[0]?),
                qua::player::LOC_VER.decode(self.coords[1]?),
                qua::player::LOC_HOR.decode(self.coords[2]?),
            ],
            yaw: qua::player::intent::YAW.decode(self.yaw?),
        })
    }
}
