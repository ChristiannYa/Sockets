use super::{PlayerDecodedRecord, PlayerFormRecord, PlayerRawRecord};
use crate::pkt::{FieldName, Seq};

/// The dev fields a record carried, in either [`Form`]
pub struct PlayerDevRecord<F: PlayerFormRecord> {
    pub sid: F::Of<u32>,
    pub seq: F::Of<Option<Seq>>,
    pub simed_seq: F::Of<Option<Seq>>,
    pub im_new: F::Of<bool>,
}

impl Default for PlayerDevRecord<PlayerRawRecord> {
    fn default() -> Self {
        PlayerDevRecord { sid: None, seq: None, simed_seq: None, im_new: None }
    }
}

impl PlayerDevRecord<PlayerRawRecord> {
    pub fn set(&mut self, name: &FieldName, val: u32) {
        match name {
            FieldName::DevSid => self.sid = Some(val),
            FieldName::DevSeq => self.seq = Some(val),
            FieldName::DevSimedSeq => self.simed_seq = Some(val),
            FieldName::DevImNew => self.im_new = Some(val),
            _ => {}
        };
    }

    pub fn decode(&self) -> Option<PlayerDevRecord<PlayerDecodedRecord>> {
        Some(PlayerDevRecord {
            sid: self.sid?,
            seq: self.seq.map(|v| Seq(v as u8)),
            simed_seq: self.simed_seq.map(|v| Seq(v as u8)),
            im_new: self.im_new == Some(1),
        })
    }
}
