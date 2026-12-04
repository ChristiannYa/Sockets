# Main

1. ( ) **REMOVE THIS FILE AND ADD IT TO THE CODE, REPSECTIVELY**

1. ( ) **Intermediate tick positions in snapshots.**
   Remote players are interpolated over 50 ms straight segments (20 Hz), so
   quick direction changes look floaty compared to the predicted local player.
   Each snapshot also carry the positions of the ticks between snapshots
   (2 at 20 Hz), as small deltas from the snapshot's position. The client
   pushes them into `PoseHistory` at their own tick times (from the snapshot's
   tick number), giving 60 Hz interpolation without 3x the packets.
   `HISTORY_CAP` then needs to be derived from `TICK_DT` instead of
   `SS_INTV_S`.

1. ( ) **Per-recipient snapshots.**
   `VelocityY` and `SimedSeq` are only needed by the local player. Needs
   `net.rs` (`Broadcast`) and `session.rs`.

# For later

1. ( ) **Harden `BitReader::read`.**
   A malformed or truncated packet can still crash the server thread, which
   only matters if anything other than your own clients can reach it.

1. ( ) **Disconnects.**
   Closed clients stay as ghosts on the other screens.

1. ( ) **Arena bounds.**
   Walking far enough past the floor makes the location field clamp at ±102.4.
   Keep tests near the middle.
