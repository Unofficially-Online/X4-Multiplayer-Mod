//! What the C unit sees of research owner while C code still reads it (tools/dev/rust_shell.py), its calls into X4
//! (PostEvent, the item question, the research add, the module's owner through its vtable), the natives the C tests
//! replace, and its C neighbours: pilot_slots' players and scopes, ui_trade's factions and scope, mission_owners'
//! and faction_present's scopes, supply_wants' ware IDs, the notices' table (c_shared.h).
use x4::c::*;
use x4::data::{component, event_source, player, production_module as module};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, image};

use super::cancel_trace;
use super::state::STATE;
use super::types::*;
use super::{
    kinds_resolve, libraries_apply, lists_read, lua_export, owner_resolve, receipt_write, research_arm,
};
use super::{sites_verify, status_write, uses_apply};

/// The players: slot k's player object (rsch_player's type).
pub type PlayerFn = extern "C" fn(c_uint) -> *mut u8;
/// A slot's faction (rsch_faction's type).
pub type FactionFn = extern "C" fn(c_uint) -> *mut void;
/// X4's own player faction outside every scope (rsch_canonical's type).
pub type CanonicalFn = extern "C" fn() -> *mut void;
/// Slot k's own scope opens; 1 opened (rsch_scope_enter's type).
pub type ScopeEnterFn = extern "C" fn(c_uint) -> c_int;
/// Slot k's own scope closes (rsch_scope_leave's type).
pub type ScopeLeaveFn = extern "C" fn(c_uint);
/// X4's PostEvent: (source, event, time, immediate) (rsch_post_fn).
pub type PostFn = extern "C" fn(*mut void, *mut void, f64, u8) -> u64;
/// X4's item question: (player, key) -> known (rsch_knows_fn).
pub type KnowsFn = extern "C" fn(*mut void, *mut void) -> u64;
/// X4's research add: (player, ware, three times) (rsch_add_fn).
pub type AddFn = extern "C" fn(*mut void, *mut void, f64, f64, f64);
/// A library type's name as X4's lookup takes it: {text, length} (rsch_name).
#[repr(C)]
pub struct LibraryName {
    /// The name's text (not NUL-ended for X4).
    pub text: *const c_char,
    /// Its length in bytes.
    pub length: u64,
}
/// X4's library type of a name: (unused, name) -> the type, 0 for none (rsch_lookup_fn).
pub type LookupFn = extern "C" fn(u64, *const LibraryName) -> u32;

/// The library type X4 gives the name 'researchables' (RSCH_KNOWN_LOOKUP), 0 when it gives none.
pub fn researchables_type() -> u32 {
    let name = LibraryName { text: c"researchables".as_ptr(), length: 13 };
    match image::address(player::proposed::rva::LIBRARY_TYPE_OF_NAME).as_c_fn::<LookupFn>() {
        Some(lookup) => lookup(name.length, &name),
        None => 0,
    }
}

/// The known read's bytes after its one call are those of rsch_known_read_tail (c_shared.h; plain guarded reads).
pub fn known_read_holds() -> bool {
    let at = player::proposed::rva::KNOWN_READ + KNOWN_READ_TAIL;
    match image::address(at).read::<[u8; KNOWN_READ_TAIL_BYTES]>() {
        Some(code) => (0..KNOWN_READ_TAIL_BYTES).all(|i| code[i] == known_tail(i as c_uint)),
        None => false,
    }
}
/// The influence's and the agents' readers take them where the exchange does (rsch_influence_read_tail and
/// rsch_agents_read_tail in c_shared.h; plain guarded reads).
pub fn diplomacy_reads_hold() -> bool {
    let influence = image::address(player::proposed::rva::INFLUENCE_READ + INFLUENCE_READ_TAIL);
    let agents = image::address(player::proposed::rva::AGENTS_READ + AGENTS_READ_TAIL);
    influence
        .read::<[u8; INFLUENCE_READ_TAIL_BYTES]>()
        .is_some_and(|code| (0..code.len()).all(|i| code[i] == influence_tail(i as c_uint)))
        && agents
            .read::<[u8; AGENTS_READ_TAIL_BYTES]>()
            .is_some_and(|code| (0..code.len()).all(|i| code[i] == agents_tail(i as c_uint)))
}
/// A module's owner through its vtable, and the owner hook X4's sites call: (module) -> owner.
type OwnerFn = extern "C" fn(*mut void) -> *mut void;

/// pilot_slots' player of slot k: player 1's, slots 2..N's, else none (rsch_player_native).
pub extern "C" fn player_native(k: c_uint) -> *mut u8 {
    if k == 1 {
        slot_one_player().as_c()
    } else if (2..=LAST_SLOT).contains(&k) {
        slot_player(k).as_c()
    } else {
        core::ptr::null_mut()
    }
}

/// ui_trade's faction of slot k (rsch_faction_native).
pub extern "C" fn faction_native(k: c_uint) -> *mut void {
    trade_slot_faction(k).as_c().cast()
}

/// X4's player faction as it stands outside the scopes that put a slot's in its place (rsch_canonical_native).
pub extern "C" fn canonical_native() -> *mut void {
    let canonical = if trade_scope_open() != 0 {
        trade_scope_saved() // a replayed call's faction scope holds a slot's now
    } else if mission_faction_open() != 0 {
        mission_faction_saved() // a mission scope too
    } else if present_open() != 0 {
        present_canonical() // and client k's presentation (faction_present)
    } else if present_sim_slot() != 0 {
        present_sim_saved() // and the update of a container of a slot's own faction
    } else if !pnat_base().is_null() {
        player_faction_now()
    } else {
        Address::NULL
    };
    canonical.as_c().cast()
}

/// pilot_slots' scope of slot k, unless a stock scope is open (rsch_scope_enter_native).
pub extern "C" fn scope_enter_native(k: c_uint) -> c_int {
    flag(stock_scope_slot() == 0 && slots_enter(k) != 0)
}

/// That scope closed, if it is slot k's (rsch_scope_leave_native).
pub extern "C" fn scope_leave_native(k: c_uint) {
    if stock_scope_slot() == k {
        slots_leave(k);
    }
}

/// Slot k's player through rsch_player (C calls it unchecked).
pub fn player(k: u32) -> Address {
    at(STATE.player.get().expect("rsch_player")(k))
}

/// Slot k's faction through rsch_faction.
pub fn faction(k: u32) -> Address {
    at(STATE.faction.get().expect("rsch_faction")(k))
}

/// X4's player faction outside the scopes, through rsch_canonical.
pub fn canonical() -> Address {
    at(STATE.canonical.get().expect("rsch_canonical")())
}

/// Slot k's own scope opens through rsch_scope_enter; true opened.
pub fn scope_enter(k: u32) -> bool {
    is(STATE.scope_enter.get().expect("rsch_scope_enter")(k))
}

/// Slot k's own scope closes through rsch_scope_leave.
pub fn scope_leave(k: u32) {
    STATE.scope_leave.get().expect("rsch_scope_leave")(k);
}

/// g_PlayerFaction as it stands (`*uitrade_player_faction()`).
pub fn player_faction() -> Address {
    player_faction_now()
}

/// The module's owner: its vtable's owner slot (708), called as C does (plain loads, no check).
pub fn module_owner(module_at: Address) -> Address {
    let vtable = Address::new(module_at.load_plain::<usize>());
    let entry = vtable.offset(component::slot::OWNER.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<OwnerFn>().expect("owner entry");
    at(call(module_at.as_c().cast()))
}

/// One call of a PostEvent (X4's or a test's).
pub fn post_call(post: PostFn, source: Address, event: Address, time: f64, immediate: u8) -> u64 {
    post(source.as_c().cast(), event.as_c().cast(), time, immediate)
}

/// One call of an item question (X4's or a test's).
pub fn knows_call(knows: KnowsFn, player_at: Address, key: Address) -> u64 {
    knows(player_at.as_c().cast(), key.as_c().cast())
}

/// One call of a research add (X4's or a test's).
pub fn add_call(add: AddFn, player_at: Address, ware: Address, times: [f64; 3]) {
    add(player_at.as_c().cast(), ware.as_c().cast(), times[0], times[1], times[2]);
}

/// X4's PostEvent (RSCH_POST).
fn x4_post() -> PostFn {
    image::address(event_source::function::POST_EVENT.rva).as_c_fn::<PostFn>().expect("PostEvent")
}

/// Inspect the event while the pending owner is still available to the probe.
fn post_hook(source: Address, event: Address, time: f64, immediate: u8) -> u64 {
    if cancel_trace::cancelled(event) {
        cancel_trace::note();
    }
    uses_apply::use_post(x4_post(), source, event, time, immediate)
}

/// X4's item question (RSCH_KNOWS).
fn x4_knows() -> KnowsFn {
    image::address(player::proposed::function::KNOWS_ITEM.rva).as_c_fn::<KnowsFn>().expect("knows item")
}

/// X4's research add (RSCH_ADD).
fn x4_add() -> AddFn {
    image::address(player::proposed::function::ADD_RESEARCH.rva).as_c_fn::<AddFn>().expect("add research")
}

/// A ware's ID (sw_ware_id_cap into C's `char id[48]`): the bytes and the length before the NUL.
pub fn ware_id(ware: Opaque) -> ([u8; WARE_ID_BYTES], usize) {
    let mut id = [0 as c_char; WARE_ID_BYTES];
    ware_id_cap(ware, id.as_mut_ptr(), WARE_ID_BYTES);
    let bytes = id.map(|c| c as u8);
    (bytes, bytes.iter().position(|&c| c == 0).unwrap_or(WARE_ID_BYTES))
}

/// The last credited ware's ID into rsch_last_ware (sw_ware_id_cap writes it in place, as C).
pub fn write_last_ware(ware: Address) {
    STATE
        .last_ware
        .with_mut(|text| ware_id_cap(Opaque::of_value(ware.value()), text.as_mut_ptr(), text.len()));
}

/// C's hash_ok(X4P(rva), size, sha) on a pinned function or region.
pub fn pin_holds(pin: &Function) -> bool {
    x4::mem::hash_ok_at(image::p(pin.rva), pin.size, pin.sha())
}

/// C's X4REL(end, rel): the 9.00 RVA a rel32 at `end` reaches.
pub fn rel_target(end: u32, rel: i32) -> u32 {
    image::rva900_of(image::address(end).offset(rel as isize as usize)) as u32
}

/// A page found for our stubs stays well inside a rel32 of the regions (C's `d` window).
pub fn page_in_reach(page: CodePage<PAGE_BYTES>) -> bool {
    let region = image::p(module::proposed::pin::STEP_OWNER_QUESTIONS.rva) as isize as i64;
    let d = (page.as_c() as isize as i64).wrapping_sub(region);
    d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
}

/// The owner hook the first stub reaches.
pub fn owner_code() -> Code {
    Code::of::<OwnerFn>(c_functions::rsch_owner_hook)
}

/// The post hook the second stub reaches.
pub fn post_code() -> Code {
    Code::of::<PostFn>(c_functions::rsch_post_hook)
}

/// The item question's hook the third stub reaches.
pub fn knows_code() -> Code {
    Code::of::<KnowsFn>(c_functions::rsch_knows_hook)
}

/// The add hook the fourth stub reaches.
pub fn add_code() -> Code {
    Code::of::<AddFn>(c_functions::rsch_add_hook)
}

/// An address C hands over, as ours.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// rsch_read's shape over a list reader: the count and hash written back, `names` a buffer of `capacity` (or none).
fn read_out(
    read: fn(u32, &mut u32, &mut u64, &mut [u8]) -> bool,
    k: c_uint,
    count: *mut c_uint,
    hash: *mut u64,
    names: *mut c_char,
    capacity: usize,
) -> c_int {
    let (count, hash) = (Word::from_c(count).expect("count"), Word::from_c(hash).expect("hash"));
    let (mut n, mut h) = (0, 0);
    let ok = read(k, &mut n, &mut h, slice_mut(names.cast::<u8>(), capacity));
    count.set(n);
    hash.set(h);
    flag(ok)
}

x4::c_api! {
    module "players/factions/research_owner" prefix x4rsch;
    state {
        rsch_armed: c_int = STATE.armed;
        rsch_asked: Volatile<i64> = STATE.asked;
        rsch_cancel_recs: [CancelRecord; 4] = STATE.cancel_recs;
        rsch_cancels: Volatile<i64> = STATE.cancels;
        rsch_canonical: Option<extern "C" fn() -> *mut void> = STATE.canonical;
        rsch_credited: Volatile<i64> = STATE.credited;
        rsch_exchanges: Volatile<i64> = STATE.exchanges;
        rsch_faction: Option<extern "C" fn(c_uint) -> *mut void> = STATE.faction;
        rsch_finishes: Volatile<i64> = STATE.finishes;
        rsch_kind: [u8; 9] = STATE.kind;
        rsch_last_slot: c_uint = STATE.last_slot;
        rsch_last_ware: [c_char; 48] = STATE.last_ware;
        rsch_lost: Volatile<i64> = STATE.lost;
        rsch_nested: Volatile<i64> = STATE.nested;
        rsch_notices_ok: c_int = STATE.notices_ok;
        rsch_known: c_int = STATE.known;
        rsch_known_why: CText = STATE.known_why;
        rsch_diplomacy: c_int = STATE.diplomacy;
        rsch_diplomacy_why: CText = STATE.diplomacy_why;
        rsch_offthread: Volatile<i64> = STATE.offthread;
        rsch_open: c_uint = STATE.open;
        rsch_pending: c_uint = STATE.pending;
        rsch_player: Option<extern "C" fn(c_uint) -> *mut u8> = STATE.player;
        rsch_private: Volatile<i64> = STATE.private;
        rsch_scope_enter: Option<extern "C" fn(c_uint) -> c_int> = STATE.scope_enter;
        rsch_scope_leave: Option<extern "C" fn(c_uint)> = STATE.scope_leave;
        rsch_told: Volatile<i64> = STATE.told;
        rsch_unscoped: Volatile<i64> = STATE.unscoped;
        rsch_why: CText = STATE.why;
    }
    functions {
        #[hook] fn rsch_owner_hook(module_at: *mut void) -> *mut void =
            owner_resolve::owner_hook(at(module_at)).as_c().cast();
        fn rsch_event_cancelled(event: *const void) -> c_int =
            flag(cancel_trace::cancelled(Address::new(event as usize)));
        fn rsch_cancel_note() = cancel_trace::note();
        #[hook] fn rsch_post_hook(source: *mut void, event: *mut void, time: f64, immediate: u8) -> u64 =
            post_hook(at(source), at(event), time, immediate);
        #[hook] fn rsch_knows_hook(player_at: *mut void, key: *mut void) -> u64 =
            uses_apply::use_knows(x4_knows(), at(player_at), at(key));
        #[hook] fn rsch_add_hook(player_at: *mut void, ware: *mut void, a: f64, b: f64, c: f64) =
            uses_apply::finish_add(x4_add(), at(player_at), at(ware), [a, b, c]);
        fn rsch_arm() -> c_int = flag(research_arm::arm());
        fn rsch_known_arm() -> c_int = flag(research_arm::known_arm());
        fn rsch_diplomacy_arm() -> c_int = flag(research_arm::diplomacy_arm());
        fn rsch_restore() = research_arm::restore();
        fn rsch_status(out: *mut c_char, capacity: usize) -> usize = row(out, capacity, status_write::status) as usize;
        fn rsch_receipt(out: *mut c_char, capacity: usize) -> usize =
            receipt_write::receipt(slice_mut(out.cast::<u8>(), capacity));
        fn rsch_read(k: c_uint, count: *mut c_uint, hash: *mut u64, names: *mut c_char, capacity: usize) -> c_int =
            read_out(lists_read::read, k, count, hash, names, capacity);
        fn rsch_read_blueprints(k: c_uint, count: *mut c_uint, hash: *mut u64, names: *mut c_char,
            capacity: usize) -> c_int = read_out(lists_read::read_blueprints, k, count, hash, names, capacity);
        fn rsch_slot_enter(k: c_uint) = libraries_apply::slot_enter(k);
        fn rsch_slot_leave(k: c_uint) = libraries_apply::slot_leave(k);
        fn rsch_view_enter(k: c_uint) = libraries_apply::view_enter(k);
        fn rsch_view_leave(k: c_uint) = libraries_apply::view_leave(k);
        fn rsch_event_private(k: c_uint, event_type: c_uint) -> c_int =
            flag(kinds_resolve::event_private(k, event_type));
        fn rsch_finish_owner(owner: *mut void, now: *mut void) -> *mut void =
            owner_resolve::finish_owner(at(owner), at(now)).as_c().cast();
        fn rsch_use_post(post: Option<extern "C" fn(*mut void, *mut void, f64, u8) -> u64>, source: *mut void,
            event: *mut void, time: f64, immediate: u8) -> u64 =
            uses_apply::use_post(post.expect("post"), at(source), at(event), time, immediate);
        fn rsch_use_knows(knows: Option<extern "C" fn(*mut void, *mut void) -> u64>, player_at: *mut void,
            key: *mut void) -> u64 = uses_apply::use_knows(knows.expect("knows"), at(player_at), at(key));
        fn rsch_finish_add(add: Option<extern "C" fn(*mut void, *mut void, f64, f64, f64)>, player_at: *mut void,
            ware: *mut void, a: f64, b: f64, c: f64) =
            uses_apply::finish_add(add.expect("add"), at(player_at), at(ware), [a, b, c]);
        fn rsch_notices_check(image_at: *const u8) -> c_int = flag(sites_verify::notices_check(at(image_at)));
    }
    lua {
        lua_research_list = lua_export::research_list;
        lua_research_per_faction = lua_export::research_per_faction;
        lua_research_known = lua_export::research_known;
        lua_research_diplomacy = lua_export::research_diplomacy;
        lua_research_receipt = lua_export::research_receipt;
        lua_research_status = lua_export::research_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn slot_one_player() -> Address = "pslot_p1";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn trade_slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn trade_scope_open() -> c_int = "(int)(uitrade_scope_open != 0)";
        fn trade_scope_saved() -> Address = "(unsigned char *)uitrade_scope_saved";
        fn mission_faction_open() -> c_int = "(int)(mpp_faction_open != 0)";
        fn mission_faction_saved() -> Address = "(unsigned char *)mpp_faction_saved";
        fn present_open() -> c_int = "(int)(fpres_open != 0)";
        fn present_canonical() -> Address = "(unsigned char *)fpres_canonical";
        fn present_sim_slot() -> c_uint = "fpres_sim_slot";
        fn present_sim_saved() -> Address = "(unsigned char *)fpres_sim_saved";
        fn player_faction_now() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn stock_scope_slot() -> c_uint = "pstk_scope_slot";
        fn slots_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slots_leave(k: c_uint) = "(void)pslot_leave(k)";
        fn ware_id_cap(ware: Opaque, out: *mut c_char, room: usize) = "sw_ware_id_cap(ware, out, room)";
        fn notice_getter(i: c_uint) -> u32 = "rsch_notices[i].getter";
        fn notice_type(i: c_uint) -> u32 = "rsch_notices[i].type";
        fn known_tail(i: c_uint) -> u8 = "rsch_known_read_tail[i]";
        fn influence_tail(i: c_uint) -> u8 = "rsch_influence_read_tail[i]";
        fn agents_tail(i: c_uint) -> u8 = "rsch_agents_read_tail[i]";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        RSCH_LIBRARY = player::BLUEPRINTS;
        RSCH_LIBRARY_SIZE = player::proposed::LIBRARY_SIZE;
        RSCH_BLUEPRINTS = player::BLUEPRINTS;
        RSCH_BLUEPRINT_ENTRY = player::proposed::BLUEPRINT_ENTRY_SIZE;
        RSCH_LIST = player::RESEARCH;
        RSCH_ENTRY = player::proposed::RESEARCH_ENTRY_SIZE;
        RSCH_ENTRIES_MAX = ENTRIES_MAX;
        RSCH_REGION = module::proposed::pin::STEP_OWNER_QUESTIONS.rva;
        RSCH_REGION_SIZE = module::proposed::pin::STEP_OWNER_QUESTIONS.size;
        RSCH_CANCEL_REGION = module::proposed::pin::CANCEL_OWNER_QUESTION.rva;
        RSCH_CANCEL_REGION_SIZE = module::proposed::pin::CANCEL_OWNER_QUESTION.size;
        RSCH_ADD = player::proposed::function::ADD_RESEARCH.rva;
        RSCH_ADD_SIZE = player::proposed::function::ADD_RESEARCH.size;
        RSCH_HAS = player::proposed::pin::HAS_RESEARCHED.rva;
        RSCH_HAS_SIZE = player::proposed::pin::HAS_RESEARCHED.size;
        RSCH_FIND_BLUEPRINT = player::proposed::function::FIND_BLUEPRINT.rva;
        RSCH_FIND_BLUEPRINT_SIZE = player::proposed::function::FIND_BLUEPRINT.size;
        RSCH_KNOWS = player::proposed::function::KNOWS_ITEM.rva;
        RSCH_KNOWS_SIZE = player::proposed::function::KNOWS_ITEM.size;
        RSCH_POST = event_source::function::POST_EVENT.rva;
        RSCH_POST_SIZE = event_source::function::POST_EVENT.size;
        RSCH_OWNER_VSLOT = component::slot::OWNER.0;
        RSCH_KNOWN_READ = player::proposed::rva::KNOWN_READ;
        RSCH_KNOWN_READ_TAIL = KNOWN_READ_TAIL;
        RSCH_KNOWN_READ_TAIL_SIZE = KNOWN_READ_TAIL_BYTES;
        RSCH_KNOWN_LOOKUP = player::proposed::rva::LIBRARY_TYPE_OF_NAME;
        RSCH_KNOWN_TYPE = KNOWN_TYPE;
        RSCH_KNOWN_FIRST = player::proposed::KNOWN_FIRST;
        RSCH_KNOWN_VECTOR = KNOWN_LIST_BYTES;
        RSCH_KNOWN_AT = KNOWN_AT;
        RSCH_INFLUENCE_AT = INFLUENCE_AT;
        RSCH_INFLUENCE_SIZE = INFLUENCE_BYTES;
        RSCH_AGENTS_AT = AGENTS_AT;
        RSCH_AGENTS_SIZE = AGENTS_BYTES;
        RSCH_INFLUENCE_READ = player::proposed::rva::INFLUENCE_READ;
        RSCH_INFLUENCE_READ_TAIL = INFLUENCE_READ_TAIL;
        RSCH_INFLUENCE_READ_TAIL_SIZE = INFLUENCE_READ_TAIL_BYTES;
        RSCH_AGENTS_READ = player::proposed::rva::AGENTS_READ;
        RSCH_AGENTS_READ_TAIL = AGENTS_READ_TAIL;
        RSCH_AGENTS_READ_TAIL_SIZE = AGENTS_READ_TAIL_BYTES;
        RSCH_STUB = STUB_BYTES;
        RSCH_SITES = SITE_COUNT;
        RSCH_NOTICES = NOTICE_COUNT;
        RSCH_CANCEL_GETTER = CANCEL_GETTER;
        RSCH_CANCEL_KEEP = CANCEL_KEEP;
        RSCH_CANCEL_FRAMES = CANCEL_FRAMES;
        RSCH_IMAGE_LIMIT = IMAGE_LIMIT;
        RSCH_UNKNOWN = KIND_UNKNOWN;
        RSCH_OWN = KIND_OWN;
        RSCH_SHARED = KIND_SHARED;
        RSCH_USE_POST = USE_POST;
        RSCH_USE_KNOWS = USE_KNOWS;
        RSCH_USE_ADD = USE_ADD;
        RSCH_USES = USES;
    }
    layouts {
        type rsch_cancel_rec = CancelRecord {
            tick: tick, scope: scope, open: open, pending: pending, thread: thread, frames: frames
        };
    }
}
