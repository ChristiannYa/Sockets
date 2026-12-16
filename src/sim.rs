//! The simulation the server and the client both run, step for step.
//! [`predict`] is the one client-only part (local player's prediction).

pub mod consts;
mod intent;
pub mod predict;
mod state;
mod step;

pub use intent::{PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld};
pub use state::SimPlayer;
pub use step::Step;
