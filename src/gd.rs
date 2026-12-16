//! What Godot calls into: the client's Godot classes, and the bridge between
//! them and the rest of the crate.
//!
//! All of it could be written in GDScript. It's written in Rust because:
//! - The server runs the same code (code/encode, sim, packet formats, etc),
//!   so a GDScript version would be a second copy to keep in sync.
//! - Every call across the Godot-Rust boundary (FFI) has a cost, and doing
//!   the work in Godot would mean one call per field for every record.
//!   Instead the work is batched: Godot makes a few calls per packet or per
//!   frame, and Rust does the rest.

mod clog;
mod consts;
mod player;
mod udp;

use godot::prelude::{ExtensionLibrary, gdextension};

struct BitpExension;

#[gdextension]
unsafe impl ExtensionLibrary for BitpExension {}
