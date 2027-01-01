//! Dispatch handlers for P2 sensory parity: F9 mining nodes, A6 incoming missile beep, and #23 audio isolation.
//! All memory reads are guarded; presentation hooks never mutate shared simulation state or shared RNG.
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, sound, sound_manager, universe_id, universe_id_map};
use x4::{Address, gate, image, tls};

use super::{gate_sound, scan_far, sites};
use crate::players::camera::pilot_walk_camera::own_shake;
use crate::presentation::ui::local_audio::c_api as laud_api;

/// `Defensible` incoming-missile runtime ID vector begin pointer (`+0x618`, audited in `0x4e7090`).
const OFF_INCOMING_BEGIN: usize = 0x618;
/// `Defensible` incoming-missile runtime ID vector end pointer (`+0x620`, audited in `0x4e7090`).
const OFF_INCOMING_END: usize = 0x620;
/// `Missile::target` component pointer (`+0x418`, audited in `0x4e73e0`).
const OFF_MISSILE_TARGET: usize = 0x418;
/// `Component` sound-emitter sub-object offset (`+0x30`, audited in `0x4e7306`, `0x759eb4`).
const OFF_EMITTER: usize = 0x30;
/// `Voice::placed` byte (`0` = 2D voice, `1` = 3D voice; audited in `0x14f020b`, `0x14f151c`).
const OFF_VOICE_PLACED: usize = 0x60;
/// `Voice::emitter` pointer (`+0x80`, audited in `0x14f021f`, `0x14f059d`).
const OFF_VOICE_EMITTER: usize = 0x80;
/// `Voice::flags` dword (`+0xe8`, audited in `0x14f0479`).
const OFF_VOICE_FLAGS: usize = 0xe8;
/// Voice ambient class bits checked in `Voice::CanPlay` (`0x14f04de..0x14f04ec`: bits 5, 8, 9).
const VOICE_AMBIENT_MASK: u32 = 0x320;
/// `StartSound` flags used by X4's `"incoming_missile_beep"` (`0x4e7374`).
const MISSILE_BEEP_FLAGS: u64 = 0x51;
/// `StartSound` duration argument (`-1.0_f64` at `0x2cbf098` / `0x2cbf118`).
const MISSILE_BEEP_DURATION: f64 = -1.0;
/// Cooldown multiplier applied to `min_tti` (`0.2_f64` at `0x2cbe750` / `0x2cbe7d0`).
const MISSILE_BEEP_SCALE: f64 = 0.2;
/// Sentinel threshold checked by X4 before using `min_tti` or last beep time (`-0.9999_f64`).
const MISSILE_SENTINEL: f64 = -0.9999;
/// Maximum incoming missiles scanned per update to bound work on corrupted memory.
const MAX_MISSILES: usize = 256;
/// Maximum parent hops when walking a component's `+0x70` hierarchy.
const WALK_DEPTH: usize = 16;
/// X4 TLS ready byte (`+0x10`).
const OFF_TLS_READY: usize = 0x10;
/// X4 TLS current game time (`+0x300`).
const OFF_TLS_GAME_TIME: usize = 0x300;
/// Precomputed 64-bit FNV-1a hash of `"incoming_missile_beep"` (`0x4e7311..0x4e7357`).
const INCOMING_MISSILE_BEEP_HASH: u64 = fnv1a_64(b"incoming_missile_beep");

/// Client-local last incoming-missile beep game time (f64 bits); never touches shared `Player+0x73b0`.
static LAST_MISSILE_BEEP: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: F9 guest-piloting allows returned to X4.
static F9_GUEST_ALLOWS: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: A6 P1 incoming-missile beeps suppressed on guest clients.
static A6_P1_SUPPRESSED: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: A6 guest incoming-missile beeps started locally.
static A6_GUEST_BEEPS: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: #23 2D ambient voices muted for remote station/ship emitters.
static I23_AMBIENT_MUTED: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: #23 scoped 2D player control-mode/stand-up sounds dropped.
static I23_CTRL_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: #23 cross-sector random station noise starts dropped.
static I23_NOISE_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: P1 impact/explosion controller rumble impulses zeroed on guest clients.
static RUMBLE_SILENCED: AtomicU64 = AtomicU64::new(0);
/// Diagnostic counter: simulation RNG word (`TLS+0x318`) restorations after asymmetric audio calls.
static RNG_RESTORED: AtomicU64 = AtomicU64::new(0);

/// RAII guard preserving X4's per-thread simulation RNG word (`TLS+0x318`) across asymmetric audio calls.
struct RngHold(Option<u64>);

impl RngHold {
    /// Snapshot this thread's X4 simulation RNG word while a session is active.
    fn enter() -> Self {
        Self(if gate::active() { tls::random_word() } else { None })
    }
}

impl Drop for RngHold {
    /// Restore the saved X4 simulation RNG word whenever the guarded presentation call advanced it.
    fn drop(&mut self) {
        if let Some(saved) = self.0
            && tls::random_word() != Some(saved)
        {
            tls::set_random_word(saved);
            RNG_RESTORED.fetch_add(1, Relaxed);
        }
    }
}

/// Aligned 4x4 transform buffer (`pos` + 3x4 rotation) matching X4's `Positional::GetRelativeTransformAndVelocity`.
#[repr(C, align(16))]
struct AlignedXform([f32; 16]);

/// Aligned linear+angular velocity buffer matching X4's `Positional::GetRelativeTransformAndVelocity`.
#[repr(C, align(16))]
struct AlignedVel([f32; 8]);

/// Reset client-local beep cooldown and counters at session start/stop.
pub(super) fn reset() {
    LAST_MISSILE_BEEP.store(0, Relaxed);
    F9_GUEST_ALLOWS.store(0, Relaxed);
    A6_P1_SUPPRESSED.store(0, Relaxed);
    A6_GUEST_BEEPS.store(0, Relaxed);
    I23_AMBIENT_MUTED.store(0, Relaxed);
    I23_CTRL_DROPPED.store(0, Relaxed);
    I23_NOISE_DROPPED.store(0, Relaxed);
    RUMBLE_SILENCED.store(0, Relaxed);
    RNG_RESTORED.store(0, Relaxed);
}

/// Exact X4 64-bit FNV-1a hash loop (`movsx` byte sign-extend, seed `0x811c9dc5`, prime `0x1000193`).
const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0x811c_9dc5;
    let mut i = 0;
    while i < bytes.len() {
        let signed = (bytes[i] as i8) as i64 as u64;
        hash = hash.wrapping_mul(0x0100_0193) ^ signed;
        i += 1;
    }
    hash
}

/// Read the calling thread's current game time from X4's TLS block (`+0x10` ready, `+0x300` f64).
pub(super) fn read_tls_game_time() -> Option<f64> {
    let block = tls::x4_block();
    if block.is_null() || block.offset(OFF_TLS_READY).read::<u8>()? == 0 {
        return None;
    }
    block.offset(OFF_TLS_GAME_TIME).read::<f64>()
}

/// Return the local client's own player object (`p1` on client 1, `pslots[k].player` on clients 2..N).
pub(super) fn own_player() -> Address {
    let slot = laud_api::own_slot();
    if slot == 1 {
        laud_api::first_player()
    } else if (2..=laud_api::PLAYER_SLOTS).contains(&slot) {
        laud_api::slot_player(slot)
    } else {
        Address::NULL
    }
}

/// Check if `object` is a `U::Component` whose vtable lies in X4's image and `IsClass(class)` holds.
fn is_class(object: Address, class_id: u32) -> bool {
    let Some(vtable) = object.read::<usize>().filter(|&v| v != 0) else {
        return false;
    };
    if !image::contains(vtable as *const u8) {
        return false;
    }
    let Some(entry) = Address::new(vtable).offset(component::slot::IS_CLASS.offset()).read::<usize>() else {
        return false;
    };
    let Some(func) = Address::new(entry).as_c_fn::<laud_api::ClassFn>() else {
        return false;
    };
    laud_api::is_class(func, object, class_id)
}

/// Walk `object`'s `+0x70` parent chain to find its containing `CLASS_SECTOR` (0 if none or non-component).
fn sector_of(object: Address) -> usize {
    let mut cur = object;
    for _ in 0..WALK_DEPTH {
        if cur.is_null() {
            return 0;
        }
        if is_class(cur, component::CLASS_SECTOR) {
            return cur.value();
        }
        match cur.offset(component::PARENT.offset).read::<usize>() {
            Some(next) if next != 0 && next != cur.value() => cur = Address::new(next),
            _ => return 0,
        }
    }
    0
}

/// Whether `ancestor` appears on `child`'s `+0x70` parent chain (inclusive).
pub(super) fn is_ancestor(child: Address, ancestor: usize) -> bool {
    let mut cur = child;
    for _ in 0..WALK_DEPTH {
        if cur.is_null() {
            return false;
        }
        if cur.value() == ancestor {
            return true;
        }
        match cur.offset(component::PARENT.offset).read::<usize>() {
            Some(next) if next != 0 && next != cur.value() => cur = Address::new(next),
            _ => return false,
        }
    }
    false
}

/// Whether `comp` matches any player object belonging to a slot other than `own_slot`.
fn is_other_player(comp: usize, own_slot: u32) -> bool {
    if comp == 0 {
        return false;
    }
    if own_slot != 1 && laud_api::first_player().value() == comp {
        return true;
    }
    (2..=laud_api::PLAYER_SLOTS).any(|k| k != own_slot && laud_api::slot_player(k).value() == comp)
}

/// Compute `dist / speed` from relative position and velocity; `None` if speed is zero or non-finite.
fn missile_tti(pos: [f32; 4], vel: [f32; 4]) -> Option<f64> {
    let d2 = f64::from(pos[0]) * f64::from(pos[0])
        + f64::from(pos[1]) * f64::from(pos[1])
        + f64::from(pos[2]) * f64::from(pos[2]);
    let v2 = f64::from(vel[0]) * f64::from(vel[0])
        + f64::from(vel[1]) * f64::from(vel[1])
        + f64::from(vel[2]) * f64::from(vel[2]);
    if !(d2.is_finite() && v2.is_finite()) || v2 <= 1e-6 {
        return None;
    }
    let tti = libm_sqrt(d2) / libm_sqrt(v2);
    (tti.is_finite() && tti > 0.0).then_some(tti)
}

/// Software IEEE-754 square root for `no_std` positive finite inputs (Newton-Raphson from bit seed).
fn libm_sqrt(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    for _ in 0..6 {
        g = 0.5 * (g + x / g);
    }
    g
}

/// Pure cadence predicate matching `0x4e727e..0x4e72dd` (`last + min_tti * 0.2 < now`, with session-reset guard).
fn missile_beep_due(last: f64, min_tti: f64, now: f64) -> bool {
    if !(min_tti.is_finite() && now.is_finite()) || min_tti <= MISSILE_SENTINEL || min_tti <= 0.0 {
        return false;
    }
    if !last.is_finite() || last <= MISSILE_SENTINEL || last == 0.0 || now < last {
        return true;
    }
    last + min_tti * MISSILE_BEEP_SCALE < now
}

/// Pure ownership test for 2D player sounds started with no emitter (`0x710c98`, `0x710d41`).
fn scoped_2d_audible(scope_slot: u32, present_open: bool, own_slot: u32, active: bool) -> bool {
    if !active || own_slot == 0 {
        return true;
    }
    let source = if scope_slot != 0 {
        scope_slot
    } else if present_open {
        own_slot
    } else {
        1
    };
    source == own_slot
}

/// Pure check identifying a 2D ambient voice attached to a non-null emitter (`placed == 0`, ambient flags).
fn is_ambient_2d(placed: u8, flags: u32, emitter: usize) -> bool {
    placed == 0 && (flags & VOICE_AMBIENT_MASK) != 0 && emitter > OFF_EMITTER
}

/// Pure decision for whether a 2D ambient voice attached to world component `comp` should play locally.
fn ambient_2d_audible(
    comp: usize,
    own_player: usize,
    p1: usize,
    own_slot: u32,
    comp_is_other_player: bool,
    comp_is_ancestor_of_own: bool,
) -> bool {
    if comp == 0 || own_player == 0 {
        return true;
    }
    if comp == own_player || (own_slot >= 2 && comp == p1) {
        return true;
    }
    if comp_is_other_player {
        return false;
    }
    comp_is_ancestor_of_own
}

/// Pure sector match check for cross-sector station random noise (`0x75a085`); fails open if unknown.
fn same_sector_audible(emitter_sector: usize, own_sector: usize) -> bool {
    emitter_sector == 0 || own_sector == 0 || emitter_sector == own_sector
}

/// F9 hook on `Player::IsPilotingControllable` (`0x735cf0`): true if P1 OR any seated guest slot pilots.
/// Reads only the lockstep-identical slot table (`pslots[k]`), so simulation mining-node spawns stay in sync.
pub(super) extern "C" fn player_is_piloting_hook(player: usize) -> u8 {
    let Some(orig) = sites::is_piloting_trampoline() else {
        return 0;
    };
    if orig(player) != 0 {
        return 1;
    }
    if !gate::active() || player == 0 {
        return 0;
    }
    for k in 2..=laud_api::PLAYER_SLOTS {
        if laud_api::slot_seated(k) && !laud_api::slot_ship(k).is_null() {
            F9_GUEST_ALLOWS.fetch_add(1, Relaxed);
            return 1;
        }
    }
    0
}

/// A6 hook on P1's `"incoming_missile_beep"` `call StartSound` (`0x4e73b0`): suppress P1's beep on clients 2..N.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn missile_beep_call_hook(
    manager: *mut c_void,
    id: *mut c_void,
    no_emitter: *mut c_void,
    emitter: u64,
    a5: u64,
    a6: u64,
    a7: u64,
    a8: u64,
    a9: u64,
    a10: u64,
    a11: u64,
    a12: u64,
    a13: u64,
    a14: u64,
    a15: u64,
) -> u64 {
    if gate::active() && laud_api::own_slot() >= 2 {
        A6_P1_SUPPRESSED.fetch_add(1, Relaxed);
        return 0;
    }
    let Some(h) = sites::helpers() else {
        return 0;
    };
    let _rng = RngHold::enter();
    (h.start_sound)(manager, id, no_emitter, emitter, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15)
}

/// A6 hook on `Defensible::UpdateIncomingMissiles` (`0x4e7090`): runs X4 unmodified, then plays guest beep locally.
pub(super) extern "C" fn missile_tracker_hook(defensible: usize, arg: usize) {
    let Some(orig) = sites::missile_tracker_trampoline() else {
        return;
    };
    orig(defensible, arg);
    if !gate::active() || defensible == 0 {
        return;
    }
    let k = laud_api::own_slot();
    if !(2..=laud_api::PLAYER_SLOTS).contains(&k)
        || !laud_api::slot_seated(k)
        || laud_api::slot_ship(k).value() != defensible
    {
        return;
    }
    guest_missile_beep(defensible);
}

/// Inspect remaining live incoming missiles on client `k`'s seated ship and play `"incoming_missile_beep"` locally.
fn guest_missile_beep(defensible: usize) {
    let _rng = RngHold::enter();
    let Some(h) = sites::helpers() else {
        return;
    };
    let ship = Address::new(defensible);
    let (Some(begin), Some(end)) =
        (ship.offset(OFF_INCOMING_BEGIN).read::<usize>(), ship.offset(OFF_INCOMING_END).read::<usize>())
    else {
        return;
    };
    if begin == 0 || end <= begin || !(end - begin).is_multiple_of(8) {
        return;
    }
    let count = ((end - begin) / 8).min(MAX_MISSILES);
    let Some(now) = read_tls_game_time() else {
        return;
    };
    let Some(id_map) = image::read_global::<usize>(&universe_id::global::MAP).filter(|&m| m != 0) else {
        return;
    };
    let mut min_tti = f64::INFINITY;
    let mut nearest = 0usize;
    for i in 0..count {
        let Some(missile_id) = Address::new(begin + i * 8).read::<u64>().filter(|&id| id != 0) else {
            continue;
        };
        let missile = (h.id_map_find)(id_map, missile_id, universe_id_map::proposed::FIND_COMPONENT_FLAG);
        if missile == 0 {
            continue;
        }
        let target = Address::new(missile)
            .offset(OFF_MISSILE_TARGET)
            .read::<usize>()
            .filter(|&t| t != 0)
            .unwrap_or(defensible);
        let mut xform =
            AlignedXform([0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let mut vel = AlignedVel([0.0; 8]);
        (h.rel_xform_vel)(missile as *mut c_void, &mut xform.0, &mut vel.0, now, target as *mut c_void, 0, 1);
        let pos = [xform.0[0], xform.0[1], xform.0[2], xform.0[3]];
        let lin = [vel.0[0], vel.0[1], vel.0[2], vel.0[3]];
        if let Some(tti) = missile_tti(pos, lin)
            && tti < min_tti
        {
            min_tti = tti;
            nearest = missile;
        }
    }
    if nearest == 0 || !min_tti.is_finite() {
        return;
    }
    let last = f64::from_bits(LAST_MISSILE_BEEP.load(Relaxed));
    if !missile_beep_due(last, min_tti, now) {
        return;
    }
    let Some(manager) = image::read_global::<usize>(&sound_manager::global::INSTANCE).filter(|&m| m != 0)
    else {
        return;
    };
    LAST_MISSILE_BEEP.store(now.to_bits(), Relaxed);
    let mut hash = INCOMING_MISSILE_BEEP_HASH;
    let no_emitter = image::address(sound::global::NO_EMITTER.rva).as_c().cast::<c_void>();
    (h.start_sound)(
        manager as *mut c_void,
        core::ptr::from_mut(&mut hash).cast::<c_void>(),
        no_emitter,
        (nearest + OFF_EMITTER) as u64,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        MISSILE_BEEP_DURATION.to_bits(),
        MISSILE_BEEP_FLAGS,
        0,
        0,
    );
    A6_GUEST_BEEPS.fetch_add(1, Relaxed);
}

/// #23 hook on `Voice::UpdateSpatial`'s `call Voice::CanPlay` (`0x14f068a`): gate 2D ambient station voices.
pub(super) extern "C" fn voice_can_play_hook(voice: usize) -> u8 {
    let Some(h) = sites::helpers() else {
        return 1;
    };
    if (h.voice_can_play)(voice) == 0 {
        return 0;
    }
    if !gate::active() || voice == 0 {
        return 1;
    }
    let v = Address::new(voice);
    let (Some(placed), Some(flags), Some(emitter)) = (
        v.offset(OFF_VOICE_PLACED).read::<u8>(),
        v.offset(OFF_VOICE_FLAGS).read::<u32>(),
        v.offset(OFF_VOICE_EMITTER).read::<usize>(),
    ) else {
        return 1;
    };
    if emitter > OFF_EMITTER && scan_far::plays_scan(v) && scan_far::on() {
        let here = sector_of(Address::new(emitter - OFF_EMITTER));
        if !same_sector_audible(here, sector_of(own_player())) {
            scan_far::kept_silent();
            return 0;
        }
        return 1;
    }
    if !is_ambient_2d(placed, flags, emitter) {
        return 1;
    }
    let comp = emitter - OFF_EMITTER;
    let comp_addr = Address::new(comp);
    // Only filter genuine U::Component world emitters (those with a valid sector hierarchy); fail open else.
    if sector_of(comp_addr) == 0 {
        return 1;
    }
    let own = own_player();
    let slot = laud_api::own_slot();
    let keep = ambient_2d_audible(
        comp,
        own.value(),
        laud_api::first_player().value(),
        slot,
        is_other_player(comp, slot),
        is_ancestor(own, comp),
    );
    if !keep {
        I23_AMBIENT_MUTED.fetch_add(1, Relaxed);
        return 0;
    }
    1
}

/// #23 hook on Player control-mode/stand-up 2D sound calls (`0x710c98`, `0x710d41`): play only on owning client.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn ctrl_mode_sound_hook(
    manager: *mut c_void,
    id: *mut c_void,
    no_emitter: *mut c_void,
    emitter: u64,
    a5: u64,
    a6: u64,
    a7: u64,
    a8: u64,
    a9: u64,
    a10: u64,
    a11: u64,
    a12: u64,
    a13: u64,
    a14: u64,
    a15: u64,
) -> u64 {
    if !scoped_2d_audible(
        laud_api::scope_slot(),
        laud_api::present_open(),
        laud_api::own_slot(),
        gate::active(),
    ) {
        I23_CTRL_DROPPED.fetch_add(1, Relaxed);
        return 0;
    }
    let Some(h) = sites::helpers() else {
        return 0;
    };
    let _rng = RngHold::enter();
    (h.start_sound)(manager, id, no_emitter, emitter, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15)
}

/// #23 hook on `PlayRandomNoiseEvent`'s `call StartSound2` (`0x75a085`): suppress cross-sector station noises.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn random_noise_hook(
    manager: *mut c_void,
    id: *mut c_void,
    emitter: u64,
    a4: u64,
    a5: u64,
    a6: u64,
    a7: u64,
    a8: u64,
    a9: u64,
    a10: u64,
    a11: u64,
    a12: u64,
    a13: u64,
    a14: u64,
) -> u64 {
    if gate::active() && emitter as usize > OFF_EMITTER {
        let comp = Address::new(emitter as usize - OFF_EMITTER);
        let own = own_player();
        if !same_sector_audible(sector_of(comp), sector_of(own)) {
            I23_NOISE_DROPPED.fetch_add(1, Relaxed);
            return 0;
        }
    }
    let Some(h) = sites::helpers() else {
        return 0;
    };
    let _rng = RngHold::enter();
    (h.start_sound_2)(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14)
}

/// Hook on the gate pass's `call StartSound2` (`0x5cf2f2`): the gate's sound at the passing ship, once a passage.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn gate_pass_sound_hook(
    manager: *mut c_void,
    id: *mut c_void,
    emitter: u64,
    a4: u64,
    a5: u64,
    a6: u64,
    a7: u64,
    a8: u64,
    a9: u64,
    a10: u64,
    a11: u64,
    a12: u64,
    a13: u64,
    a14: u64,
) -> u64 {
    if !gate_sound::is_heard(emitter as usize) {
        return 0;
    }
    let Some(h) = sites::helpers() else {
        return 0;
    };
    let _rng = RngHold::enter();
    (h.start_sound_2)(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14)
}

/// Pure rumble intensity gate for `EffectObject` impact rumble (`0xd7a460` -> `0xd478d0`):
/// `0xd7a460` measures distance against P1's camera anchor, so guest clients zero its amplitude.
fn effect_rumble_intensity(intensity: f32, own_slot: u32, active: bool) -> f32 {
    if active && own_slot >= 2 { 0.0 } else { intensity }
}

/// Hook on `XIn::EnvelopeRumbleValueSource` ctor (`0xd478d0` / `0xd479f0`):
/// zero rumble amplitude on guest clients so P1's combat hits/explosions never vibrate P2's controller.
pub(super) extern "C" fn effect_rumble_ctor_hook(
    this: usize,
    envelope: usize,
    intensity: f32,
    start_time: f64,
) -> usize {
    let Some(orig) = sites::effect_rumble_trampoline() else {
        return this;
    };
    let scaled = effect_rumble_intensity(intensity, laud_api::own_slot(), gate::active());
    if scaled == 0.0 && intensity != 0.0 {
        RUMBLE_SILENCED.fetch_add(1, Relaxed);
    }
    orig(this, envelope, scaled, start_time)
}

/// X4's rumble as it is, past `effect_rumble_ctor_hook`: this client's own player's own one.
extern "C" fn own_rumble(this: usize, envelope: usize, intensity: f32, start_time: f64) -> usize {
    let orig = sites::effect_rumble_trampoline().expect("the hook that calls this was written with it");
    orig(this, envelope, intensity, start_time)
}

/// Hook on an effect's `call` of X4's shake maker (`0xd799f7` / `0xd79b17`, in the step): X4 shakes player 1's camera
/// on every client (and throws nothing of the simulation's for it), then this client's own player is shaken by what
/// hits him.
pub(super) extern "C" fn effect_shake_hook(effect: usize) {
    if let Some(shake) = image::address(own_shake::MAKER).as_c_fn::<sites::EffectShakeFn>() {
        own_shake::kept(|| shake(effect));
    }
    if gate::active() {
        own_shake::effect(Address::new(effect), own_player(), laud_api::own_slot(), own_rumble);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify our FNV-1a constant matches X4's `"incoming_missile_beep"` loop (`0x4e7311..0x4e7357`).
    #[test]
    fn incoming_missile_beep_hash_matches_x4() {
        assert_eq!(INCOMING_MISSILE_BEEP_HASH, 0xe825_9d62_0603_f627);
    }

    /// Check `missile_tti` computes distance / speed and rejects zero or non-finite velocity.
    #[test]
    fn missile_tti_computes_ratio_and_rejects_stationary() {
        let tti = missile_tti([300.0, 400.0, 0.0, 0.0], [0.0, 0.0, 250.0, 0.0]).expect("valid tti");
        assert!((tti - 2.0).abs() < 1e-6);
        assert!(missile_tti([100.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]).is_none());
        assert!(missile_tti([f32::NAN, 0.0, 0.0, 0.0], [10.0, 0.0, 0.0, 0.0]).is_none());
    }

    /// Check `missile_beep_due` enforces `last + min_tti * 0.2 < now` and handles session resets.
    #[test]
    fn missile_beep_cadence_and_reset() {
        assert!(missile_beep_due(0.0, 5.0, 100.0));
        assert!(!missile_beep_due(100.0, 5.0, 100.5));
        assert!(!missile_beep_due(100.0, 5.0, 101.0));
        assert!(missile_beep_due(100.0, 5.0, 101.01));
        assert!(missile_beep_due(100.0, 5.0, 10.0));
        assert!(!missile_beep_due(0.0, -1.0, 100.0));
    }

    /// Check 2D control-mode sounds play only on the client owning the active scope.
    #[test]
    fn scoped_2d_sounds_isolated_per_slot() {
        assert!(scoped_2d_audible(0, false, 1, true));
        assert!(!scoped_2d_audible(2, false, 1, true));
        assert!(scoped_2d_audible(2, false, 2, true));
        assert!(!scoped_2d_audible(0, false, 2, true));
        assert!(scoped_2d_audible(0, true, 2, true));
        assert!(scoped_2d_audible(2, false, 1, false));
    }

    /// Check 2D ambient filter gates only `placed == 0` ambient voices attached to foreign containers.
    #[test]
    fn ambient_2d_voice_filter_rules() {
        assert!(is_ambient_2d(0, 0x101, 0x1000));
        assert!(is_ambient_2d(0, 0x20, 0x1000));
        assert!(!is_ambient_2d(1, 0x101, 0x1000));
        assert!(!is_ambient_2d(0, 0x04, 0x1000));
        assert!(!is_ambient_2d(0, 0x101, 0));

        assert!(!ambient_2d_audible(0x5000, 0x1000, 0x1000, 1, false, false));
        assert!(ambient_2d_audible(0x5000, 0x1000, 0x1000, 1, false, true));
        assert!(!ambient_2d_audible(0x2000, 0x1000, 0x1000, 1, true, false));
        assert!(ambient_2d_audible(0x1000, 0x2000, 0x1000, 2, false, false));
    }

    /// Check cross-sector station noise drops mismatched sectors and fails open when unknown.
    #[test]
    fn cross_sector_noise_filter() {
        assert!(same_sector_audible(0x100, 0x100));
        assert!(!same_sector_audible(0x100, 0x200));
        assert!(same_sector_audible(0, 0x200));
        assert!(same_sector_audible(0x100, 0));
    }

    /// Check P1 effect rumble is zeroed on guest slots while P1 and inactive sessions pass through unchanged.
    #[test]
    fn guest_effect_rumble_silenced_without_affecting_p1() {
        assert_eq!(effect_rumble_intensity(0.75, 1, true), 0.75);
        assert_eq!(effect_rumble_intensity(0.75, 2, true), 0.0);
        assert_eq!(effect_rumble_intensity(0.75, 4, true), 0.0);
        assert_eq!(effect_rumble_intensity(0.75, 2, false), 0.75);
    }
}
