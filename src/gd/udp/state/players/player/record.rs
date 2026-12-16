mod raw;

use crate::bits::{BitReader, PacketSchema};
use raw::*;
pub use raw::{PlayerDecodedRecord, PlayerPoseRecord, PlayerRawRecord};

/// One player's record: its groups, in either [`PlayerFormRecord`]
pub struct PlayerRecord<F: PlayerFormRecord> {
    pub dev: PlayerDevRecord<F>,
    pub pose: PlayerPoseRecord<F>,
    pub vel: PlayerVelRecord<F>,
}

impl Default for PlayerRecord<PlayerRawRecord> {
    fn default() -> Self {
        PlayerRecord {
            dev: PlayerDevRecord::default(),
            pose: PlayerPoseRecord::default(),
            vel: PlayerVelRecord::default(),
        }
    }
}

impl PlayerRecord<PlayerRawRecord> {
    /// Read a record in a single pass.
    /// Returns what the record carried, or `None` for a malformed record
    /// (!mask_fits())
    pub fn read(schema: &PacketSchema, record: &[u8]) -> Option<Self> {
        if !schema.mask_fits(record) {
            return None;
        }

        // Every set field must be read in schema order to keep the reader's
        // bit cursor in sync, even the ones no group wants
        let mut reader = BitReader::new(schema, record);
        let mut rec = PlayerRecord::default();

        for (name, _) in schema.fields.iter() {
            if !reader.isset(name) {
                continue;
            }

            let val = reader.read(name);
            rec.dev.set(name, val);
            rec.pose.set(name, val);
            rec.vel.set(name, val);
        }

        Some(rec)
    }

    pub fn decode(&self) -> Option<PlayerRecord<PlayerDecodedRecord>> {
        Some(PlayerRecord {
            dev: self.dev.decode()?,
            pose: self.pose.decode()?,
            vel: self.vel.decode()?,
        })
    }
}
