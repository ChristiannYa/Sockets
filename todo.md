1. (X) **Server tick number in the snapshot.**
   _Applied: 10/9/26 8:40 PM_
   This removes the 14/14/21 ms timestamp wobble by timing snapshots with the
   server's tick instead of arrival time. The following todos change the
   snapshot format, so it's worth planning the new layout once and then adding
   the fields one at a time.

1. (X) **Camera and yaw.**
   _Applied: 10/10/26 6 PM_
   Send the camera's yaw in the intent, add yaw to the
   snapshot so remote players face the right way, and interpolate it with
   lerp_angle.

1. (X) **Jump.**
   _Completed: 10/12/26 6 PM_
   A jump has to survive packet loss. Jump is sent as a wrapping counter in
   every intent (not repeated booleans, and not the reliable layer). The server
   fires one jump per counter change, which is safe because
   PlayerIntentQueue::queue already drops stale and duplicate seqs first.
   Events are declared once in Edges<bool> is the sim form, Edges<u8> is the
   wire form.

1. (X) **Crouch.**
   _Completed: 10/14/26 8:30 PM_
   Crouch is held state, so it is already safe to repeat every intent and needs
   no counter. The wire field (IntentCrouch) and the server's Step logic
   already exist. What is missing is the client input and the snapshot height.

1. ( ) **Client prediction.**
   This builds on everything above. "Predictor" = the client-side code that
   runs inputs right away, remembers what it predicted, and fixes itself when
   a snapshot arrives. A bare revert to the server position is not enough:
   after reverting, the inputs the server has not processed yet must be
   re-applied (replay).

    1. (X) Protocol and decode.
       _Completed: 10/27/26 5 PM_
        - 1a: declare `VelocityY` and `SimedSeq` fields, and `VEL_Y`
        - 1b: server writes `VelocityY` and `SimedSeq` in the snapshot
        - 1c: client decodes them
            - `RawDev`, `RawVel`, `PlayerDelta`
            - `PoseTrack::apply` returns the pushed pose
            - `MyServerState` and `take_my_server_state()`

    2. (X) Small pending fixes.
       _Completed: 10/27/26 4 PM_
        - Add a `@TODO` in `encode_int_fields`: `VelocityY` and `SimedSeq`
          are broadcast to everyone (+16 bits per player), optimize later

    3. (X) Shared sim: share the edge-counter-to-bool rule (`edges::diffs`).
       _Completed: 10/27/26 6 PM_
        - move it into the shared crate, or store the bool-form intent on
          the client.
          _moved to `lib::sim::intent`_
        - the first intent only seeds the counters, so a jump in the first
          intent never fires; the replay must match that

    4. (X) Client loop: tick and `Step`.
       _Completed: 10/28/26 6 PM_
        - in `self/net.gd::_physics_process`, `UdpLocalSim.tick` runs one
          `Step` right after `sender.intent()`, with the same values that
          were sent
        - predict with the encode-then-decode `mv` and yaw, not the raw
          values (see the note below)
        - the jump counter lives in `self/net.gd`; `sender.intent` only sends
        - seeded from the first snapshot in `spwan.gd::_handle_spawn`
        - `apply_server_pose()` is disabled for the local player; it stays
          frozen until the rendering item (9)

    5. (X) Protocol and decode: `VelX`, `VelY`, `VelZ`.
       _Completed: 10/29/26 11 AM_
        - the horizontal velocity is needed to rebase before replaying
        - fields in schema order (`VelX, VelY, VelZ`, before `IsCrouching`);
          one shared `VEL_HOR` quantizer for X and Z
        - server writes them in `encode_int_fields`
        - client: `RawVel::decode` and `MyServerState.vel`

    6. (X) Predictor: ring of `(seq, intent, predicted_state)`, inside
       `UdpLocalSim`.
       _Completed: 10/29/26 2:30 PM_
        - using `sender.next_seq()` (read-only), pass the seq into `tick`;
          read it before `intent()`, which increments it. The sender keeps
          `_intent_seq`, so the seq can't restart if the player node is
          recreated
        - `intent` is the bool form (`PlayerIntentSim<bool>`) that was
          actually stepped, so the replay doesn't recompute `fired` against
          a different `prev`
        - `predicted_state` is the full `PlayerState` after the step
        - compare seqs with `is_newer_than`, never plain `<=`
        - keep the capacity well under 128 (circular `Seq` compare)

    7. (X) Predictor: reconcile using `take_my_server_state()`.
       _Completed: 10/29/26 7:20 PM_
        - ignore `simed_seq == 0` until the client's seq has wrapped once
        - drop acked entries
        - compare with the stored prediction for that seq, with a threshold
          above the quantization error (about 0.05)
        - rebase `pos`, `vel` (all three, from the snapshot), `yaw` and
          `crouching`
        - derive `is_on_floor` as `pos[1] <= FLOOR_Y` (Works for the moment
          because the floot is a simple flat plane, but it could break once
          an proper world is implemented)
        - keep the client's own `height` (visual only)
        - replay exactly one intent per tick, in seq order
        - for ticks with no intent, use `held_only()` of the previous intent

    8. (X) Predictor: smoothing.
       _Completed: 11/05/26 4:40 PM_
        - smooth small corrections
        - snap on large ones

    9. ( ) Rendering: draw the local player from the predicted state.
        - remote players stay on interpolation
        - this is what unfreezes the local player (see 4)

    10. ( ) Verification.
        - unit test: with no disagreement, a replay reproduces the stored
          predictions exactly
        - log the size of each correction, to spot dry ticks and lost
          intents

_the server will use the quantized yaw (10 bits, about 0.35° steps), while the
client’s local camera holds the raw float. For prediction to match the server
exactly, the client should predict with the encode-then-decode yaw, not the raw
one._

# For later

1. ( ) **Harden BitReader::read.**
   A malformed or truncated packet can still crash the server thread, which only
   matters if anything other than your own clients can reach it.

1. ( ) **Disconnects.**
   Closed clients stay as ghosts on the other screens.

1. ( ) **Arena bounds.**
   Walking far enough past the floor makes the location field clamp at ±102.4.
   Keep tests near the middle.

1. ( ) **Per-recipient snapshots.**
   `VelocityY` and `SimedSeq` are only needed by the local player. Needs
   `net.rs` (`Broadcast`) and `session.rs`.

1. ( ) **Dry-tick count `k`.**
   Optional. Labels corrections caused by dry ticks.

1. ( ) **Terminal velocity in `Step`.**
   Optional. Shared, so client and server agree.

# Worth checking out

1. (X) **Stalling**.
   _Checked 10/10/26 3:32 PM: Wifi is at fault. Client and server code are fine.
   Could be helped by the client side through interpolation delay and handling
   the case when the buffer runs dry (when the client has nothing receive)_
   Because the server is on another machine over wifi, wifi is the likely
   supsect of the stall. A cheap check is a server log that warns when a
   sim_tick runs more than 25ms after the previous one. If it never files, the
   stall is the network.
