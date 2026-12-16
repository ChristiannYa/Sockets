mod stall_watch;

use super::GAP_WARN_S;
use stall_watch::StallWatch;

#[derive(Default)]
pub struct PlayersStateDbg {
    pub stall: StallWatch,
}
