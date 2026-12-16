use super::{PlayerDecodedRecord, PlayerFormRecord, PlayerRawRecord};
use crate::{pkt::FieldName, qua};

/// The velocity a record carried, in either [`Form`]
pub struct PlayerVelRecord<F: PlayerFormRecord>(pub [F::Of<f32>; 3]);

impl Default for PlayerVelRecord<PlayerRawRecord> {
    fn default() -> Self { PlayerVelRecord([None; 3]) }
}

impl PlayerVelRecord<PlayerRawRecord> {
    pub fn set(&mut self, name: &FieldName, val: u32) {
        match name {
            FieldName::VelX => self.0[0] = Some(val),
            FieldName::VelY => self.0[1] = Some(val),
            FieldName::VelZ => self.0[2] = Some(val),
            _ => {}
        }
    }

    pub fn decode(&self) -> Option<PlayerVelRecord<PlayerDecodedRecord>> {
        Some(PlayerVelRecord([
            qua::player::VEL_HOR.decode(self.0[0]?),
            qua::player::VEL_Y.decode(self.0[1]?),
            qua::player::VEL_HOR.decode(self.0[2]?),
        ]))
    }
}
