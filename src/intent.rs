use crate::{
    bits::{BitWriter, PacketSchema},
    pkt::{FieldName, PacketKind},
    qua::player::intent::{MV as INTE_QUA_MV, YAW as INTE_QUA_YAW},
    sim::{PlayerIntentSim, PlayerIntentSimHeld},
};

/// No sid: Obtained internally using the client's address.
#[rustfmt::skip]
pub fn encode(
    schema: &PacketSchema,
    seq: u8,
    intent: &PlayerIntentSim<u8>,
) -> Vec<u8> {
    let mut w = BitWriter::new(schema);
    w.write(&FieldName::IntentSeq, &(seq as u32));
    w.write(&FieldName::IntentMvX, &INTE_QUA_MV.encode(intent.held.x));
    w.write(&FieldName::IntentMvZ, &INTE_QUA_MV.encode(intent.held.z));
    w.write(&FieldName::IntentYaw, &INTE_QUA_YAW.encode(intent.held.yaw));
    w.write(&FieldName::IntentJump, &(intent.edges.jump as u32));

    let mut pkt = vec![PacketKind::Intent as u8];
    pkt.extend(w.buf());
    pkt
}

/// `held` as the server will receive it, after the wire's rounding
pub fn held_as_recv(held: PlayerIntentSimHeld) -> PlayerIntentSimHeld {
    PlayerIntentSimHeld {
        x: INTE_QUA_MV.decode(INTE_QUA_MV.encode(held.x)),
        z: INTE_QUA_MV.decode(INTE_QUA_MV.encode(held.z)),
        yaw: INTE_QUA_YAW.decode(INTE_QUA_YAW.encode(held.yaw)),
    }
}
