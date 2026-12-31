//! What Move changes and the running pass reads live, kept in order (X4MP_PIPE_PATH=2): before each of these the pass
//! is waited for, so every client's pass has read what stood there at the release. Off, or with no pass running, X4's
//! call goes straight on. All these places are registered sites: other modules' pins read X4's bytes there.
//! 1. An object moved to another parent (a zone, a sector, a dock) or taken from its parent (destroyed): the pass
//!    composes poses up the live parent chain (determinism/navigation/path_transforms) and asks whether a zone or a
//!    target is still there. X4's ConnectTo and its Disconnect ask the object's CanConnectParent before they change
//!    the parent. An object without a parent goes on, unless a NavigationController or a PlayerController holds it
//!    (the pass may have its Agent). Bullets and effects go on always: no ship flies by one.
//! 2. A ship set to a pose, 3. a ship set to a velocity from outside its flight (a collision, a warp, a rebase): X4
//!    queues the order for the next pass and then writes the bank that this pass READS. The queueing call right before
//!    that write is ours.
//! 4. The scripts: right after Move, X4's frame update runs the mission and AI scripts, which may change anything (a
//!    ship's weapons, its orders, whole objects). Its first call after Move is ours.
//! 5. A temp zone asked whether it may end (its own event): X4 looks at the zone registry's use count and time, which
//!    the pass changes, and ends the zone with the registry's lock held, which the pass takes. So this wait comes
//!    before the lock; one under it would never end.
//!
//! 6. Beside the scripts (X4MP_V3_SCRIPTS) or the menus (X4MP_PATH_EARLY): a player's scope opened, the simulation's or,
//!    beside the scripts, the picture's (early_player.rs has what a pass beside the menus needs instead). It puts
//!    that player's inputs and flight words where X4 has its one player's, and that player into the universe. The pass
//!    reads them: the autopilot's speed and roll level (its behaviour's slots 17 and 5) and, for a pose or a velocity of
//!    player 1's ship, the flight words (PlayerController's slots 6, 7 and 10). What a script changes of player 1's
//!    words without a scope waits here too: the autopilot's start and stop (the UI replay's hooks), the travel drive's
//!    calls (pilot_travel), a warp of the ship under its own hand, and five actions (weapon_writes.rs). Whatever is
//!    missed shows in v3s_words_open. Not proven: that no script opens a scope while X4 holds a lock the pass needs. The
//!    PCs would not part; the wait's limit would end the session (stop 242).
//! 7. Beside the scripts alone: an object's state changed (whole, a wreck, being built; state_writes.rs), and its place
//!    relative to its parent, or what moves it there (place_writes.rs).
//!
//! X4MP_PIPE_PATH=3 (stand.rs) adds three: Move's own call in the frame update, the first after the events, where the
//! standing pass goes on; and an agent made, right before that takes the pathing manager's lock for writing. An agent
//! removed takes it too: engine_event owns the call before it and tells us (`agent_leaves`). While the pass stands, a new parent, a pose and a velocity wait for nothing; the others send it on first.
//!
//! Rows: pipe_moved objects reparented or taken away while the pass was due, pipe_moved_who their classes (vtable:
//! times), pipe_moved_new those let through without a parent, pipe_moved_light the bullets and effects let through,
//! pipe_set_pose and pipe_set_velocity the ships set meanwhile, pipe_moved_waits all of these that found the pass at
//! work, pipe_moved_ns the time in those waits; pipe_script_waits and pipe_script_ns the same before the scripts;
//! pipe_zone_asks the temp zones asked while the pass was due (their waits are in pipe_moved_waits);
//! pipe_weapons the script actions on a ship's weapons while the pass was due (weapon_writes.rs);
//! pipe_scopes the players' scopes opened while the scripts' pass was due;
//! pipe_states the objects' states changed while it was due (state_writes.rs);
//! pipe_wait_by, by cause (new parent, taken away, pose, velocity, zone, agent, weapons, scope, state, place): waits:time
//! in them, us:time from Move's begin to them, us. The first of a step ends the pass's time beside Move, so these name what to cure next.
use core::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed},
};

use x4::data::{bullet, component, effect_object, effect_object_creator};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{OwnPage, Site, Stub};
use x4::{Address, Cell, Row, gate, image, os};

use crate::determinism::navigation::path_parallel::{c_api, posts_keep};
use crate::determinism::navigation::path_transforms;

use super::super::pose_guard;
use super::super::v3_scripts::{radar, scope_test, words};
use super::{early, place_writes, stand, state_writes, weapon_writes};

/// ConnectTo's `call [rax+0x1390]` (CanConnectParent), before its first write.
static CALL: facts::Site = facts::Site::new(
    0x003d_6e83,
    &[0xff, 0x90, 0x90, 0x13, 0x00, 0x00],
    Some(&component::function::CONNECT_TO),
    0,
    SiteKind::CallThrough,
    0,
);
/// Disconnect's own call of it, before it takes the parent away.
static CALL_AWAY: facts::Site = facts::Site::new(
    0x003d_82c2,
    &[0xff, 0x90, 0x90, 0x13, 0x00, 0x00],
    Some(&component::proposed::function::DISCONNECT),
    0,
    SiteKind::CallThrough,
    0,
);
/// X4 queues an order for the next pass (PathingManager::AddOrder).
const ADD_ORDER: u32 = 0x00ea_cd40;
/// SetTransform's and SetVelocity's calls of it (NavigationController), right before they write the read bank.
static ORDERS: [facts::Site; 2] = [
    facts::Site::new(0x00ea_5434, &[], None, ADD_ORDER, SiteKind::Call, 0),
    facts::Site::new(0x00ea_596d, &[], None, ADD_ORDER, SiteKind::Call, 0),
];
/// X4 drops unused octrees (its cache's), the first call after Move, then the scripts.
const AFTER_MOVE: u32 = 0x0109_2e80;
/// UniverseFrameUpdate's call of it.
static SCRIPTS: facts::Site = facts::Site::new(0x009f_e07b, &[], None, AFTER_MOVE, SiteKind::Call, 0);
/// A zone's macro defaults (its answer's `TEMP_ZONE` byte: a temp zone).
const ZONE_DEFAULTS: u32 = 0x0085_e170;
/// Zone::OnEvent's call of it, before the zone registry's lock.
static ZONE_ASK: facts::Site = facts::Site::new(0x0083_9e11, &[], None, ZONE_DEFAULTS, SiteKind::Call, 0);
/// The byte OnEvent looks at next: 0, it leaves without the lock.
const TEMP_ZONE: usize = 0x521;
/// UniverseFrameUpdate's `call [rax+0x1510]` (the universe's Move), right after X4's events.
static MOVE: facts::Site =
    facts::Site::new(0x009f_df95, &[0xff, 0x90, 0x10, 0x15, 0x00, 0x00], None, 0, SiteKind::CallThrough, 0);
/// Move's place in the vtable.
const MOVE_SLOT: usize = 0x1510;
/// A controller's engine parameters, for its new agent.
const ENGINE_PARAMETERS: u32 = 0x00ea_1e80;
/// The last call of it before X4 makes the agent (the manager's lock).
static AGENT_NEW: facts::Site =
    facts::Site::new(0x00ea_8f91, &[], None, ENGINE_PARAMETERS, SiteKind::Call, 0);
/// PlayerController's reset of its words.
const RESET_WORDS: u32 = 0x00d8_4c20;
/// The call of it when a player's ship is set to a pose (the controller's slot 22), before anything is written.
static PLAYER_WARP: facts::Site = facts::Site::new(0x00d8_d020, &[], None, RESET_WORDS, SiteKind::Call, 0);
/// CanConnectParent's place in the vtable.
const CAN_CONNECT: usize = 0x1390;
/// A page with our functions' addresses.
const PAGE: usize = 4096;
/// Spins between two looks at the time.
const SPINS: u32 = 64;
/// A pass that is not over after this long will not end any more, ns.
const LIMIT_NS: u64 = 5_000_000_000;
/// The gate's stop for that (path_parallel's).
const STOP_WAIT: u32 = 242;

/// CanConnectParent(object, connection, parent's connection, parent, flag).
type CanConnect = extern "C" fn(usize, usize, usize, usize, usize) -> u8;
/// AddOrder(manager, object's ID, order).
type AddOrder = extern "C" fn(usize, usize, usize) -> usize;
/// AfterMove(octree cache).
type AfterMove = extern "C" fn(usize) -> usize;

/// ResetWords(controller).
type ResetWords = extern "C" fn(usize) -> usize;
/// ZoneDefaults(macro).
type ZoneDefaults = extern "C" fn(usize) -> usize;
/// Move(universe).
type UniverseMove = extern "C" fn(usize) -> usize;
/// EngineParameters(controller, parameters, flag).
type EngineParameters = extern "C" fn(usize, usize, u8) -> usize;

/// Why Move waits.
#[derive(Clone, Copy)]
enum Cause {
    /// An object gets another parent.
    Parent,
    /// An object is taken from its parent.
    Away,
    /// A ship is set to a pose.
    Pose,
    /// A ship is set to a velocity.
    Velocity,
    /// A temp zone is asked whether it may end.
    Zone,
    /// A controller's agent is made or removed.
    Agent,
    /// A script changes a ship's weapons (`weapon_writes`).
    Weapons,
    /// A player's scope opens (`before_scope`).
    Scope,
    /// An object's state changes (`state_writes`).
    State,
    /// An object's place, or what moves it there, changes (`place_writes`).
    Place,
}
/// How many causes there are.
const CAUSES: usize = 10;

/// Classes of moved objects told apart in the row.
const CLASSES: usize = 12;

/// The patched calls through a vtable: ConnectTo's, Disconnect's, the universe's Move.
static THROUGH_SITES: [Site; 3] = [const { Site::new() }; 3];
/// The three words' page, in the same order (kept across sessions).
static WORD: Cell<Option<OwnPage<PAGE>>> = Cell::new(None);
/// The patched direct calls: AddOrder's two, the first one after Move, a zone's event, an agent made, a player's warp.
static ORDER_SITES: [Site; 6] = [const { Site::new() }; 6];
/// Their jumps to our functions (kept across sessions).
static ORDER_STUBS: [Cell<Option<Stub<PAGE>>>; 6] = [const { Cell::new(None) }; 6];
/// Ships set to a pose, and to a velocity, while the pass was due.
static SET: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Objects reparented while the pass was due.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Of all these, the ones that found the pass at work.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// The time in those waits, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Waits by a thread that holds the lock on a player's two lists: the pass's helpers want it too, so nobody would go on
/// (`STOP_WAIT` behind the limit). Must stay 0.
static WAIT_HELD: AtomicU64 = AtomicU64::new(0);
/// Steps whose scripts found the pass at work, and the time they waited, ns.
static SCRIPT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Temp zones asked whether they may end while the pass was due.
static ZONES: AtomicU64 = AtomicU64::new(0);
/// By cause: waits, the time in them, the time from Move's begin to them, ns.
static BY: [[AtomicU64; 3]; CAUSES] = [const { [const { AtomicU64::new(0) }; 3] }; CAUSES];
/// Agents made or removed while the pass was due.
static AGENTS: AtomicU64 = AtomicU64::new(0);
/// Script actions on a ship's weapons while the pass was due.
static WEAPONS: AtomicU64 = AtomicU64::new(0);
/// Players' scopes opened while the scripts' pass was due.
static SCOPES: AtomicU64 = AtomicU64::new(0);
/// Objects' states changed while the scripts' pass was due.
static STATES: AtomicU64 = AtomicU64::new(0);
/// Objects' places, that waited here.
static PLACES: AtomicU64 = AtomicU64::new(0);
/// Those actions' entries are ours, and the state's writer.
static WEAPONS_OURS: AtomicU64 = AtomicU64::new(0);
/// Objects without a parent, let through.
static NEW: AtomicU64 = AtomicU64::new(0);
/// Bullets and effects, let through.
static LIGHT: AtomicU64 = AtomicU64::new(0);
/// The moved objects' vtables (RVA; 0 free) and how often each.
static WHO: [[AtomicU64; 2]; CLASSES] = [const { [const { AtomicU64::new(0) }; 2] }; CLASSES];

/// Wait until the running pass is over (any thread that is not the pass's own). Its time, None when it was over. A pass
/// that stands is sent on first.
fn wait_over() -> Option<u64> {
    stand::go_early();
    early::radar_home(); // (its search asks for places and parents, too)
    if super::over() {
        return None;
    }
    WAIT_HELD.fetch_add(u64::from(pose_guard::held_here()), Relaxed);
    let start = os::now_ns();
    let mut spins = 0u32;
    while !super::over() && gate::active() {
        spins = spins.wrapping_add(1);
        core::hint::spin_loop();
        if spins.is_multiple_of(SPINS) {
            if os::now_ns().saturating_sub(start) > LIMIT_NS {
                c_api::gate_finish(STOP_WAIT);
                break;
            }
            x4::thread::yield_now();
        }
    }
    Some(os::now_ns().saturating_sub(start))
}

/// The running pass waited for before the scripts (X4MP_V3_SCRIPTS=1): no write of theirs finds it at work.
pub(in super::super) fn wait_for_pass() {
    let _ = wait_over();
}

/// The running pass waited for, by a thread that is about to take a lock the pass may want (a temp zone it makes listens
/// to events): under that lock none of the waits here may begin. Off, or with no pass running, nothing.
pub(crate) fn before_lock() {
    if super::due() && !posts_keep::inside() {
        let _ = wait_over();
    }
}

/// One write of this cause counted, and the pass waited for.
fn hold(cause: Cause) {
    let count = match cause {
        Cause::Parent | Cause::Away => &MOVED,
        Cause::Pose => &SET[0],
        Cause::Velocity => &SET[1],
        Cause::Zone => &ZONES,
        Cause::Agent => &AGENTS,
        Cause::Weapons => &WEAPONS,
        Cause::Scope => &SCOPES,
        Cause::State => &STATES,
        Cause::Place => &PLACES,
    };
    count.fetch_add(1, Relaxed);
    if matches!(cause, Cause::Parent | Cause::Pose | Cause::Velocity) && stand::lets() {
        return;
    }
    if super::beside_scripts() {
        words::held();
    }
    radar::before_change();
    let start = os::now_ns();
    if let Some(ns) = wait_over() {
        WAITS.fetch_add(1, Relaxed);
        WAIT_NS.fetch_add(ns, Relaxed);
        let [waits, time, since] = &BY[cause as usize];
        waits.fetch_add(1, Relaxed);
        time.fetch_add(ns, Relaxed);
        since.fetch_add(start.saturating_sub(super::GO_NS.load(Relaxed)), Relaxed);
    }
}

/// In X4's place: the pass waited for (`N`: 0 a pose, 1 a velocity), then X4's AddOrder; the bank is written next.
extern "C" fn add_order<const N: usize>(manager: usize, id: usize, order: usize) -> usize {
    if super::due() && !posts_keep::inside() {
        hold(if N == 0 { Cause::Pose } else { Cause::Velocity });
    }
    image::address(ADD_ORDER).as_c_fn::<AddOrder>().map_or(0, |own| own(manager, id, order))
}

/// In X4's place, right after Move: the pass waited for, then X4's own call; the scripts are next.
extern "C" fn after_move(cache: usize) -> usize {
    if super::due()
        && let Some(ns) = wait_over()
    {
        SCRIPT[0].fetch_add(1, Relaxed);
        SCRIPT[1].fetch_add(ns, Relaxed);
    }
    image::address(AFTER_MOVE).as_c_fn::<AfterMove>().map_or(0, |own| own(cache))
}

/// In X4's place, before a zone's event takes the registry's lock: X4's own answer, the pass waited for.
extern "C" fn zone_defaults(zone_macro: usize) -> usize {
    let own = image::address(ZONE_DEFAULTS).as_c_fn::<ZoneDefaults>().map_or(0, |own| own(zone_macro));
    if super::due()
        && !posts_keep::inside()
        && own != 0
        && Address::new(own).offset(TEMP_ZONE).load_plain::<u8>() != 0
    {
        hold(Cause::Zone);
    }
    own
}

/// In X4's place, the events over: the standing pass goes on, then the universe's own Move.
extern "C" fn universe_move(universe: usize) -> usize {
    if super::due() && stand::go() {
        super::GO_NS.store(os::now_ns(), Relaxed);
    }
    let own = Address::new(Address::new(universe).load_plain::<usize>()).offset(MOVE_SLOT);
    Address::new(own.load_plain::<usize>()).as_c_fn::<UniverseMove>().map_or(0, |own| own(universe))
}

/// In X4's place, before a controller's agent is made: the pass waited for, then X4's own call.
extern "C" fn agent_new(controller: usize, parameters: usize, flag: u8) -> usize {
    if super::due() && !posts_keep::inside() {
        hold(Cause::Agent);
    }
    let own = image::address(ENGINE_PARAMETERS).as_c_fn::<EngineParameters>();
    own.map_or(0, |own| own(controller, parameters, flag))
}

/// Before a controller's agent is removed (engine_event's call there): the pass waited for. Only with the agent's making
/// ours too (3).
pub(crate) fn agent_leaves() {
    if super::due() && ORDER_SITES[4].installed() && !posts_keep::inside() {
        hold(Cause::Agent);
    }
}

/// Before a script's action on a ship's weapons: the pass waited for.
pub(super) fn before_weapons() {
    if super::due() && !posts_keep::inside() {
        hold(Cause::Weapons);
    }
}

/// Before an object's state changes (`state_writes`): the pass beside the scripts waited for, the radar's joined.
pub(super) fn before_state() {
    if super::beside_scripts() && !posts_keep::inside() {
        hold(Cause::State);
    }
}

/// Before an object's place changes (`place_writes`): the pass beside the scripts waited for.
pub(super) fn before_place() {
    hold(Cause::Place);
}

/// This thread is inside an agent update of the pass: it must not wait for its own end.
pub(super) fn in_the_pass() -> bool {
    posts_keep::inside()
}

/// Before the frame thread swaps a player's state in for the simulation (pilot_slots' scope, the UI replay's autopilot):
/// the pass beside the scripts or the menus waited for, so that every client's pass has read X4's own words. Not beside
/// Move, where the players' own updates open their scopes in every step.
pub(crate) fn before_scope() {
    early::scope();
    super::super::traffic_early::before_scope();
    before_words();
}

/// Before the picture's scope of a later player (pilot_present): the same beside the scripts. A pass beside the menus
/// goes on: it has the answers it needs of player 1's ship from before the release (`early_player`).
pub(crate) fn before_picture_scope() {
    early::scope();
    if super::beside_scripts() {
        before_words();
    }
}

/// A player's words change: a pass beside the scripts or the menus is waited for.
fn before_words() {
    if (super::beside_scripts() || early::out()) && !posts_keep::inside() && !scope_test::races() {
        hold(Cause::Scope);
    }
}

/// Before X4 changes player words for `ship` outside every scope: as `before_scope`, when a player flies it.
pub(crate) fn before_player_write(ship: Address) {
    if (super::beside_scripts() || early::out()) && path_transforms::has_player_controller(ship) {
        before_words();
    }
}

/// In X4's place, a player's ship set to a pose: the pass waited for, then X4's own reset.
extern "C" fn player_warp(controller: usize) -> usize {
    before_words();
    image::address(RESET_WORDS).as_c_fn::<ResetWords>().map_or(0, |own| own(controller))
}

/// C's `x4ppath_scope_begins` and `x4ppath_picture_scope_begins` (core/gate/hud_thread.h).
mod to_c {
    x4::c_api_function! { [] x4ppath scope_begins() = super::before_scope() }
    x4::c_api_function! { [] x4ppath picture_scope_begins() = super::before_picture_scope() }
}

/// A vtable's RVA in the running build.
fn rva(vtable: usize) -> u64 {
    vtable.wrapping_sub(image::base() as usize) as u64
}

/// A bullet or an effect: nothing of the pass reads one.
pub(super) fn light(vtable: usize) -> bool {
    [bullet::global::VTABLE.rva, effect_object::global::VTABLE.rva, effect_object_creator::global::VTABLE.rva]
        .into_iter()
        .any(|own| vtable == image::address(own).value())
}

/// One moved object of this class.
fn who(vtable: usize) {
    let class = rva(vtable);
    for [name, times] in &WHO {
        let free = name.compare_exchange(0, class, Relaxed, Relaxed);
        if free.is_ok() || free == Err(class) {
            times.fetch_add(1, Relaxed);
            return;
        }
    }
}

/// In X4's place (`AWAY`: Disconnect asks): the pass waited for, then X4's own answer.
extern "C" fn can_connect<const AWAY: bool>(
    object: usize,
    a: usize,
    b: usize,
    parent: usize,
    flag: usize,
) -> u8 {
    let vtable = Address::new(object).load_plain::<usize>();
    // An agent update of the pass itself makes temp zones: it must not wait for its own end.
    if super::due() && !posts_keep::inside() {
        let object = Address::new(object);
        if light(vtable) {
            LIGHT.fetch_add(1, Relaxed);
        } else if object.offset(component::PARENT.offset).load_plain::<usize>() == 0
            && !path_transforms::has_agent_controller(object)
        {
            NEW.fetch_add(1, Relaxed);
        } else {
            who(vtable);
            hold(if AWAY { Cause::Away } else { Cause::Parent });
        }
    }
    let own = Address::new(Address::new(vtable).offset(CAN_CONNECT).load_plain::<usize>());
    own.as_c_fn::<CanConnect>().map_or(0, |own| own(object, a, b, parent, flag))
}

/// X4's direct call number `n` goes to `code` through a jump of ours.
fn take_order(n: usize, fact: &'static facts::Site, code: Code) -> bool {
    let site = &ORDER_SITES[n];
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"pipe_path", None);
    let stub = ORDER_STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    ORDER_STUBS[n].set(Some(stub));
    site.aim_call(fact, c"pipe_path", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// At the arm of modes 2 and up: X4's six calls are ours; `agents` (3 and the scripts) an agent made too, `stands` (3)
/// Move's own call as well; the scripts beside the pass (`agents` alone) the actions on weapons and the writer of an
/// object's state too. False: refused, nothing changed.
pub(super) fn arm(agents: bool, stands: bool) -> bool {
    let weapons = agents && !stands;
    WEAPONS_OURS.store(u64::from(weapons), Relaxed);
    let counts =
        [&MOVED, &WAITS, &WAIT_NS, &WAIT_HELD, &NEW, &LIGHT, &ZONES, &AGENTS, &WEAPONS, &SCOPES, &STATES, &PLACES];
    let by = BY.iter().flatten();
    for counter in counts.into_iter().chain(&SET).chain(&SCRIPT).chain(WHO.iter().flatten()).chain(by) {
        counter.store(0, Relaxed);
    }
    let taken = take_through::<0>(&CALL, Code::of(can_connect::<false> as CanConnect))
        && take_through::<8>(&CALL_AWAY, Code::of(can_connect::<true> as CanConnect))
        && take_order(0, &ORDERS[0], Code::of(add_order::<0> as AddOrder))
        && take_order(1, &ORDERS[1], Code::of(add_order::<1> as AddOrder))
        && take_order(2, &SCRIPTS, Code::of(after_move as AfterMove))
        && take_order(3, &ZONE_ASK, Code::of(zone_defaults as ZoneDefaults))
        && (!agents || take_order(4, &AGENT_NEW, Code::of(agent_new as EngineParameters)))
        && (!stands || take_through::<16>(&MOVE, Code::of(universe_move as UniverseMove)))
        && (!weapons || take_order(5, &PLAYER_WARP, Code::of(player_warp as ResetWords)))
        && (!weapons || weapon_writes::arm())
        && (!weapons || state_writes::arm())
        && (!weapons || place_writes::arm());
    if !taken {
        restore();
    }
    taken
}

/// X4's call through a vtable goes through our word at `AT` in the page.
fn take_through<const AT: usize>(fact: &'static facts::Site, code: Code) -> bool {
    let site = &THROUGH_SITES[AT / size_of::<usize>()];
    if site.installed() {
        return true;
    }
    site.aim_call_through(fact, c"pipe_path", None);
    let page = WORD.get().or_else(|| OwnPage::<PAGE>::near(fact, |page| site.reaches(page.word::<0>())));
    let Some(page) = page else { return false };
    WORD.set(Some(page));
    let word = page.word::<AT>();
    word.store_code(code);
    site.aim_call_through(fact, c"pipe_path", Some(word));
    site.reaches(word) && site.install()
}

/// The nine sites.
fn sites() -> impl Iterator<Item = &'static Site> {
    THROUGH_SITES.iter().chain(&ORDER_SITES)
}

/// At the stop, no join due any more: X4's calls back. False: someone else changed one.
pub(super) fn restore() -> bool {
    let scripts = WEAPONS_OURS.swap(0, Relaxed) == 0 || {
        let weapons = weapon_writes::restore();
        let states = state_writes::restore();
        place_writes::restore() && states && weapons
    };
    sites().fold(scripts, |back, site| (!site.installed() || site.restore()) && back)
}

/// Not installed, or still ours (the tick check).
pub(super) fn owned() -> bool {
    sites().all(|site| !site.installed() || site.owned())
        && (WEAPONS_OURS.load(Relaxed) == 0
            || (weapon_writes::owned() && state_writes::owned() && place_writes::owned()))
}

/// The counts.
pub(super) fn status(row: &mut Row<'_>) {
    for (key, value) in [
        ("pipe_moved", &MOVED),
        ("pipe_moved_waits", &WAITS),
        ("pipe_moved_ns", &WAIT_NS),
        ("pipe_wait_held", &WAIT_HELD),
        ("pipe_moved_new", &NEW),
        ("pipe_moved_light", &LIGHT),
        ("pipe_set_pose", &SET[0]),
        ("pipe_set_velocity", &SET[1]),
        ("pipe_zone_asks", &ZONES),
        ("pipe_agents", &AGENTS),
        ("pipe_weapons", &WEAPONS),
        ("pipe_scopes", &SCOPES),
        ("pipe_states", &STATES),
        ("pipe_places", &PLACES),
        ("pipe_places_free", place_writes::counts()[0]),
        ("pipe_places_door", place_writes::counts()[1]),
        ("pipe_script_waits", &SCRIPT[0]),
        ("pipe_script_ns", &SCRIPT[1]),
    ] {
        row.u64(key, value.load(Acquire));
    }
    row.key("pipe_wait_by");
    for [waits, time, since] in &BY {
        row.append_u64(waits.load(Relaxed)).append_text(":");
        row.append_u64(time.load(Relaxed) / 1000).append_text(":");
        row.append_u64(since.load(Relaxed) / 1000).append_text(",");
    }
    row.key("pipe_moved_who");
    for [name, times] in WHO.iter().filter(|[_, times]| times.load(Relaxed) != 0) {
        row.append_hex_u64_digits(name.load(Relaxed), 7).append_text(":");
        row.append_u64(times.load(Relaxed)).append_text(",");
    }
}
