//! What the C unit sees of faction present while C code still reads it (tools/dev/rust_shell.py), its calls into X4
//! (the trampolines, the vtables) and C tests' stand-ins, and its C neighbours: pilot_present's scope variables,
//! ui_trade's player faction cell, owners and slot factions, the other scopes' saved factions, research_owner's
//! library swap, pilot_slots' near page, view points' after-connect hook, the status registry.
use x4::c::*;
use x4::data::{
    character_library, component, entity, faction, faction_table, faction_tree_node as node, info_manager,
    known_set,
};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::*;
use super::{answers_resolve, discover_apply, entries_install, lua_export, presence_arm, scope_apply};
use super::{status_write, tree_read, tree_write, vision_apply, vision_install};

/// X4's "known to": (set, faction) -> known (fpres_known_fn).
pub type KnownFn = extern "C" fn(*mut void, *mut void) -> u8;
/// X4's "info unlocked": (manager, kind, component) -> unlocked (fpres_info_fn).
pub type InfoFn = extern "C" fn(*mut void, c_int, *mut u8) -> u8;
/// X4's character lookup: (definitions, tags, a3, factions, flag, a6) -> definition (fpres_cast_fn).
pub type CastFn = extern "C" fn(*mut void, *mut void, *mut void, *mut u8, u8, *mut void) -> *mut void;
/// X4's UI hostility test: (faction, object, cover flag) -> hostile (fpres_hostile_fn).
pub type HostileFn = extern "C" fn(*mut u8, *mut u8, u8) -> u8;
/// X4's relation answer of an object: (answer, component, connection name) -> answer (fpres_target_fn).
pub type TargetFn = extern "C" fn(*mut u8, u64, *const c_char) -> *mut u8;
/// A C test's player object of the universe (fpres_target_player_test).
pub type PlayerFn = extern "C" fn() -> *mut u8;
/// X4's owner of an object through its vtable: (object) -> faction.
type OwnerSlotFn = extern "C" fn(*mut u8) -> *mut u8;
/// A C test's owner of a component (fpres_owner_test).
pub type OwnerFn = extern "C" fn(*mut void) -> *mut void;
/// A C test's tree anchor (fpres_anchor_test).
pub type AnchorFn = extern "C" fn() -> Address;
/// A C test's faction of a slot (fpres_slot_faction_test).
pub type SlotFactionFn = extern "C" fn(c_uint) -> *mut void;
/// A C test's SetKnown (fpres_set_known_test).
pub type SetKnownFn = extern "C" fn(*mut void, *mut void);
/// X4's source test, live-view test and "has a snapshot" of a station: (object) -> yes (fpres_source_test,
/// fpres_live_test, fpres_pictured_test).
pub type LiveFn = extern "C" fn(*mut void) -> u8;
/// X4's SetKnown at the live-view entry as it calls it: (object, faction, flag) (fpres_credit).
pub type CreditFn = extern "C" fn(*mut void, *mut void, u8);
/// A C test's component of a runtime ID, NULL gone (fpres_component_test).
pub type ComponentFn = extern "C" fn(u64) -> *mut u8;
/// X4's IsClass through a space's vtable: (space, class) -> byte answer.
type IsClassFn = extern "C" fn(*mut void, c_int) -> u8;
/// X4's SetKnown through a space's vtable: (space, faction, 1).
type SetKnownSlotFn = extern "C" fn(*mut void, *mut void, u8);

/// The status methods' buffer: the widest row, COMPANY_VISION, with every number at its longest.
pub const STATUS_BYTES: usize = 1536;

/// C's hash_ok(X4B(base, rva), size, sha) on a pinned function.
pub fn pin_holds_in(base: Address, pin: &Function) -> bool {
    x4::mem::hash_ok_at(image::address_in(base, pin.rva).as_c(), pin.size, pin.sha())
}

/// pilot_slots' near page (pslot_page), None when there is none.
pub fn slots_code_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(slots_page().as_c())
}

/// Faction present's own near page (the relation answer's stub and trampoline), allocated on the first ask
/// (pslot_alloc_page); None when there is none.
pub fn own_code_page() -> Option<CodePage<PAGE_BYTES>> {
    if STATE.own_page.get().is_null() {
        STATE.own_page.set(own_page_alloc());
    }
    CodePage::from_c(STATE.own_page.get().as_c())
}

/// The tree node that holds a faction (C's `faction - FPRES_N_FACTION`).
pub fn node_of(faction_at: Address) -> Address {
    Address::new(faction_at.value().wrapping_sub(node::proposed::FACTION))
}

/// The faction in a node of X4's faction tree (node_of's inverse).
pub fn faction_of_node(node_at: Address) -> Address {
    node_at.offset(node::proposed::FACTION)
}

/// The cell of g_PlayerFaction (fpres_cell: a C test's (C data, c_shared.h), else ui_trade's).
pub fn cell() -> Address {
    if cell_test_set() != 0 { cell_from_test() } else { player_faction_cell() }
}

/// Slot k's own faction (a C test's, else ui_trade's).
pub fn slot_faction(k: c_uint) -> Address {
    match STATE.slot_faction_test.get() {
        Some(test) => Address::new(test(k) as usize),
        None => trade_slot_faction(k),
    }
}

/// A component's owner faction (a C test's, else ui_trade's).
pub fn owner_of(object: Opaque) -> Address {
    match STATE.owner_test.get() {
        Some(test) => Address::new(test(object.value() as *mut void) as usize),
        None => trade_owner(object),
    }
}

/// The live component of a runtime ID, NULL gone or none (a C test's, else ui_replay's lookup of X4's).
pub fn component_by_id(runtime: u64) -> Address {
    match STATE.component_test.get() {
        Some(test) => Address::new(test(runtime) as usize),
        None => replay_component(runtime),
    }
}

/// X4's own code at a trampoline of pilot_slots' page, as C casts `pslot_page + offset`.
fn trampoline<F: x4::facts::CFn>(offset: u32) -> F {
    Address::new(slots_page().value().wrapping_add(offset as usize)).as_c_fn::<F>().expect("trampoline")
}

/// "known to" as the entry calls it: a C test's, else X4's through the trampoline.
pub fn known_original() -> KnownFn {
    STATE.known_test.get().unwrap_or_else(|| trampoline::<KnownFn>(KNOWN_TRAMPOLINE))
}

/// One call of "known to".
pub fn known_call(original: KnownFn, set: Opaque, faction_at: Opaque) -> u8 {
    original(set.value() as *mut void, faction_at.value() as *mut void)
}

/// "info unlocked" as the entry calls it: a C test's, else X4's through the trampoline.
pub fn info_original() -> InfoFn {
    STATE.info_test.get().unwrap_or_else(|| trampoline::<InfoFn>(INFO_TRAMPOLINE))
}

/// One call of "info unlocked".
pub fn info_call(original: InfoFn, manager: Opaque, kind: c_int, component_at: Address) -> u8 {
    original(manager.value() as *mut void, kind, component_at.as_c())
}

/// The character lookup as the entry calls it: a C test's, else X4's through the trampoline.
pub fn cast_original() -> CastFn {
    STATE.cast_test.get().unwrap_or_else(|| trampoline::<CastFn>(CAST_TRAMPOLINE))
}

/// One call of the character lookup with the caller's factions.
pub fn cast_call(original: CastFn, first: [Opaque; 3], factions: Address, flag: u8, a6: Opaque) -> Opaque {
    let [definitions, tags, a3] = first.map(|v| v.value() as *mut void);
    Opaque::of_value(original(definitions, tags, a3, factions.as_c(), flag, a6.value() as *mut void) as usize)
}

/// One call of the character lookup with our list in the caller's place (C's `asked` on the stack).
pub fn cast_asked(original: CastFn, first: [Opaque; 3], asked: &mut [u8], flag: u8, a6: Opaque) -> Opaque {
    let [definitions, tags, a3] = first.map(|v| v.value() as *mut void);
    Opaque::of_value(
        original(definitions, tags, a3, asked.as_mut_ptr(), flag, a6.value() as *mut void) as usize
    )
}

/// The "known to" wrapper the entry's stub reaches: the hook under its C name.
pub fn known_code() -> Code {
    Code::of::<KnownFn>(c_functions::fpres_known_to)
}

/// The "info unlocked" wrapper the entry's stub reaches.
pub fn info_code() -> Code {
    Code::of::<InfoFn>(c_functions::fpres_info)
}

/// The character lookup's wrapper the entry's stub reaches.
pub fn cast_code() -> Code {
    Code::of::<CastFn>(c_functions::fpres_cast)
}

/// "known to"'s first two instructions as X4 has them (fpres_known_head).
pub fn known_head() -> [u8; LONG_HEAD_BYTES] {
    core::array::from_fn(|i| known_head_byte(i as c_uint))
}

/// "info unlocked"'s first two instructions as X4 has them (fpres_info_head).
pub fn info_head() -> [u8; LONG_HEAD_BYTES] {
    core::array::from_fn(|i| info_head_byte(i as c_uint))
}

/// The character lookup's first instruction as X4 has it (fpres_cast_head).
pub fn cast_head() -> [u8; JUMP_BYTES] {
    core::array::from_fn(|i| cast_head_byte(i as c_uint))
}

/// Entry i of the lookup's pins (fpres_pin_table): its RVA, its bytes, how many count.
pub fn pin_at(i: c_uint) -> (u32, [u8; PIN_BYTES], usize) {
    let bytes = core::array::from_fn(|j| pin_byte(i, j as c_uint));
    (pin_rva(i), bytes, usize::from(pin_size(i)).min(PIN_BYTES))
}

/// X4's IsClass through the space's vtable (slot 573 is_class: a plain entry load, the byte answer).
pub fn is_class(vtable: Address, space: Address, class: u32) -> u8 {
    let entry = vtable.offset(component::slot::IS_CLASS.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<IsClassFn>().expect("is_class entry");
    call(space.as_c().cast(), class as c_int)
}

/// X4's owner of the object through its vtable (entity slot 706 get_owner: a cover's owner when covered).
pub fn owner_through_slot(object: Address) -> Address {
    let vtable = Address::new(object.load_plain::<usize>());
    let entry = vtable.offset(entity::slot::GET_OWNER.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<OwnerSlotFn>().expect("get_owner entry");
    Address::new(call(object.as_c()) as usize)
}

/// The UI player faction's wrapper its tail jump's stub reaches.
pub fn ui_owner_code() -> Code {
    Code::of::<OwnerSlotFn>(c_functions::fpres_ui_owner)
}

/// The UI hostility test as the entry calls it: a C test's, else X4's through the trampoline.
pub fn hostile_original() -> HostileFn {
    STATE.hostile_test.get().unwrap_or_else(|| trampoline::<HostileFn>(HOSTILE_TRAMPOLINE))
}

/// One call of the UI hostility test.
pub fn hostile_call(original: HostileFn, faction_at: Address, object: Address, flag: u8) -> u8 {
    original(faction_at.as_c(), object.as_c(), flag)
}

/// The UI hostility test's wrapper its entry's stub reaches.
pub fn hostile_code() -> Code {
    Code::of::<HostileFn>(c_functions::fpres_hostile)
}

/// The relation answer as the entry calls it: a C test's, else X4's through the trampoline on our own page.
pub fn target_original() -> TargetFn {
    STATE.target_test.get().unwrap_or_else(|| {
        Address::new(STATE.own_page.get().value().wrapping_add(TARGET_TRAMPOLINE as usize))
            .as_c_fn::<TargetFn>()
            .expect("fpres_page trampoline")
    })
}

/// One call of the relation answer (the answer record and the connection name pass through unread).
pub fn target_call(original: TargetFn, out: Opaque, component: u64, connection: Opaque) -> Opaque {
    Opaque::of_value(original(out.value() as *mut u8, component, connection.value() as *const c_char) as usize)
}

/// The universe's player object the relation answer reads: a C test's, else X4's (none: null).
pub fn target_player() -> Address {
    match STATE.target_player_test.get() {
        Some(player) => at(player()),
        None => universe_player(),
    }
}

/// The relation answer's wrapper its entry's stub reaches.
pub fn target_code() -> Code {
    Code::of::<TargetFn>(c_functions::fpres_target)
}

/// X4's SetKnown(owner, 1) through the space's vtable (slot 758 set_known).
pub fn set_known(vtable: Address, space: Address, owner: Address) {
    let entry = vtable.offset(component::slot::SET_KNOWN.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<SetKnownSlotFn>().expect("set_known entry");
    call(space.as_c().cast(), owner.as_c().cast(), 1);
}

/// A C test's SetKnown in X4's place.
pub fn set_known_by_test(test: SetKnownFn, space: Address, owner: Address) {
    test(space.as_c().cast(), owner.as_c().cast());
}

/// Company vision's own near page, None before its first arming.
pub fn vision_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(STATE.vision_page.get().as_c())
}

/// X4's source test at the owner update (owned by the player faction): a C test's, else X4's own function.
pub fn source_call(object: Opaque) -> u8 {
    let call = STATE.source_test.get().unwrap_or_else(|| {
        image::address_in(pnat_base(), vision_install::SOURCE_TARGET)
            .as_c_fn::<LiveFn>()
            .expect("source test")
    });
    call(object.value() as *mut void)
}

/// X4's live-view test: a C test's, else X4's through company vision's trampoline.
pub fn live_call(object: Opaque) -> u8 {
    let call = STATE.live_test.get().unwrap_or_else(|| {
        let at = vision_page().and_then(|page| page.address_at(VIEW_TRAMPOLINE)).expect("view trampoline");
        at.as_c_fn::<LiveFn>().expect("view trampoline")
    });
    call(object.value() as *mut void)
}

/// X4's "has a snapshot" of a station: a C test's, else X4's own function.
pub fn pictured_call(station: Opaque) -> u8 {
    let call = STATE.pictured_test.get().unwrap_or_else(|| {
        image::address_in(pnat_base(), vision_install::SNAPSHOT_TARGET)
            .as_c_fn::<LiveFn>()
            .expect("snapshot test")
    });
    call(station.value() as *mut void)
}

/// X4's SetKnown(faction, flag) on an object through its vtable (slot 758), or a C test's.
pub fn set_known_flag(object: Address, faction_at: Address, flag: u8) {
    if let Some(test) = STATE.set_known_test.get() {
        return set_known_by_test(test, object, faction_at);
    }
    let vtable = Address::new(object.load_plain::<usize>());
    let entry = vtable.offset(component::slot::SET_KNOWN.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<SetKnownSlotFn>().expect("set_known entry");
    call(object.as_c().cast(), faction_at.as_c().cast(), flag);
}

/// The source test's wrapper the stub reaches.
pub fn source_code() -> Code {
    Code::of::<LiveFn>(c_functions::fpres_source)
}

/// The space owner test's wrapper the stub reaches (Zone and Sector slot 129).
pub fn space_code() -> Code {
    Code::of::<LiveFn>(c_functions::fpres_space)
}

/// The SetKnown call's wrapper the stub reaches.
pub fn credit_code() -> Code {
    Code::of::<CreditFn>(c_functions::fpres_credit)
}

/// The live-view test's wrapper the stub reaches.
pub fn live_code() -> Code {
    Code::of::<LiveFn>(c_functions::fpres_live)
}

/// The wrapper of a station's "has a snapshot" that X4's table for stations holds.
pub fn pictured_code() -> Code {
    Code::of::<LiveFn>(c_functions::fpres_pictured)
}

/// The COMPANY_VISION status text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn vision_status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row(pointer, STATUS_BYTES, status_write::vision_status);
    let n = srow_done(CText::of(c"company_vision_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"faction_present_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// An address C hands over, as ours.
fn at(pointer: *const u8) -> Address {
    Address::new(pointer as usize)
}

/// A C string C hands over (a faction id), its bytes before the NUL; C reads it unchecked.
fn id_of(id: *const c_char) -> &'static [u8] {
    cstr(id).expect("faction id")
}

x4::c_api! {
    module "players/factions/faction_present" prefix x4fpres;
    state {
        fpres_anchor_test: Option<extern "C" fn() -> Address> = STATE.anchor_test;
        fpres_armed: c_int = STATE.armed;
        fpres_broken: Volatile<i64> = STATE.broken;
        fpres_cast_player: Volatile<i64> = STATE.cast_player;
        fpres_cast_test: Option<extern "C" fn(*mut void, *mut void, *mut void, *mut u8, u8, *mut void) -> *mut void> =
            STATE.cast_test;
        fpres_changed: Volatile<i64> = STATE.changed;
        fpres_discover_on: c_int = STATE.discover_on;
        fpres_discovered: Volatile<i64> = STATE.discovered;
        fpres_hostile_answers: Volatile<i64> = STATE.hostile_answers;
        fpres_hostile_scoped: Volatile<i64> = STATE.hostile_scoped;
        fpres_hostile_test: Option<extern "C" fn(*mut u8, *mut u8, u8) -> u8> = STATE.hostile_test;
        fpres_target_answers: Volatile<i64> = STATE.target_answers;
        fpres_target_player_test: Option<extern "C" fn() -> *mut u8> = STATE.target_player_test;
        fpres_target_test: Option<extern "C" fn(*mut u8, u64, *const c_char) -> *mut u8> = STATE.target_test;
        fpres_info_own: Volatile<i64> = STATE.info_own;
        fpres_kept: Volatile<i64> = STATE.kept;
        fpres_left: Volatile<i64> = STATE.left;
        fpres_moved: c_uint = STATE.moved;
        fpres_moves: Volatile<i64> = STATE.moves;
        fpres_restored: Volatile<i64> = STATE.restored;
        fpres_tick_moved: Volatile<i64> = STATE.tick_moved;
        fpres_info_test: Option<extern "C" fn(*mut void, c_int, *mut u8) -> u8> = STATE.info_test;
        fpres_known_shared: Volatile<i64> = STATE.known_shared;
        fpres_known_test: Option<extern "C" fn(*mut void, *mut void) -> u8> = STATE.known_test;
        fpres_owner_test: Option<extern "C" fn(*mut void) -> *mut void> = STATE.owner_test;
        fpres_refused: Volatile<i64> = STATE.refused;
        fpres_set_known_test: Option<extern "C" fn(*mut void, *mut void)> = STATE.set_known_test;
        fpres_sim_scopes: Volatile<i64> = STATE.sim_scopes;
        fpres_slot_faction_test: Option<extern "C" fn(c_uint) -> *mut void> = STATE.slot_faction_test;
        fpres_slot_last: c_uint = STATE.slot_last;
        fpres_swaps: Volatile<i64> = STATE.swaps;
        fpres_ui_owner_answers: Volatile<i64> = STATE.ui_owner_answers;
        fpres_why: CText = STATE.why;
        fpres_vision_on: c_int = STATE.vision_on;
        fpres_own_known: c_int = STATE.own_known;
        fpres_vision_installed: c_int = STATE.vision_installed;
        fpres_view_slot: c_uint = STATE.view_slot;
        fpres_view_company: Volatile<i64> = STATE.view_company;
        fpres_view_shared: Volatile<i64> = STATE.view_shared;
        fpres_view_unnamed: Volatile<i64> = STATE.view_unnamed;
        fpres_credited_nobody: Volatile<i64> = STATE.credited_nobody;
        fpres_pictures: c_uint = STATE.pictures;
        fpres_source_test: Option<extern "C" fn(*mut void) -> u8> = STATE.source_test;
        fpres_live_test: Option<extern "C" fn(*mut void) -> u8> = STATE.live_test;
        fpres_pictured_test: Option<extern "C" fn(*mut void) -> u8> = STATE.pictured_test;
        fpres_component_test: Option<extern "C" fn(u64) -> *mut u8> = STATE.component_test;
    }
    functions {
        #[hook] fn fpres_known_to(set: *mut void, faction: *mut void) -> u8 =
            answers_resolve::known_to(Opaque::of_value(set as usize), Opaque::of_value(faction as usize));
        #[hook] fn fpres_info(manager: *mut void, kind: c_int, component: *mut u8) -> u8 =
            answers_resolve::info(Opaque::of_value(manager as usize), kind, at(component));
        #[hook] fn fpres_cast(definitions: *mut void, tags: *mut void, a3: *mut void, factions: *mut u8, flag: u8,
            a6: *mut void) -> *mut void = answers_resolve::cast(
                Opaque::of_value(definitions as usize), Opaque::of_value(tags as usize), Opaque::of_value(a3 as usize),
                at(factions), flag, Opaque::of_value(a6 as usize)).value() as *mut void;
        #[hook] fn fpres_ui_owner(player: *mut u8) -> *mut u8 = answers_resolve::ui_owner(at(player)).as_c();
        #[hook] fn fpres_hostile(faction: *mut u8, object: *mut u8, flag: u8) -> u8 =
            answers_resolve::hostile(at(faction), at(object), flag);
        #[hook] fn fpres_target(out: *mut u8, component: u64, connection: *const c_char) -> *mut u8 =
            answers_resolve::target(Opaque::of_value(out as usize), component,
                Opaque::of_value(connection as usize)).value() as *mut u8;
        #[hook] fn fpres_source(object: *mut void) -> u8 = vision_apply::source(Opaque::of_value(object as usize));
        #[hook] fn fpres_space(object: *mut void) -> u8 = vision_apply::space(Opaque::of_value(object as usize));
        #[hook] fn fpres_credit(object: *mut void, faction: *mut void, flag: u8) =
            vision_apply::credit(Opaque::of_value(object as usize), Opaque::of_value(faction as usize), flag);
        #[hook] fn fpres_live(object: *mut void) -> u8 = vision_apply::live(Opaque::of_value(object as usize));
        #[hook] fn fpres_pictured(station: *mut void) -> u8 =
            vision_apply::pictured(Opaque::of_value(station as usize));
        fn fpres_vision_stamp(observer: u64, ids: *const u64, count: usize) =
            vision_apply::stamp(observer, at(ids.cast()), count);
        fn fpres_vision_all() -> c_int = flag(vision_apply::on());
        fn fpres_vision_clear() = vision_apply::clear();
        fn fpres_vision_seen(company: c_uint) -> i64 = vision_apply::counter(&vision_apply::SEEN, company);
        fn fpres_vision_credited(company: c_uint) -> i64 = vision_apply::counter(&vision_apply::CREDITED, company);
        fn fpres_vision_sources(company: c_uint) -> i64 = vision_apply::counter(&vision_apply::SOURCES, company);
        fn fpres_vision_own_known(company: c_uint) -> i64 = vision_apply::counter(&vision_apply::OWN_KNOWN, company);
        fn fpres_arm() -> c_int = flag(presence_arm::arm());
        fn fpres_restore() = presence_arm::restore();
        fn fpres_enter(slot: c_uint) -> c_int = flag(scope_apply::enter(slot));
        fn fpres_needs_scope(slot: c_uint) -> c_int = flag(scope_apply::needs_scope(slot));
        fn fpres_leave() = scope_apply::leave();
        fn fpres_tick() = scope_apply::tick();
        fn fpres_view_mark(slot: c_uint) = scope_apply::view_mark(slot);
        fn fpres_sim_enter(container: *mut void) -> c_int = flag(scope_apply::sim_enter(Opaque::of_value(container as usize)));
        fn fpres_sim_leave() = scope_apply::sim_leave();
        fn fpres_pool_faction(faction: *const u8) -> c_int = flag(answers_resolve::pool_faction(at(faction)));
        fn fpres_discover(object: *mut void) = discover_apply::discover(Opaque::of_value(object as usize));
        fn fpres_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn fpres_true_player() -> *mut void = answers_resolve::true_player().value() as *mut void;
        fn fpres_get(at_c: *const u8) -> *mut void = tree_read::link(at(at_c)).as_c().cast();
        fn fpres_put(at_c: *mut u8, value: *mut void) = tree_write::put(at(at_c), Address::new(value as usize));
        fn fpres_key(at_c: *const u8) -> u64 = tree_read::word(at(at_c));
        fn fpres_hash(id: *const c_char) -> u64 = tree_read::hash(id_of(id));
        fn fpres_find(anchor: *const u8, key: u64) -> Address = tree_read::find(at(anchor), key);
        fn fpres_listed(anchor: *const u8, faction: *const u8) -> c_int =
            flag(tree_read::listed(at(anchor), at(faction)));
        fn fpres_named(faction: *const u8, id: *const c_char) -> c_int =
            flag(tree_read::named(at(faction), id_of(id)));
        fn fpres_holds(faction: *const u8) -> c_int = flag(scope_apply::holds(at(faction)));
        fn fpres_company(id: *const c_char) -> *mut void = scope_apply::company(id_of(id)).value() as *mut void;
        fn fpres_exchange(anchor: *mut u8, a: *mut u8, b: *mut u8) = tree_write::exchange(at(anchor), at(a), at(b));
        fn fpres_pins() -> c_int = flag(entries_install::pins());
    }
    lua {
        lua_faction_discover = lua_export::faction_discover;
        lua_faction_present = lua_export::faction_present;
        lua_faction_present_status = lua_export::faction_present_status;
        lua_faction_present_open = lua_export::faction_present_open;
        lua_faction_ui_owner = lua_export::faction_ui_owner;
        lua_company_vision = lua_export::company_vision;
        lua_company_vision_status = lua_export::company_vision_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn slots_page() -> Address = "pslot_page";
        fn slots_page_alloc() -> Address = "(pslot_page = pslot_alloc_page())";
        fn own_page_alloc() -> Address = "pslot_alloc_page()";
        fn universe_player() -> Address = "(unsigned char *)x4_universe_player(x4_universe_get()).raw";
        fn open() -> c_int = "fpres_open";
        fn set_open(on: c_int) = "(void)(fpres_open = on)";
        fn canonical() -> Opaque = "fpres_canonical";
        fn set_canonical(value: Opaque) = "(void)(fpres_canonical = value)";
        fn sim_slot() -> c_uint = "fpres_sim_slot";
        fn set_sim_slot(k: c_uint) = "(void)(fpres_sim_slot = k)";
        fn sim_saved() -> Opaque = "fpres_sim_saved";
        fn set_sim_saved(value: Opaque) = "(void)(fpres_sim_saved = value)";
        fn probe_frame() -> c_int = "InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0";
        fn replaying() -> c_int = "InterlockedCompareExchange(&uirep_replaying, 0, 0) != 0";
        fn trade_scope_open() -> c_int = "(int)(uitrade_scope_open != 0)";
        fn trade_scope_saved() -> Opaque = "(void *)uitrade_scope_saved";
        fn mission_faction_open() -> c_int = "(int)(mpp_faction_open != 0)";
        fn mission_faction_saved() -> Opaque = "(void *)mpp_faction_saved";
        fn faction_view_open() -> c_int = "(int)(uifac_view_open != 0)";
        fn faction_view_saved() -> Opaque = "(void *)uifac_view_saved";
        fn stock_scope_slot() -> c_int = "(int)(pstk_scope_slot != 0)";
        fn cell_test_set() -> c_int = "fpres_cell_test != NULL";
        fn cell_from_test() -> Address = "(unsigned char *)fpres_cell_test()";
        fn player_faction_cell() -> Address = "(unsigned char *)uitrade_player_faction()";
        fn trade_slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn slot_player(k: c_uint) -> Address = "(unsigned char *)uirep_slot_player(k)";
        fn trade_owner(object: Opaque) -> Address = "(unsigned char *)uitrade_owner(object)";
        fn replay_component(runtime: u64) -> Address = "(unsigned char *)uirep_component(runtime)";
        fn research_view_enter(k: c_uint) = "rsch_view_enter(k)";
        fn research_view_leave(k: c_uint) = "rsch_view_leave(k)";
        fn after_connect_is_discover() -> c_int = "view_after_connect == fpres_discover";
        fn after_connect_clear() = "(void)(view_after_connect = NULL)";
        fn after_connect_set() = "(void)(view_after_connect = fpres_discover)";
        fn known_head_byte(i: c_uint) -> u8 = "fpres_known_head[i]";
        fn info_head_byte(i: c_uint) -> u8 = "fpres_info_head[i]";
        fn cast_head_byte(i: c_uint) -> u8 = "fpres_cast_head[i]";
        fn pin_count() -> c_uint = "(unsigned)FPRES_PINS";
        fn pin_rva(i: c_uint) -> u32 = "fpres_pin_table[i].rva";
        fn pin_size(i: c_uint) -> u8 = "fpres_pin_table[i].size";
        fn pin_byte(i: c_uint, j: c_uint) -> u8 = "fpres_pin_table[i].bytes[j]";
        fn ui_thread() -> u32 = "ui_thread";
        fn local_enter() -> c_int = "pres_local_enter()";
        fn local_leave(entered: c_int) = "pres_local_leave(entered)";
        fn tick() -> u64 = "stats.issued";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn accept_ui() -> c_int = "accept_ui()";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        PVIEW_PAGE = PAGE_BYTES;
        FPRES_TABLE = faction_table::global::INSTANCE.rva;
        FPRES_ANCHOR = faction_table::proposed::TREE_ANCHOR;
        FPRES_BEGIN = faction_table::proposed::TREE_LEFTMOST;
        FPRES_N_PARENT = node::proposed::PARENT;
        FPRES_N_LEFT = node::proposed::LEFT;
        FPRES_N_RIGHT = node::proposed::RIGHT;
        FPRES_N_KEY = node::proposed::KEY;
        FPRES_N_FACTION = node::proposed::FACTION;
        FPRES_F_HASH = faction::proposed::ID_HASH;
        FPRES_F_ID = faction::proposed::ID;
        FPRES_F_ID_SIZE = faction::proposed::ID_SIZE;
        FPRES_DEPTH = TREE_DEPTH;
        FPRES_KNOWN = known_set::proposed::pin::CONTAINS.rva;
        FPRES_KNOWN_SIZE = known_set::proposed::pin::CONTAINS.size;
        FPRES_KNOWN_YES = known_set::proposed::CONTAINS_YES;
        FPRES_KNOWN_STUB = KNOWN_STUB;
        FPRES_KNOWN_TRAMPOLINE = KNOWN_TRAMPOLINE;
        FPRES_INFO = info_manager::proposed::function::IS_UNLOCKED_FOR_PLAYER.rva;
        FPRES_INFO_SIZE = info_manager::proposed::function::IS_UNLOCKED_FOR_PLAYER.size;
        FPRES_INFO_STUB = INFO_STUB;
        FPRES_INFO_TRAMPOLINE = INFO_TRAMPOLINE;
        FPRES_CAST = character_library::proposed::function::FIND_DEFINITION.rva;
        FPRES_CAST_SIZE = character_library::proposed::function::FIND_DEFINITION.size;
        FPRES_CAST_STUB = CAST_STUB;
        FPRES_CAST_TRAMPOLINE = CAST_TRAMPOLINE;
        FPRES_UI_OWNER_STUB = UI_OWNER_STUB;
        FPRES_HOSTILE_STUB = HOSTILE_STUB;
        FPRES_HOSTILE_TRAMPOLINE = HOSTILE_TRAMPOLINE;
        FPRES_TARGET_STUB = TARGET_STUB;
        FPRES_TARGET_TRAMPOLINE = TARGET_TRAMPOLINE;
        FPRES_TARGET_HEAD = TARGET_HEAD;
        FPRES_SET_KNOWN_SLOT = component::slot::SET_KNOWN.0;
        FPRES_IS_CLASS_SLOT = component::slot::IS_CLASS.0;
        #[c_define] FPRES_KNOWN_SET_COMPONENT = KNOWN_SET_COMPONENT;
    }
}
