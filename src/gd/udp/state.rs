//! The players' state, as the server sends it.
//!
//! It is built from the following layers (bottom to top):
//!
//! ## (1) Groups ([`players`]'s `player::record::raw`)
//!
//! One small module per kind of data. Each holds one type that comes in two
//! forms: raw, with fields that have not been decoded yet, and decoded,
//! where every field is a real value.
//!
//! ## (2) The record ([`records`], [`players`]'s `player::record`)
//!
//! [`records`] splits a records buffer into its records, and [`players`]'s
//! `player::record` module reads one player record from the wire in a single
//! pass ([`PlayerRecord`]).
//!
//! ## (3) One player ([`players`]'s `player`)
//!
//! What is known about one player: the newest decoded values from its
//! records.
//!
//! ## (4) Every player ([`players`])
//!
//! Keeps the state of every player, by session id. Godot doesn't see it
//! directly: it goes through `LocalPlayer` and `RemotePlayers`, which share
//! it.
//!
//! ```text
//!        UdpState            │                players
//!                            │
//! bytes ──> record ──┬─ dev  ┼─> decode ─┐
//! (split)   (read)   ├─ pose ┼─> decode ─┼─> one player ─┐
//!                    └─ vel  ┼─> decode ─┘               ├─> every player
//!                            │            other players ─┘     │
//!                            │                                 v
//!                            │                   LocalPlayer, RemotePlayers
//!                            │                                 │
//!                            │                                 v
//!                            │                               Godot
//! ```

mod clock;
mod dbg;
mod players;
mod records;

use crate::{
    bits::{DecodeType, PacketSchema},
    pkt::FIELD_LENGTHS,
    sim::consts::SS_INTV_S,
};
use clock::Clock;
use dbg::StateDebug;
use godot::prelude::{Gd, GodotClass, PackedByteArray, godot_api};
pub use players::{PlayerDecodedRecord, PlayerPoseRecord, PlayerUdpStates};
use players::{PlayerRawRecord, PlayerRecord};
use tap::Pipe;

/// `[PacketKind::Ss, tick_lo, tick_hi]`, followed by the records
const SS_HEADER_LEN: usize = 3;

/// Gap between snapshot arrivals. If longer than this gets logged.
/// 3 snapshot intervals, so about 2 missing snapshots: 50ms at 60hz, 150ms at
/// 20hz
const GAP_WARN_S: f64 = 3.0 * SS_INTV_S;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init, rename = RsUdpState)]
pub struct UdpState {
    schema: PacketSchema,
    players: Gd<PlayerUdpStates>,
    clock: Clock,
    dbg: StateDebug,
}

#[godot_api]
impl UdpState {
    #[func]
    fn create() -> Gd<Self> {
        Gd::from_init_fn(|_| Self {
            schema: PacketSchema::build(&FIELD_LENGTHS).unwrap(),
            players: Gd::from_object(PlayerUdpStates::new()),
            clock: Clock::new(),
            dbg: StateDebug::default(),
        })
    }

    #[func]
    fn players(&self) -> Gd<PlayerUdpStates> { self.players.clone() }

    #[func]
    fn ingest_ss(&mut self, buf: PackedByteArray, arrival_s: f64) -> bool {
        let Some((tick, records)) = Self::split_ss(buf.as_slice()) else {
            return false;
        };

        let Some(ss_s) = self.clock.accept(tick, arrival_s) else {
            return false;
        };
        self.dbg.ss_wtch.track_gap(arrival_s, ss_s);

        self.apply_ss(records, ss_s);
        true
    }

    // @TODO
    //
    // Is the doc-comment below relevent?
    //
    #[func]
    fn ingest_data(&mut self, buf: PackedByteArray) {
        let Some((dec_type, body)) = Self::split_data(buf.as_slice()) else {
            return;
        };

        let records: Vec<PlayerRecord<PlayerRawRecord>> =
            if dec_type == DecodeType::Single as u8 {
                PlayerRecord::read(&self.schema, body)
                    .into_iter()
                    .collect()
            } else if dec_type == DecodeType::Batch as u8 {
                records::split(body)
                    .filter_map(|r| PlayerRecord::read(&self.schema, r))
                    .collect()
            } else {
                return;
            };

        self.players.bind_mut().apply_data(records);
    }
}

impl UdpState {
    /// Splits a snapshot packet into its server tick and its records, or
    /// `None` when it's too short
    fn split_ss(buf: &[u8]) -> Option<(u16, &[u8])> {
        let &[_, lo, hi] = buf.get(..SS_HEADER_LEN)? else {
            return None;
        };
        Some((u16::from_le_bytes([lo, hi]), buf.get(SS_HEADER_LEN..)?))
    }

    /// Splits a Data packet, `[PacketKind::Data, DecodeType]` followed by the
    /// body, into its decode type and its body, or `None` when it's too
    /// short
    fn split_data(buf: &[u8]) -> Option<(u8, &[u8])> {
        Some((*buf.get(1)?, buf.get(2..)?))
    }

    /// Updates every player from the snapshot
    fn apply_ss(&mut self, records: &[u8], t: f64) {
        records::split(records)
            .filter_map(|r| PlayerRecord::read(&self.schema, r))
            .pipe(|rs| self.players.bind_mut().apply_ss(rs, t));
    }
}
