//! What faction present keeps: the exchange's scope (frame thread), the five patches (UI thread at
//! arming and restore), counters (interlocked) and the C tests' stand-ins. fpres_open, fpres_canonical,
//! fpres_sim_slot and fpres_sim_saved are pilot_present's (imports).
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::c_api::{
    AnchorFn, CastFn, ComponentFn, HostileFn, InfoFn, KnownFn, LiveFn, OwnerFn, PlayerFn, SetKnownFn,
    SlotFactionFn, TargetFn,
};
use super::types::{CREDIT_CALL_BYTES, JUMP_BYTES, PICTURES_X4S};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The "known to" entry's jump as written.
    pub known_patched: Cell<[u8; JUMP_BYTES]>,
    /// The "known to" entry is ours.
    pub known_installed: Flag,
    /// Answers of "known to" that the player faction's knowledge made yes (interlocked).
    pub known_shared: AtomicI64,
    /// A C test's "known to", None: X4's through the trampoline.
    pub known_test: Cell<Option<KnownFn>>,
    /// The "info unlocked" entry's jump as written.
    pub info_patched: Cell<[u8; JUMP_BYTES]>,
    /// The "info unlocked" entry is ours.
    pub info_installed: Flag,
    /// Own property's info answered unlocked (interlocked).
    pub info_own: AtomicI64,
    /// A C test's "info unlocked", None: X4's through the trampoline.
    pub info_test: Cell<Option<InfoFn>>,
    /// A C test's owner of a component, None: ui_trade's.
    pub owner_test: Cell<Option<OwnerFn>>,
    /// The character lookup's jump as written.
    pub cast_patched: Cell<[u8; JUMP_BYTES]>,
    /// The character lookup's entry is ours.
    pub cast_installed: Flag,
    /// Lookups asked for the player faction in a player faction's place (interlocked).
    pub cast_player: AtomicI64,
    /// A C test's character lookup, None: X4's through the trampoline.
    pub cast_test: Cell<Option<CastFn>>,
    /// The UI player faction's tail jump as written.
    pub ui_owner_patched: Cell<[u8; JUMP_BYTES]>,
    /// The UI player faction's tail jump is ours (gate.faction_ui_owner).
    pub ui_owner_installed: Flag,
    /// The UI player faction answered as the slot's own faction (interlocked).
    pub ui_owner_answers: AtomicI64,
    /// The UI hostility test's entry jump as written.
    pub hostile_patched: Cell<[u8; JUMP_BYTES]>,
    /// The UI hostility test's entry is ours (gate.faction_ui_owner).
    pub hostile_installed: Flag,
    /// Hostility tests asked with the slot's own faction as the player object's owner (interlocked).
    pub hostile_answers: AtomicI64,
    /// Hostility tests that opened the presentation scope for the call (interlocked).
    pub hostile_scoped: AtomicI64,
    /// A C test's hostility test, None: X4's through the trampoline.
    pub hostile_test: Cell<Option<HostileFn>>,
    /// The relation answer's entry jump as written.
    pub target_patched: Cell<[u8; JUMP_BYTES]>,
    /// The relation answer's entry is ours (gate.faction_ui_owner).
    pub target_installed: Flag,
    /// Relation answers asked with the slot's own faction as the player object's owner (interlocked).
    pub target_answers: AtomicI64,
    /// A C test's relation answer, None: X4's through the trampoline on faction present's own page.
    pub target_test: Cell<Option<TargetFn>>,
    /// A C test's player object, None: the universe's.
    pub target_player_test: Cell<Option<PlayerFn>>,
    /// Our own near page: the relation answer's stub and trampoline (null before its install).
    pub own_page: Cell<Address>,
    /// Armed by gate.faction_present(1) (UI thread).
    pub armed: Flag,
    /// While a scope holds the exchange: the slot's own faction (frame thread).
    pub own: Cell<Address>,
    /// While a scope holds the exchange: the tree's anchor.
    pub anchor_open: Cell<Address>,
    /// While a scope holds the exchange: the cell of g_PlayerFaction.
    pub cell_open: Cell<Address>,
    /// The last refusal, "-" none (the status row).
    pub why: Cell<CText>,
    /// Exchanges made (interlocked).
    pub swaps: AtomicI64,
    /// Scope entries refused (interlocked).
    pub refused: AtomicI64,
    /// Scope exits that found g_PlayerFaction changed inside (interlocked).
    pub changed: AtomicI64,
    /// Scope exits that found the tree broken after the exchange back (interlocked).
    pub broken: AtomicI64,
    /// Build scopes opened (interlocked).
    pub sim_scopes: AtomicI64,
    /// The slot of the last exchange.
    pub slot_last: Cell<u32>,
    /// While a scope holds it: the universe's player character whose fields moved (null: none).
    pub player_open: Cell<Address>,
    /// While a scope holds it: the player character's owner (bit 0) and cover (bit 1) moved to the slot's.
    pub moved: Cell<u32>,
    /// Scopes closed (interlocked).
    pub left: AtomicI64,
    /// Scopes that moved the player character's owner or cover (interlocked).
    pub moves: AtomicI64,
    /// Moved fields put back (interlocked).
    pub restored: AtomicI64,
    /// Moved fields X4 changed inside the scope, left as X4 wrote them (interlocked).
    pub kept: AtomicI64,
    /// Moved fields found at a step's start, put back there (interlocked; must stay 0).
    pub tick_moved: AtomicI64,
    /// A C test's tree anchor, None: X4's faction table.
    pub anchor_test: Cell<Option<AnchorFn>>,
    /// A C test's faction of a slot, None: ui_trade's.
    pub slot_faction_test: Cell<Option<SlotFactionFn>>,
    /// Spaces made known to a player's own faction (interlocked).
    pub discovered: AtomicI64,
    /// native_gate_faction_discover (gate.faction_discover; UI thread).
    pub discover_on: Flag,
    /// A C test's SetKnown, None: X4's (the space's vtable).
    pub set_known_test: Cell<Option<SetKnownFn>>,
    /// native_gate_company_vision (gate.company_vision; UI thread).
    pub vision_on: Flag,
    /// native_gate_company_known (gate.company_vision's second argument; UI thread).
    pub own_known: Flag,
    /// Company vision's three sites are ours.
    pub vision_installed: Flag,
    /// Company vision's own near page, null before its first arming (pilot_slots' pslot_alloc_page gives it).
    pub vision_page: Cell<Address>,
    /// The source test's call as written.
    pub source_patched: Cell<[u8; JUMP_BYTES]>,
    /// The live-view entry's SetKnown call as written.
    pub credit_patched: Cell<[u8; CREDIT_CALL_BYTES]>,
    /// The live-view test's entry jump as written.
    pub view_patched: Cell<[u8; JUMP_BYTES]>,
    /// The slot of the presentation frame now, 0 none (set for every slot, slot 1 too; frame thread).
    pub view_slot: Cell<u32>,
    /// Live-view answers by the local company (interlocked).
    pub view_company: AtomicI64,
    /// Live-view answers left to X4's shared test (interlocked).
    pub view_shared: AtomicI64,
    /// Of the local company's answers: X4's radars saw it, none of the company's did (interlocked).
    pub view_other: AtomicI64,
    /// Snapshots of stations the local company does not know, asked for in its own view (interlocked).
    pub view_unnamed: AtomicI64,
    /// Live-view finds that no company was told of (interlocked).
    pub credited_nobody: AtomicI64,
    /// Whose the station table's entry for "has a snapshot" is, a PICTURES_ value (UI thread at arming and restore).
    pub pictures: Cell<u32>,
    /// Lookups that found a table full (interlocked).
    pub vision_full: AtomicI64,
    /// Finds that no longer had a place in the list of what is to be made known (interlocked).
    pub known_full: AtomicI64,
    /// Company vision's last refusal, "-" none.
    pub vision_why: Cell<CText>,
    /// A C test's source test, None: X4's (owned by the player faction).
    pub source_test: Cell<Option<LiveFn>>,
    /// A C test's live-view test, None: X4's through the trampoline.
    pub live_test: Cell<Option<LiveFn>>,
    /// A C test's "has a snapshot" of a station, None: X4's.
    pub pictured_test: Cell<Option<LiveFn>>,
    /// A C test's component of a runtime ID, None: X4's (ui_replay's lookup).
    pub component_test: Cell<Option<ComponentFn>>,
}

/// The one state.
pub static STATE: State = State {
    known_patched: Cell::new([0; JUMP_BYTES]),
    known_installed: Flag::new(false),
    known_shared: AtomicI64::new(0),
    known_test: Cell::new(None),
    info_patched: Cell::new([0; JUMP_BYTES]),
    info_installed: Flag::new(false),
    info_own: AtomicI64::new(0),
    info_test: Cell::new(None),
    owner_test: Cell::new(None),
    cast_patched: Cell::new([0; JUMP_BYTES]),
    cast_installed: Flag::new(false),
    cast_player: AtomicI64::new(0),
    cast_test: Cell::new(None),
    ui_owner_patched: Cell::new([0; JUMP_BYTES]),
    ui_owner_installed: Flag::new(false),
    ui_owner_answers: AtomicI64::new(0),
    hostile_patched: Cell::new([0; JUMP_BYTES]),
    hostile_installed: Flag::new(false),
    hostile_answers: AtomicI64::new(0),
    hostile_scoped: AtomicI64::new(0),
    hostile_test: Cell::new(None),
    target_patched: Cell::new([0; JUMP_BYTES]),
    target_installed: Flag::new(false),
    target_answers: AtomicI64::new(0),
    target_test: Cell::new(None),
    target_player_test: Cell::new(None),
    own_page: Cell::new(Address::NULL),
    armed: Flag::new(false),
    own: Cell::new(Address::NULL),
    anchor_open: Cell::new(Address::NULL),
    cell_open: Cell::new(Address::NULL),
    why: Cell::new(CText::of(c"-")),
    swaps: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    changed: AtomicI64::new(0),
    broken: AtomicI64::new(0),
    sim_scopes: AtomicI64::new(0),
    slot_last: Cell::new(0),
    player_open: Cell::new(Address::NULL),
    moved: Cell::new(0),
    left: AtomicI64::new(0),
    moves: AtomicI64::new(0),
    restored: AtomicI64::new(0),
    kept: AtomicI64::new(0),
    tick_moved: AtomicI64::new(0),
    anchor_test: Cell::new(None),
    slot_faction_test: Cell::new(None),
    discovered: AtomicI64::new(0),
    discover_on: Flag::new(false),
    set_known_test: Cell::new(None),
    vision_on: Flag::new(false),
    own_known: Flag::new(false),
    vision_installed: Flag::new(false),
    vision_page: Cell::new(Address::NULL),
    source_patched: Cell::new([0; JUMP_BYTES]),
    credit_patched: Cell::new([0; CREDIT_CALL_BYTES]),
    view_patched: Cell::new([0; JUMP_BYTES]),
    view_slot: Cell::new(0),
    view_company: AtomicI64::new(0),
    view_shared: AtomicI64::new(0),
    view_other: AtomicI64::new(0),
    view_unnamed: AtomicI64::new(0),
    credited_nobody: AtomicI64::new(0),
    pictures: Cell::new(PICTURES_X4S),
    vision_full: AtomicI64::new(0),
    known_full: AtomicI64::new(0),
    vision_why: Cell::new(CText::of(c"-")),
    source_test: Cell::new(None),
    live_test: Cell::new(None),
    pictured_test: Cell::new(None),
    component_test: Cell::new(None),
};
