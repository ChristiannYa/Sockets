// @TODO
//
// Try to decouple given that there are tons of imports and the main struct
// LocalSim is getting crowded with properties

mod dbg;
mod predictor;
mod smoothing;

use std::collections::HashMap;

use super::super::players::MyServerState;
use crate::{
    gd::clog::clog,
    pkt::Seq,
    qua::player::intent as pqua,
    sim::{
        PlayerIntentSim, PlayerIntentSimEdges, PlayerIntentSimHeld,
        PlayerState, Step,
        collision::{Body, resolve},
        consts::{
            SS_INTV_S, TICK_DT_F32,
            player::{GRAVITY, RADIUS, SPEED},
            world::FLOOR_Y,
        },
    },
};
use dbg::LocalSimDbg;
use godot::prelude::{GodotClass, Vector3, godot_api};
use predictor::{Predictor, pos_err, pos_tolerance};
use smoothing::Smoother;

/// How far past touching a remote can be and still count as near contact:
/// both bodies can close in by it before the next snapshot
const NEAR_MARGIN: f32 = 2.0 * SPEED * SS_INTV_S as f32;

/// How many ticks the drawing takes to switch to a remote between its
/// interpolated position and its copy, when contact starts or ends
const BLEND_TICKS: f32 = 10.0;

// @TODO
//
// Shouldn't we do Vec<(u32, Body, Smoother)> instead of three different
// remote properties?
#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct LocalSim {
    dbg: LocalSimDbg,

    /// [`None`] until [`LocalSim::seed`] is called
    state: Option<PlayerState>,

    /// Our copies of the other player's bodies, at the same tick as `state`.
    /// Pushed by us like on the server, reset on every rebase
    remotes: Vec<Body>,

    /// Session id of each copy in `remotes`, same order.
    /// Always replaced together with `remotes`
    remote_sids: Vec<u32>,

    /// One [`Smoother`] copy, by sid.
    remote_smoothers: HashMap<u32, Smoother>,

    /// How much each remote is drawn from its copy instead of its
    /// interpolated snapshot, by sid.
    /// 0: interpolated; 1: copy
    remote_blends: HashMap<u32, f32>,

    /// Counters of the last intent sent, stepped or not.
    /// [`None`] for the first one, which seeds them
    /// (see [`PlayerIntentSimEdges::fired`])
    prev_edges: Option<PlayerIntentSimEdges<u8>>,

    /// What was predicted per sent intent, for reconciling against snapshots
    predictor: Predictor,

    /// The newest server state not yet reconciled against.
    /// A newer one replaces it, since only the latest matters
    pending: Option<(MyServerState, Vec<u32>, Vec<Body>)>,

    /// Hides corrections on screen by easing the drawn position onto the sim
    /// one
    smoother: Smoother,
}

#[godot_api]
impl LocalSim {
    // @TODO
    //
    // - Decouple
    // - Move the debugging occurring here to the `dbg` module
    //
    /// Runs one [`Step`] on the intent as the server will see it: `x`, `z`,
    /// and `yaw` are rounded through the wire quantizers, so the client
    /// doesn't predict on values the server never receives.
    ///
    /// Call it once per intent sent, with the same values. It does not step
    /// until [`LocalSim::seed`] has been called.
    #[func]
    fn tick(&mut self, seq: u8, x: f32, z: f32, yaw: f32, jump_ct: u8) {
        let counters = PlayerIntentSimEdges { jump: jump_ct };

        // Recorded before the seeded check on purpose. Say the seed lands
        // after intent #4 and the player jumps on #5 (counter 0 -> 1):
        //
        //   intent:        #1  #2  #3  #4 | #5
        //   jump counter:   0   0   0   0 |  1
        //   seeded:                       ^
        //
        //   server:        prev = 0 (seeded at #1) -> 1 != 0 -> fires
        //   skip:          prev = None at #5       -> "first intent" -> swallowed
        //   record always: prev = 0 (from #1..#4)  -> 1 != 0 -> fires
        //
        // so `prev` follows the same intent stream as the server's.
        let prev = self.prev_edges.replace(counters);

        // Taking it before the seeded check means that a snapshot that
        // arrives before the seed is dropped instead of being held and
        // reconciled later against an empty ring.
        let pending_state = self.pending.take();

        let Some(state) = self.state.as_mut() else {
            return;
        };

        if let Some((server, remote_sids, remote_bodies)) = pending_state {
            let predicted = self.predictor.ack(server.simed_seq);
            let err = predicted.map(|p| {
                pos_err(&p, [server.pose.x, server.pose.y, server.pose.z])
            });
            let ack_step = self.dbg.on_ack(server.simed_seq.0, err);

            // Before copies are replaced, remember where each old copy was
            let bef_remote_pos: HashMap<u32, [f32; 3]> = self
                .remote_sids
                .iter()
                .copied()
                .zip(self.remotes.iter().map(|r| r.pos))
                .collect();

            // Same snapshot as `pending_state`: replaced together so sids
            // stay in step
            self.remotes = remote_bodies;
            self.remote_sids = remote_sids;

            let p = &server.pose;
            let near = Self::is_anybody_near([p.x, p.y, p.z], &self.remotes);
            let off = err.is_none_or(|e| e > pos_tolerance());
            if near || off {
                let state_bef = state.pos;
                let vel_bef = state.vel;

                // @TODO
                //
                // Maybe this block could go in its own `correct` function
                Self::rebase(state, &server);
                self.predictor.replay(state, &mut self.remotes);
                if let Some(o) = self.smoother.correct(state_bef, state.pos) {
                    clog!("SNAP ofs={:.3}", o);
                }

                // Horizontal correction
                let hor_corr =
                    [state.pos[0] - state_bef[0], state.pos[2] - state_bef[2]];

                if !off {
                    self.dbg.on_near();
                }

                if off || hor_corr[0].hypot(hor_corr[1]) > pos_tolerance() {
                    let since_last = self.dbg.on_corr();

                    // How much of hor_corr points along the motion the
                    // client was predicting.
                    // Negative: the player was pulled back
                    let along =
                        hor_corr[0] * vel_bef[0] + hor_corr[1] * vel_bef[2];

                    clog!(
                        "corr seq={} err={:?} ack_step={:?} \
                        since_last={} d=({:+.3}, {:+.3}) along={:+.3} \
                        vel=({:+.2}, {:+.2})",
                        server.simed_seq.0,
                        err,
                        ack_step,
                        since_last,
                        hor_corr[0],
                        hor_corr[1],
                        along,
                        vel_bef[0],
                        vel_bef[2]
                    );
                }
            } else {
                // @TODO
                //
                // Else what?
                for _ in 0..self.predictor.len() {
                    Self::advance(&mut self.remotes);
                }
            }

            // The new copies have been moved up to our tick by then, so the
            // jump compares two positions at the same tick
            Self::smooth_remotes(
                &mut self.remote_smoothers,
                &self.remote_sids,
                &self.remotes,
                bef_remote_pos,
            );
        }

        let intent = PlayerIntentSim {
            held: PlayerIntentSimHeld {
                x: pqua::MV.decode(pqua::MV.encode(x)),
                z: pqua::MV.decode(pqua::MV.encode(z)),
                yaw: pqua::YAW.decode(pqua::YAW.encode(yaw)),
            },
            edges: counters.fired(prev),
        };

        Step::new(state, &intent).run();

        Self::collide(state, &mut self.remotes);

        // At this point, the local player's position and the copies should
        // be at the same tick

        Self::update_blends(
            &mut self.remote_blends,
            state.pos,
            &self.remote_sids,
            &self.remotes,
        );

        self.smoother.decay();
        for s in self.remote_smoothers.values_mut() {
            s.decay();
        }
        self.predictor.record(Seq(seq), intent, *state);

        if let Some(line) = self.dbg.on_tick(pos_tolerance()) {
            clog!("1s: {}", line);
        }

        if let Some(line) = self.dbg.on_tick_k(self.predictor.len()) {
            clog!("1s: {}", line);
        }
    }

    /// Starts the sim at the spawn defaults (standing, on the floor, at
    /// rest).
    #[func]
    fn seed(&mut self, x: f32, z: f32, yaw: f32) {
        let mut s = PlayerState::spawn(x, z);
        s.yaw = yaw;
        self.state = Some(s);
        self.smoother.reset();
    }

    #[func]
    fn is_seeded(&self) -> bool { self.state.is_some() }

    /// Where the player is now, or the origin before the sim is seeded.
    #[func]
    fn pos(&self) -> Vector3 {
        self.state.as_ref().map_or(Vector3::ZERO, |s| {
            Vector3::new(s.pos[0], s.pos[1], s.pos[2])
        })
    }

    #[func]
    fn render_pos(&self) -> Vector3 {
        self.state.as_ref().map_or(Vector3::ZERO, |s| {
            let [x, y, z] = self.smoother.apply(s.pos);
            Vector3::new(x, y, z)
        })
    }
}

impl LocalSim {
    pub fn new() -> LocalSim {
        LocalSim {
            dbg: LocalSimDbg::default(),
            state: None,
            remotes: Vec::new(),
            remote_sids: Vec::new(),
            remote_smoothers: HashMap::new(),
            remote_blends: HashMap::new(),
            prev_edges: None,
            predictor: Predictor::new(),
            smoother: Smoother::new(),
            pending: None,
        }
    }

    /// Whether any [`Body`] is touching `me` or could touch it before the
    /// next snapshot.
    /// _Horizontal only_
    fn is_anybody_near(me: [f32; 3], bodies: &[Body]) -> bool {
        bodies.iter().any(|r| Self::is_body_near(me, r))
    }

    /// Whether `b` is touching `me` or could touch it before the next
    /// snapshot.
    /// _Horizontal only_
    fn is_body_near(me: [f32; 3], b: &Body) -> bool {
        let dist = (b.pos[0] - me[0]).hypot(b.pos[2] - me[2]);

        // @TODO
        //
        // - Why hardcode `RADIUS` instead of being dynamic? upper level
        //   functions should be the one to provide const, or any values
        // - Shouldn't it be a method from Body?
        dist < RADIUS + b.r + NEAR_MARGIN
    }

    pub fn push_my_server_state(
        &mut self,
        my_server_state: MyServerState,
        remote_sids: Vec<u32>,
        remotes: Vec<Body>,
    ) {
        self.pending = Some((my_server_state, remote_sids, remotes))
    }

    /// Overwrites everything the server is authoritative about with its
    /// snapshot.
    ///
    /// `height` is kept: it is visual only, so the client's own value is
    /// used.
    fn rebase(state: &mut PlayerState, server: &MyServerState) {
        let (vx, vy, vz) = server.vel;
        let p = &server.pose;

        state.pos = [p.x, p.y, p.z];
        state.vel = [vx, vy, vz];
        state.yaw = p.yaw;

        // Valid as long as the floor is a flat plane
        state.is_on_floor = p.y <= FLOOR_Y
    }

    // @TODO
    //
    // - Should not mention the overlapping logic, it should not care about
    //   it because that logic is not written here
    // - Why document "With us at index 0"? shouldn't it be commented in the
    //   body?
    // - It doesn't actually predict the server's collision, right? isn't it
    //   a wrapper?
    //
    /// Predicts the server's collision.
    ///
    /// The remotes move by their last known velocity (with gravity, see
    /// [`Self::advance`]), then every overlapping pair is split 50/50 like
    /// on the server, with us at index 0
    ///
    fn collide(state: &mut PlayerState, remotes: &mut Vec<Body>) {
        Self::advance(remotes);
        remotes.insert(0, Body::from(&*state));
        resolve(remotes);
        state.pos = remotes.remove(0).pos; // write-back
    }

    // @TODO
    //
    // Even though we're in this local sim module, this seems more like
    // regular simulation...maybe add a `advance_x/y` functions in the
    // main sim module
    //
    /// Moves the remotes one tick: by their last known velocity, with
    /// gravity and the floor applied the same way and in the same order as
    /// [`Step::run`]. Remotes have no intents on the client, so they never
    /// jump here: a jump shows up with the next snapshot's velocity
    fn advance(remotes: &mut [Body]) {
        for r in remotes {
            r.vel[1] -= GRAVITY * TICK_DT_F32;

            r.pos[0] += r.vel[0] * TICK_DT_F32;
            r.pos[1] += r.vel[1] * TICK_DT_F32;
            r.pos[2] += r.vel[2] * TICK_DT_F32;

            // Same as `Step::temp_floor`: valid as long as the floor is a
            // flat plane
            if r.pos[1] <= FLOOR_Y {
                r.pos[1] = FLOOR_Y;
                r.vel[1] = 0.0;
            }
        }
    }

    /// Feeds eah copy's jump, from its old position (`before`, by sid) to
    /// its new one, into that remote's smoother.
    /// A remote with no old copy starts at no offset.
    /// Smoothers of remotes that left are dropped
    fn smooth_remotes(
        smoothers: &mut HashMap<u32, Smoother>,
        sids: &[u32],
        remotes: &[Body],
        before: HashMap<u32, [f32; 3]>,
    ) {
        let mut old = std::mem::take(smoothers);
        for (sid, r) in sids.iter().zip(remotes) {
            let mut sm = old.remove(sid).unwrap_or_else(Smoother::new);
            if let Some(b) = before.get(sid) {
                let jump = (r.pos[0] - b[0]).hypot(r.pos[2] - b[2]);
                let snapped = sm.correct(*b, r.pos);
                if jump > 0.3 || snapped.is_some() {
                    clog!(
                        "RCORR sid={} jump={:.3} snapped={:?}",
                        sid,
                        jump,
                        snapped
                    )
                }
            }
            smoothers.insert(*sid, sm);
        }
    }

    /// Moves each remote's blend one tick toward 1 while its copy is near
    /// (in the present), else toward 0, interpolated (in the past)
    /// A remote with no blend yet starts at 0.
    /// Blends of remotes that left are dropped
    fn update_blends(
        blends: &mut HashMap<u32, f32>,
        me: [f32; 3],
        sids: &[u32],
        remotes: &[Body],
    ) {
        blends.retain(|sid, _| sids.contains(sid));
        for (sid, r) in sids.iter().zip(remotes) {
            let w = blends.entry(*sid).or_insert(0.0);
            let dir = if Self::is_body_near(me, r) { 1.0 } else { -1.0 };

            let old_w = *w;
            *w = (*w + dir / BLEND_TICKS).clamp(0.0, 1.0);
            if old_w == 0.0 && *w > 0.0 {
                clog!("BLEND sid={} in", sid);
            } else if old_w == 1.0 && *w < 1.0 {
                clog!("BLEND sid={} out", sid);
            }
        }
    }

    /// Where to draw remote `sid` from its copy, and how much blend.
    /// [`None`] when it has no copy, or its blend is 0
    pub fn remote_drawn(&self, sid: u32) -> Option<([f32; 3], f32)> {
        let w = *self.remote_blends.get(&sid)?;
        if w == 0.0 {
            return None;
        }
        let pos = self.remote_sids.iter().position(|s| *s == sid)?;
        let sm = self.remote_smoothers.get(&sid)?;
        Some((sm.apply(self.remotes[pos].pos), w))
    }

    pub fn dbg_contact(
        &self,
    ) -> Option<([f32; 3], [f32; 3], Vec<[f32; 3]>, usize)> {
        let s = self.state.as_ref()?;
        Some((
            s.pos,
            self.smoother.apply(s.pos),
            self.remotes.iter().map(|r| r.pos).collect(),
            self.predictor.len(),
        ))
    }
}
