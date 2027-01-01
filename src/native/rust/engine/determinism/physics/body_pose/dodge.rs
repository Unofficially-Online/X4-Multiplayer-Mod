//! Keeps dead neighbours out of a ship's list on every PC (X4MP_DODGE_DEAD, on unless `0`), and counts how often X4
//! leaves a neighbour out of the list or takes a dead one because of this PC's drawing copy. X4 copies a
//! radar unit's contacts with 0x10ac970 (the ship's dodge list, and the found event) and 0x10acb00 (the second
//! list) and drops each contact whose published view word lacks 'connected'. That word follows the live byte only
//! when this PC publishes the object, so two PCs can drop unlike neighbours. X4's own copy runs first;
//! then this compares what it took with the live byte.
//! The other way round it is a fault that games show: a thing already out of the world still has 'connected' in the
//! drawing copy, and X4 takes it while anything on this PC (picture, HUD, sound) keeps it from being freed. Then a
//! ship gives way to a dead neighbour on one PC alone (0295z-2-01, 27 Dec: six pairs in three of five worlds). In
//! 'sim' with native_gate_body_pose_refs both of X4's tests ask the live byte as well (`dead_set`): a neighbour
//! is taken when X4's word AND the live byte say so. It only takes out, it never adds: what X4 has not published
//! yet has no published parent either, and the next test asks for that. With X4MP_DODGE_DEAD=0 X4's tests stay and
//! the counts go on.
//! The copies run under X4's locks on any thread, so a hook keeps runtime IDs only (a queue without a lock); the
//! gate's tick, on the frame thread, makes rows of them. When the code is not the one studied, nothing is
//! installed and the row says dodge=0 with the reason: such a game proves nothing.
use core::ffi::CStr;

use x4::data::{active_gravidar_unit, component};
use x4::patch::{CodePage, CodeWriter};
use x4::{Address, AtomicI64, AtomicU64, CText, Cell, Flag, Ordering, Row, gate, registry};

use super::c_api;
use super::calls_resolve::{active_disagrees, view_bank};
use super::rows_write::row_put;
use super::sites_arm::SiteState;
use super::types::{PAGE_BYTES, REACH_MARGIN, SITES, STUB_STRIDE, row_kind};
use super::{dodge_drawn, dodge_hold};
use crate::perf::sector_owner::gives_order;
use crate::perf::switches;

/// The switch of our tests: `0` leaves X4's, anything else and unset is ours. One value on all PCs (hostswitches.py).
const SWITCH: &CStr = c"X4MP_DODGE_DEAD";

/// X4's calls of its two contact copies.
pub const CALLS: usize = 3;
/// X4's copy of a unit's second list of contacts.
const COPY_SECOND: u32 = 0x010a_cb00;
/// The test of the published view word in the first copy, the whole instruction.
const FIRST_TEST: u32 = 0x010a_ca66;
/// The same test in the second copy.
const SECOND_TEST: u32 = 0x010a_cc18;
/// Both, one a copy.
pub const TESTS: [u32; 2] = [FIRST_TEST, SECOND_TEST];
/// `test dword [rcx+rax+0x11c], 0x10000` and the `je` behind it: no address in them, alike at both places.
pub const VIEW_TEST: [u8; 13] = [0xf7, 0x84, 0x01, 0x1c, 0x01, 0, 0, 0, 0, 0x01, 0, 0x74, NOT_TAKEN];
/// How far that `je` leaps: to where X4 lets the thing go again.
pub const NOT_TAKEN: u8 = 0x34;
/// Bytes of the jump we put over a test's beginning; inside one aligned 16-byte block at both places.
pub const JUMP: usize = 5;
/// Our test: X4's own, `je` to the end, `cmp byte [rax+0xd1], 0` (the live byte), `je` to the end; the jump back
/// behind X4's `je` and, at the end, the jump to its target follow (`dead_code`).
pub const DEAD_TEST: [u8; 22] =
    [0xf7, 0x84, 0x01, 0x1c, 0x01, 0, 0, 0, 0, 0x01, 0, 0x74, 0x17, 0x80, 0xb8, 0xd1, 0, 0, 0, 0, 0x74, 0x0e];
/// Bytes of `jmp [rip+0]` and its target.
pub const FAR_JUMP: u32 = 14;
/// Where our tests begin on the page, behind the hooks' stubs, and from one to the next.
const DEAD_AT: u32 = 0x40;
/// Bytes from our first test to the second.
const DEAD_STRIDE: u32 = 0x40;
/// The opcode of `call rel32`.
const CALL_OPCODE: u8 = 0xe8;
/// Bytes of the stubs together.
const STUBS: u32 = STUB_STRIDE * CALLS as u32;
/// The runtime ID of a unit's ship in the unit (its constructor `0x10ac0c0` stores it).
const UNIT_SHIP: usize = 8;
/// X4's reference state of an object that lives.
const LIVES: u32 = 2;
/// Bytes of a runtime ID, and of a pointer in X4's list.
const WORD: usize = size_of::<u64>();
/// Contacts of one unit beyond this are not walked (a damaged vector).
const MOST: usize = 1 << 16;
/// Room of the queue between the hooks and the gate's tick.
const QUEUE: usize = 256;
/// Rows a step at most.
const ROWS_A_STEP: u64 = 16;
/// Rows a session at most; the numbers go on.
const ROWS_IN_ALL: i64 = 16_384;

/// One of X4's calls: where it stands, the copy it calls, its name in rows.
struct CopyCall {
    /// The call instruction.
    rva: u32,
    /// The copy.
    copy: u32,
    /// The name.
    name: &'static str,
}

/// The dodge list's refresh, then the radar's publish: the contacts found, and the second list.
const COPY_CALLS: [CopyCall; CALLS] = [
    CopyCall {
        rva: 0x00ea_f8c7,
        copy: active_gravidar_unit::proposed::function::COPY_CONTACTS.rva,
        name: "dodge_refresh",
    },
    CopyCall {
        rva: 0x010b_15a9,
        copy: active_gravidar_unit::proposed::function::COPY_CONTACTS.rva,
        name: "dodge_found",
    },
    CopyCall { rva: 0x010b_165a, copy: COPY_SECOND, name: "dodge_second" },
];

/// What one call counts (any thread).
struct Tally {
    /// Lists copied.
    lists: AtomicI64,
    /// Contacts in them.
    contacts: AtomicI64,
    /// Contacts that no longer live: X4 leaves them out on every PC alike.
    gone: AtomicI64,
    /// Contacts left out although the simulation has them connected: the fault.
    left_out: AtomicI64,
    /// Contacts taken although the simulation has them no longer connected: the fault the other way round.
    kept: AtomicI64,
    /// Contacts X4's word alone would have taken and our test took out: dead, and still held by this PC.
    taken_out: AtomicI64,
    /// Contacts dead and still held by this PC that X4's word left out by itself. Which of `gone`, `taken_out` and
    /// this a dead neighbour counts to is each PC's own, their sum is not.
    apart: AtomicI64,
    /// A sum over every (ship, neighbour) taken: equal on two PCs whose lists were equal.
    sum: AtomicU64,
    /// A sum over every list in its order: unlike with equal sums, the same neighbours stood in another order.
    order: AtomicU64,
}

/// A neighbour left out or kept, as the hook leaves it for the gate's tick.
struct Note {
    /// The note's number + 1 once it is whole.
    ready: AtomicU64,
    /// The step.
    tick: Cell<u64>,
    /// The ship's runtime ID.
    ship: Cell<u64>,
    /// The neighbour's runtime ID.
    neighbour: Cell<u64>,
    /// The call (index into COPY_CALLS).
    call: Cell<u32>,
    /// The row's kind.
    kind: Cell<u32>,
}

/// What this keeps.
struct State {
    /// The calls are ours.
    installed: Flag,
    /// Why they are not.
    off: Cell<CText>,
    /// Both tests are ours (`dead_set`); the original-byte view covers them from then on.
    dead: Flag,
    /// The stubs' page, never freed.
    page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// The numbers, by call.
    tallies: [Tally; CALLS],
    /// Notes made since the start.
    noted: AtomicU64,
    /// Notes the tick has taken (frame thread; the hooks read it).
    taken: AtomicU64,
    /// Notes without room.
    lost: AtomicI64,
    /// Rows written (frame thread).
    rows: AtomicI64,
    /// The queue.
    queue: [Note; QUEUE],
}

/// The one counter.
static STATE: State = State {
    installed: Flag::new(false),
    off: Cell::new(CText::of(c"not_armed")),
    dead: Flag::new(false),
    page: Cell::new(None),
    tallies: [const {
        Tally {
            lists: AtomicI64::new(0),
            contacts: AtomicI64::new(0),
            gone: AtomicI64::new(0),
            left_out: AtomicI64::new(0),
            kept: AtomicI64::new(0),
            taken_out: AtomicI64::new(0),
            apart: AtomicI64::new(0),
            sum: AtomicU64::new(0),
            order: AtomicU64::new(0),
        }
    }; CALLS],
    noted: AtomicU64::new(0),
    taken: AtomicU64::new(0),
    lost: AtomicI64::new(0),
    rows: AtomicI64::new(0),
    queue: [const {
        Note {
            ready: AtomicU64::new(0),
            tick: Cell::new(0),
            ship: Cell::new(0),
            neighbour: Cell::new(0),
            call: Cell::new(0),
            kind: Cell::new(0),
        }
    }; QUEUE],
};

/// A contact X4 did not take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Missing {
    /// It lives no longer.
    Gone,
    /// It lives, and is not connected: X4 is right on every PC.
    Apart,
    /// It lives, is not connected, and this PC's drawing copy still says it is: our test took it out.
    TakenOut,
    /// It lives and is connected: only this PC's drawing copy says otherwise.
    LeftOut,
}

/// The numbers of one list.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Counted {
    /// Contacts in the unit's list.
    contacts: i64,
    /// Those that no longer live.
    gone: i64,
    /// Those left out by the drawing copy alone.
    left_out: i64,
    /// Those kept though they left.
    kept: i64,
    /// Those our test took out.
    taken_out: i64,
    /// Those not connected that X4 left out by itself.
    apart: i64,
    /// The sum over the pairs taken.
    sum: u64,
    /// One word for the things taken in their order (0: none).
    order: u64,
}

/// One word for a ship and a neighbour it has.
fn pair_word(ship: u64, neighbour: u64) -> u64 {
    let mut z = ship.rotate_left(32) ^ neighbour.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Walk `contacts` beside what X4 took of them: `taken(k)` is its k-th thing (runtime ID, connected in the
/// simulation), `missing(id)` judges one it did not take, `note` hears of each fault.
fn walk(
    ship: u64,
    contacts: impl Iterator<Item = u64>,
    mut taken: impl FnMut(usize) -> Option<(u64, bool)>,
    mut missing: impl FnMut(u64) -> Missing,
    mut note: impl FnMut(u64, u32),
) -> Counted {
    let mut counted = Counted::default();
    let mut next = 0;
    let mut head = taken(next);
    for id in contacts {
        counted.contacts += 1;
        match head {
            Some((took, connected)) if took == id && id != 0 => {
                counted.sum = counted.sum.wrapping_add(pair_word(ship, id));
                counted.order = pair_word(counted.order ^ ship, id);
                if !connected {
                    counted.kept += 1;
                    note(id, row_kind::KEPT);
                }
                next += 1;
                head = taken(next);
            }
            _ => match missing(id) {
                Missing::Gone => counted.gone += 1,
                Missing::Apart => counted.apart += 1,
                Missing::TakenOut => counted.taken_out += 1,
                Missing::LeftOut => {
                    counted.left_out += 1;
                    note(id, row_kind::LEFT_OUT);
                }
            },
        }
    }
    counted
}

/// The begin of a vector at `at` and how many words it holds; None when it cannot be read or is no vector.
fn vector(at: Address) -> Option<(Address, usize)> {
    let [begin, end] = at.read::<[usize; 2]>()?;
    let bytes = end.checked_sub(begin)?;
    (bytes % WORD == 0 && bytes / WORD <= MOST).then_some((Address::new(begin), bytes / WORD))
}

/// Where the contacts of `unit` lie that call `i` copies.
fn contacts_of(i: usize, unit: Address) -> Option<(Address, usize)> {
    if COPY_CALLS[i].copy != COPY_SECOND {
        return vector(unit.offset(active_gravidar_unit::CONTACTS));
    }
    let second = unit.offset(active_gravidar_unit::SECOND_CONTACTS).read::<Address>()?;
    let added = unit.offset(active_gravidar_unit::ADDED_SECONDARY_CONTACTS).read::<Address>()?;
    if second.is_null() || added.is_null() { None } else { vector(second) }
}

/// The simulation has `object` connected (the live byte).
fn connected(object: Address) -> Option<bool> {
    object.offset(component::IN_UNIVERSE.offset).read::<u8>().map(|byte| byte != 0)
}

/// Why X4 did not take the contact `id`.
fn missing_why(id: u64) -> Missing {
    let Some(object) = (id != 0).then(|| registry::find(id)).flatten().map(Address::of) else {
        return Missing::Gone;
    };
    if object.offset(component::REFERENCE_STATE).read::<u32>() != Some(LIVES) {
        return Missing::Gone;
    }
    match connected(object) {
        Some(true) => Missing::LeftOut,
        Some(false) if active_disagrees(object, x4::tls::x4_block()) => Missing::TakenOut,
        Some(false) => Missing::Apart,
        None => Missing::Gone,
    }
}

/// Leave a fault for the gate's tick (any thread).
fn note(call: u32, ship: u64, neighbour: u64, kind: u32) {
    let number = STATE.noted.fetch_add(1, Ordering::SeqCst);
    // A number without room is stepped over by the tick (`drain`), which finds it unready.
    if number.wrapping_sub(STATE.taken.load(Ordering::SeqCst)) >= QUEUE as u64 {
        STATE.lost.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let slot = &STATE.queue[(number % QUEUE as u64) as usize];
    slot.tick.set(gate::tick());
    slot.ship.set(ship);
    slot.neighbour.set(neighbour);
    slot.call.set(call);
    slot.kind.set(kind);
    slot.ready.store(number + 1, Ordering::SeqCst);
}

/// X4's call `i` of its copy: the copy itself, then the count.
pub fn copied(i: usize, unit: Address, list: Address) {
    let before = vector(list).map(|(_, count)| count);
    c_api::copy_call(COPY_CALLS[i].copy, unit, list);
    if !STATE.installed.is_set()
        || !gate::active()
        || gate::boot_phase() != super::calls_resolve::BOOT_RUNNING
    {
        return;
    }
    let (Some(before), Some((begin, after)), Some((ids, count))) =
        (before, vector(list), contacts_of(i, unit))
    else {
        return;
    };
    let ship = unit.offset(UNIT_SHIP).read::<u64>().unwrap_or(0);
    let counted = walk(
        ship,
        (0..count).map(|k| ids.offset(k * WORD).read::<u64>().unwrap_or(0)),
        |k| {
            let object = (before + k < after)
                .then(|| begin.offset((before + k) * WORD).read::<Address>())
                .flatten()
                .filter(|object| !object.is_null())?;
            Some((object.offset(component::RUNTIME_ID.offset).read::<u64>()?, connected(object)?))
        },
        missing_why,
        |neighbour, kind| note(i as u32, ship, neighbour, kind),
    );
    dodge_hold::hold(begin.offset(before * WORD), after.saturating_sub(before));
    // Only the refresh asks for the cluster behind its copy.
    if i == 0
        && let Some(bank) = view_bank(x4::tls::x4_block())
    {
        if let Some(own) = registry::find(ship) {
            dodge_drawn::look(Address::of(own), bank, pair_word(ship, ship));
        }
        for object in (before..after).filter_map(|k| begin.offset(k * WORD).read::<Address>()) {
            if !object.is_null() {
                let id = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
                dodge_drawn::look(object, bank, pair_word(ship, id));
            }
        }
    }
    // The steering adds up what it gives way to in the order of this list: the same on every PC.
    if i == 0 {
        gives_order::put(ship, begin.offset(before * WORD), after.saturating_sub(before));
    }
    let tally = &STATE.tallies[i];
    tally.lists.fetch_add(1, Ordering::Relaxed);
    tally.contacts.fetch_add(counted.contacts, Ordering::Relaxed);
    tally.gone.fetch_add(counted.gone, Ordering::Relaxed);
    tally.left_out.fetch_add(counted.left_out, Ordering::Relaxed);
    tally.kept.fetch_add(counted.kept, Ordering::Relaxed);
    tally.taken_out.fetch_add(counted.taken_out, Ordering::Relaxed);
    tally.apart.fetch_add(counted.apart, Ordering::Relaxed);
    tally.sum.fetch_add(counted.sum, Ordering::Relaxed);
    tally.order.fetch_add(counted.order, Ordering::Relaxed);
}

/// The gate's tick (frame thread, no frame running): the notes become rows.
pub fn drain() {
    let noted = STATE.noted.load(Ordering::SeqCst);
    let mut at = STATE.taken.load(Ordering::SeqCst);
    let mut written = 0;
    while at < noted {
        let slot = &STATE.queue[(at % QUEUE as u64) as usize];
        if slot.ready.load(Ordering::SeqCst) == at + 1
            && written < ROWS_A_STEP
            && STATE.rows.load(Ordering::SeqCst) < ROWS_IN_ALL
        {
            let object = |id: u64| registry::find(id).map_or(Address::NULL, Address::of);
            row_put(
                slot.tick.get(),
                SITES as u32 + slot.call.get(),
                slot.kind.get(),
                object(slot.ship.get()),
                object(slot.neighbour.get()),
            );
            STATE.rows.fetch_add(1, Ordering::SeqCst);
            written += 1;
        }
        at += 1;
    }
    STATE.taken.store(noted, Ordering::SeqCst);
}

/// The name of row site `site` (SITES + the call), None for the pose's own sites.
pub fn row_site(site: usize) -> Option<&'static str> {
    site.checked_sub(SITES).and_then(|i| COPY_CALLS.get(i)).map(|call| call.name)
}

/// The address of call `i`'s instruction.
fn call_at(i: usize) -> Address {
    x4::image::address(COPY_CALLS[i].rva)
}

/// Call `i`'s displacement to `target`.
fn rel_to(i: usize, target: Address) -> i32 {
    x4::patch::rel32(call_at(i), target) as i32
}

/// X4's displacement of call `i`.
fn rel_x4(i: usize) -> i32 {
    rel_to(i, x4::image::address(COPY_CALLS[i].copy))
}

/// Stub `i` on the page.
fn stub_at(page: CodePage<PAGE_BYTES>, i: usize) -> Address {
    page.address_at(STUB_STRIDE * i as u32).expect("stub inside the page")
}

/// Call `i` is a call with this displacement now (read raw, as X4 runs it).
fn call_is(i: usize, rel: i32) -> bool {
    let now = call_at(i).load_plain::<[u8; 5]>();
    now[0] == CALL_OPCODE && now[1..] == rel.to_le_bytes()
}

/// Call `i` from one displacement to another, one compare-and-swap.
fn call_swap(i: usize, from: i32, to: i32) -> bool {
    c_api::view_cas_bytes(COPY_CALLS[i].rva + 1, &from.to_le_bytes(), &to.to_le_bytes())
}

/// The stubs' code: a jump to each hook.
fn stubs_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    code.fill_int3(0, STUBS) && (0..CALLS).all(|i| code.jump(STUB_STRIDE * i as u32, c_api::copy_hook(i)))
}

/// The address of test `i`.
fn test_at(i: usize) -> Address {
    x4::image::address(TESTS[i])
}

/// Our test `i` on the page.
fn dead_at(page: CodePage<PAGE_BYTES>, i: usize) -> Address {
    page.address_at(DEAD_AT + DEAD_STRIDE * i as u32).expect("test inside the page")
}

/// The jump over test `i`'s beginning to ours.
fn dead_jump(page: CodePage<PAGE_BYTES>, i: usize) -> [u8; JUMP] {
    x4::patch::jump_bytes(x4::patch::rel32(test_at(i), dead_at(page, i)))
}

/// X4's tests now, read raw as X4 runs them: both X4's, both ours, or anything else.
pub fn dead_state() -> SiteState {
    let state = |i: usize| {
        let now = test_at(i).load_plain::<[u8; VIEW_TEST.len()]>();
        if now[JUMP..] != VIEW_TEST[JUMP..] {
            SiteState::Foreign
        } else if now[..JUMP] == VIEW_TEST[..JUMP] {
            SiteState::Original
        } else if STATE.page.get().is_some_and(|page| now[..JUMP] == dead_jump(page, i)) {
            SiteState::Ours
        } else {
            SiteState::Foreign
        }
    };
    let first = state(0);
    if state(1) == first { first } else { SiteState::Foreign }
}

/// Our test for one of X4's: `taken` is where X4 takes the thing, `not_taken` where it lets it go.
fn dead_code<const SIZE: usize>(
    code: &mut CodeWriter<SIZE>,
    at: u32,
    taken: Address,
    not_taken: Address,
) -> bool {
    let end = at + DEAD_TEST.len() as u32;
    code.copy(at, &DEAD_TEST) && code.jump_back(end, taken) && code.jump_back(end + FAR_JUMP, not_taken)
}

/// The session wants our tests.
fn dead_wanted() -> bool {
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    text.get(..length) != Some(&b"0"[..])
}

/// Both tests to ours, one compare-and-swap each: a dead neighbour is taken on no PC. True when both are ours, or
/// the switch leaves X4's (body pose's arm in 'sim', UI thread, before the first step); false leaves the restore to
/// the caller.
pub fn dead_set() -> bool {
    if !dead_wanted() {
        return dead_restore();
    }
    if STATE.dead.is_set() {
        return dead_state() == SiteState::Ours;
    }
    if dead_state() != SiteState::Original
        || !x4::pin_ok(&active_gravidar_unit::proposed::pin::COPY_CONTACTS_WHOLE)
    {
        return false;
    }
    let Some(page) = page_ready() else {
        return false;
    };
    if !page.write(page_write) {
        return false;
    }
    // First: the original-byte view shows X4's bytes from the swap on.
    STATE.dead.set(true);
    (0..TESTS.len()).all(|i| x4::patch::cas_bytes(TESTS[i], &VIEW_TEST[..JUMP], &dead_jump(page, i)))
}

/// Both tests back to X4's; false when one is neither ours nor X4's (left alone, still ours to give back).
fn dead_restore() -> bool {
    if !STATE.dead.is_set() {
        return true;
    }
    let Some(page) = STATE.page.get() else {
        return false;
    };
    let mut all = true;
    for (i, &rva) in TESTS.iter().enumerate() {
        let (now, ours) = (test_at(i).load_plain::<[u8; JUMP]>(), dead_jump(page, i));
        all &= now[..] == VIEW_TEST[..JUMP]
            || (now == ours && x4::patch::cas_bytes(rva, &ours, &VIEW_TEST[..JUMP]));
    }
    if all {
        STATE.dead.set(false);
    }
    all
}

/// The page near X4's copies, reserved once.
fn page_ready() -> Option<CodePage<PAGE_BYTES>> {
    if STATE.page.get().is_none() {
        STATE.page.set(CodePage::<PAGE_BYTES>::near(
            &active_gravidar_unit::proposed::function::COPY_CONTACTS,
            |page| {
                let start = page.address_at(0).expect("page start");
                (0..CALLS).map(call_at).chain((0..TESTS.len()).map(test_at)).all(|site| {
                    let d = x4::patch::rel32(site, start);
                    d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
                })
            },
        ));
    }
    STATE.page.get()
}

/// The whole page: the hooks' stubs, then our two tests.
fn page_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    stubs_write(code)
        && (0..TESTS.len()).all(|i| {
            let taken = test_at(i).offset(VIEW_TEST.len());
            dead_code(code, DEAD_AT + DEAD_STRIDE * i as u32, taken, taken.offset(usize::from(NOT_TAKEN)))
        })
}

/// Take X4's three calls: all or none. Called once body pose is armed (UI thread, before the first step).
pub fn install() {
    STATE.off.set(match try_install() {
        Ok(()) => CText::of(c"-"),
        Err(why) => CText::of(why),
    });
}

/// `install`, or why not.
fn try_install() -> Result<(), &'static core::ffi::CStr> {
    if STATE.installed.is_set() {
        return Ok(());
    }
    if !(0..CALLS).all(|i| call_is(i, rel_x4(i))) {
        return Err(c"call");
    }
    if !x4::pin_ok(&active_gravidar_unit::proposed::pin::COPY_CONTACTS_WHOLE)
        || dead_state() == SiteState::Foreign
    {
        return Err(c"code");
    }
    let page = page_ready().ok_or(c"page")?;
    // With `dead_set` before it the page is written already, and X4's tests run through it.
    if !STATE.dead.is_set() && !page.write(page_write) {
        return Err(c"page");
    }
    // First: the original-byte view shows X4's bytes from the swap on.
    STATE.installed.set(true);
    for i in 0..CALLS {
        if !call_swap(i, rel_x4(i), rel_to(i, stub_at(page, i))) {
            return Err(if restore() { c"swap" } else { c"swap_foreign" });
        }
    }
    Ok(())
}

/// Every call and test of ours back to X4's; false when one is neither ours nor X4's (left alone).
pub fn restore() -> bool {
    let calls = calls_restore();
    dead_restore() && calls
}

/// The calls' part of `restore`.
fn calls_restore() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    let Some(page) = STATE.page.get() else {
        return false;
    };
    let mut all = true;
    for i in 0..CALLS {
        let ours = rel_to(i, stub_at(page, i));
        all &= call_is(i, rel_x4(i)) || (call_is(i, ours) && call_swap(i, ours, rel_x4(i)));
    }
    if all {
        STATE.installed.set(false);
        STATE.off.set(CText::of(c"restored"));
    }
    all
}

/// The calls, the tests and the page are as `install` and `dead_set` left them; true when nothing is ours.
pub fn owned() -> bool {
    let tests = !STATE.dead.is_set()
        || (dead_state() == SiteState::Ours
            && STATE.page.get().is_some_and(|page| {
                (0..TESTS.len()).all(|i| page.holds(DEAD_AT + DEAD_STRIDE * i as u32, &DEAD_TEST))
            }));
    tests && calls_owned()
}

/// The calls' part of `owned`.
fn calls_owned() -> bool {
    !STATE.installed.is_set()
        || STATE.page.get().is_some_and(|page| {
            (0..CALLS).all(|i| {
                call_is(i, rel_to(i, stub_at(page, i)))
                    && page.holds_jump(STUB_STRIDE * i as u32, c_api::copy_hook(i))
            })
        })
}

/// Each displacement and test of ours in `[a, b)`, with X4's bytes for it (the original-byte view).
pub fn originals(a: usize, b: usize, mut see: impl FnMut(usize, &[u8])) {
    if STATE.dead.is_set() {
        for i in 0..TESTS.len() {
            let at = test_at(i).value();
            if at < b && at + JUMP > a {
                see(at, &VIEW_TEST[..JUMP]);
            }
        }
    }
    if !STATE.installed.is_set() {
        return;
    }
    for i in 0..CALLS {
        let at = call_at(i).value() + 1;
        if at < b && at + 4 > a {
            see(at, &rel_x4(i).to_le_bytes());
        }
    }
}

/// The counter's part of the BODY_POSE row: dodge (1: it counts), dodge_lists (by call,
/// name:lists/contacts/gone/left out/kept/taken out/apart), dodge_sums and dodge_order (by call), dodge_rows (rows/no
/// room), dodge_dead (1: X4's tests ask the live byte too), dodge_held (dodge_hold.rs, a test's; else 0),
/// dodge_drawn (dodge_drawn.rs).
pub fn status_write(row: &mut Row<'_>) {
    row.int("dodge", STATE.installed.raw());
    row.ctext("dodge_off", STATE.off.get());
    row.key("dodge_lists");
    for (i, tally) in STATE.tallies.iter().enumerate() {
        row.append_text(if i == 0 { "" } else { "," }).append_text(COPY_CALLS[i].name);
        let numbers = [
            &tally.lists,
            &tally.contacts,
            &tally.gone,
            &tally.left_out,
            &tally.kept,
            &tally.taken_out,
            &tally.apart,
        ];
        for (k, number) in numbers.into_iter().enumerate() {
            row.append_text(if k == 0 { ":" } else { "/" }).append_i64(number.load(Ordering::SeqCst));
        }
    }
    let sums: fn(&Tally) -> &AtomicU64 = |tally| &tally.sum;
    for (key, number) in [("dodge_sums", sums), ("dodge_order", |tally| &tally.order)] {
        row.key(key);
        for (i, tally) in STATE.tallies.iter().enumerate() {
            row.append_text(if i == 0 { "" } else { "/" }).append_hex64(number(tally).load(Ordering::SeqCst));
        }
    }
    row.key("dodge_rows");
    row.append_i64(STATE.rows.load(Ordering::SeqCst)).append_text("/");
    row.append_i64(STATE.lost.load(Ordering::SeqCst));
    row.int("dodge_dead", STATE.dead.raw());
    row.key("dodge_held");
    row.append_i64(dodge_hold::held());
    dodge_drawn::status_write(row);
}

#[cfg(test)]
mod tests {
    use super::{CALLS, COPY_CALLS, Counted, Missing, SITES, pair_word, row_kind, row_site, walk};

    /// A list of `contacts`, what X4 took of it, and what the walk makes of it.
    fn run(
        contacts: &[u64],
        took: &[(u64, bool)],
        missing: fn(u64) -> Missing,
    ) -> (Counted, [(u64, u32); 4]) {
        let mut heard = [(0, 0); 4];
        let mut n = 0;
        let counted = walk(
            7,
            contacts.iter().copied(),
            |k| took.get(k).copied(),
            missing,
            |id, kind| {
                heard[n] = (id, kind);
                n += 1;
            },
        );
        (counted, heard)
    }

    #[test]
    fn a_neighbour_left_out_is_told_from_one_that_is_gone() {
        let missing = |id| match id {
            20 => Missing::LeftOut,
            30 => Missing::Gone,
            _ => Missing::Apart,
        };
        let (counted, heard) = run(&[10, 20, 30, 40, 50], &[(10, true), (50, true)], missing);
        let sum = pair_word(7, 10).wrapping_add(pair_word(7, 50));
        let order = pair_word(pair_word(7, 10) ^ 7, 50);
        assert_eq!(
            counted,
            Counted { contacts: 5, gone: 1, left_out: 1, apart: 1, sum, order, ..Counted::default() }
        );
        assert_eq!(heard[..2], [(20, row_kind::LEFT_OUT), (0, 0)]);
    }

    #[test]
    fn a_neighbour_kept_though_it_left() {
        let (counted, heard) = run(&[10, 20], &[(10, true), (20, false)], |_| panic!("all were taken"));
        assert_eq!((counted.kept, counted.left_out, counted.gone), (1, 0, 0));
        assert_eq!(heard[0], (20, row_kind::KEPT));
    }

    /// One dead neighbour, freed already on one PC and still held on the other: the lists are the same, and what
    /// differs is only which of the two numbers it counts to.
    #[test]
    fn a_dead_neighbour_is_in_nobodys_list() {
        let freed = run(&[10, 20], &[(10, true)], |_| Missing::Gone).0;
        let held = run(&[10, 20], &[(10, true)], |_| Missing::TakenOut).0;
        assert_eq!((freed.sum, freed.order, freed.kept), (held.sum, held.order, held.kept));
        assert_eq!((freed.gone, freed.taken_out, held.gone, held.taken_out), (1, 0, 0, 1));
    }

    /// Two PCs with the same lists have the same sum, whatever thread was first; one neighbour less shows, and
    /// whose neighbour it is counts.
    #[test]
    fn the_sum_shows_an_unlike_list() {
        let all = run(&[10, 20], &[(10, true), (20, true)], |_| Missing::Gone).0.sum;
        let one = run(&[10, 20], &[(10, true)], |_| Missing::LeftOut).0.sum;
        assert_ne!(all, one);
        assert_ne!(pair_word(10, 20), pair_word(20, 10));
        assert_ne!(pair_word(0, 20), pair_word(20, 0));
    }

    /// The same neighbours in another order: the same sum, another order.
    #[test]
    fn the_order_shows_beside_the_sum() {
        let one = run(&[10, 20], &[(10, true), (20, true)], |_| Missing::Gone).0;
        let two = run(&[20, 10], &[(20, true), (10, true)], |_| Missing::Gone).0;
        assert_eq!(one.sum, two.sum);
        assert_ne!(one.order, two.order);
    }

    /// Each displacement lies in one aligned 16-byte block (one compare-and-swap), and the rows' names are found.
    #[test]
    fn the_calls_can_be_swapped_and_have_names() {
        for call in &COPY_CALLS {
            assert!((call.rva + 1) % 16 + 4 <= 16);
        }
        assert_eq!(row_site(SITES), Some("dodge_refresh"));
        assert_eq!(row_site(SITES + CALLS), None);
        assert_eq!(row_site(0), None);
    }
}
