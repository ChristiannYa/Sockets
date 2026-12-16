//! The client's prediction of its own player: it runs the same sim as the
//! server, ahead of what the server has acked, and reconciles when a
//! snapshot acks it.
//!
//! *Client-only*

mod local;
mod remotes;

pub use local::{LocalAckedState, LocalSim};
