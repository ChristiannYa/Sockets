# Main

1. ( ) **Intent packet in one place.** The client writes intents in
   `crate::intent` (`encode`, `held_as_recv`), but the server reads them
   on its own in `bin/server/manager/recv/intent.rs` (`decode`,
   `INTENT_FIELDS`), so nothing keeps both halves in sync. Move the
   server's `decode` into `crate::intent`, taking only the schema instead
   of the `Manager`, and leave the server's `recv` with the session lookup
   and the queueing. Add a test that decoding an encoded intent gives
   `held_as_recv`.

1. ( ) **Snapshot format in one place.** Same split as the intent packet:
   the server writes snapshots in `bin/server/world/pker.rs`, and the
   client reads them in `gd`'s `players::player::record::raw`. Do it after
   the intent packet.

1. ( ) **Player bridges in GDScript.** The Rust side is done:
   `PlayerUdpStates` has no `#[func]`s left, and its getters live on the
   bridges. Do the GDScript part with the wiring:
    - `spwan.gd`: take `my_sid` from `LocalPlayer`, and loop over
      `RemotePlayers::sids`, which already leaves out our own sid (so drop
      the `sid == _my_sid` skip).
    - `spwan.gd`: the local player spawns through `LocalPlayer::start_sim`
      (returns `false` while our pose is unknown) and `render_pos`,
      instead of the pose going to GDScript and back. Remote players spawn
      at `RemotePlayers::latest_pose`.
    - `autopilot.gd`: `sids().size() >= 2` becomes `>= 1`.
    - `net.gd`: `LocalPlayer::dbg_contact` takes the `RemotePlayers` as
      its first argument.

1. ( ) **Intermediate tick positions in snapshots.** Remote players are
   interpolated over 50 ms straight segments (20 Hz), so quick direction
   changes look floaty compared to the predicted local player. Each
   snapshot also carry the positions of the ticks between snapshots (2 at
   20 Hz), as small deltas from the snapshot's position. The client queues
   them in `PlayerUdpStates` (`q_new_pose`) at their own tick times (from
   the snapshot's tick number), oldest first and before the snapshot's own
   pose. `RemotePlayers` then pushes them into its histories, giving 60 Hz
   interpolation without 3x the packets.
    - `POSE_HISTORY_CAPACITY` then needs to be derived from
      `TICK_DT` instead of `SS_INTV_S`.
    - `NEW_POSES_CAP` fills up 3x faster, since each snapshot carries 3
      poses per player. Check that it's still big enough.

1. ( ) **Protocol.** Add a file where a packet's hededer length is
   configured, instead of hardociding the packet's split

# For later

1. ( ) **Finer aim yaw.** Do it once shooting exists. The server will
   decide hits with the yaw it receives, not the exact one the player
   aimed with. Today's step is 0.35 degrees, so a shot can be off by half
   of it, and the miss grows with the distance:

    | distance | 10 bits (today) | 16 bits |
    | -------- | --------------- | ------- |
    | 20 m     | ~6 cm           | ~1 mm   |
    | 50 m     | ~15 cm          | ~2.4 mm |
    - The snapshot's yaw (`FieldName::Yaw`) uses the same step, `YAW` in
      `qua/player/intent.rs`. Give it its own 10-bit step first, or its
      values won't fit in its 10 bits anymore.
    - Then change both together: `YAW` to a step of `TAU / 65536` and an
      offset of 32768, and `IntentYaw` in `pkt/fields/lengths.rs` from 10
      to 16 bits.
    - The intent packet doesn't grow: its fields take 33 bits, padded to
      40.

1. ( ) **Harden `BitReader::read`.** A malformed or truncated packet can
   still crash the server thread, which only matters if anything other
   than your own clients can reach it.

1. ( ) **Disconnects.** Closed clients stay as ghosts on the other
   screens. Remove the player from both `PlayerUdpStates` and
   `RemotePlayers`' histories, otherwise `RemotePlayers::drawn_at` keeps
   returning the ghost.

1. ( ) **Arena bounds.** Walking far enough past the floor makes the
   location field clamp at ±102.4. Keep tests near the middle.

1. ( ) **Try: Rust docs in the Godot editor.** godot-rust's
   `register-docs` feature shows the `///` docs of a `GodotClass`, its
   fields and its `#[func]`s in Godot's built-in help (`F1`, then search
   the class). Needs Godot 4.3+. The docs end up as plain text in the
   compiled library, also in `--release` and exported games. Until then,
   `#[func]`s have no doc comments, since they don't reach Godot.
