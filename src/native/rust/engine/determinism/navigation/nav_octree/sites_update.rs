//! Validate each instruction against the original target or the stub this gate owns.
use x4::data::nav_view::site::{DOCK_LINE_ASK_CALL, VIEW_ASK_CALL};
use x4::data::nav_view::{DOCK_LINE_ASK_FLAG_AT, VIEW_ASK_FLAG_AT};
use x4::facts::{Function, Site};
use x4::{Address, image};

use super::state::STATE;
use super::types::{BASE_SITES, DEADLINE, INVALIDATE, PIN_BYTES, PLACE, POSE, REQUEST, SITES};
use super::x4_needs::{BASE_PINS, DEADLINE_PINS, INSTRUCTION, SNAPSHOT_PINS, site};
use super::{c_api as c, stubs_write};

/// Install the lookup and creation path before the worker can start a new build or request.
const ORDER: [usize; SITES] = [18, 17, 16, 3, 2, 0, 1, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Snapshot collection also needs requests and invalidations in the two observation modes. The collector's
/// own questions belong to it alone: without snapshots the collector stays X4's.
fn used(index: usize) -> bool {
    if matches!(site(index).kind, POSE | PLACE) {
        return c::snapshot() != 0;
    }
    index < BASE_SITES
        || c::mode() >= DEADLINE
        || (c::snapshot() != 0 && matches!(site(index).kind, REQUEST | INVALIDATE))
}

/// Address immediately following this instruction, in the current image.
pub fn after(index: usize) -> Address {
    image::address(site(index).rva).offset(INSTRUCTION)
}

/// Signed displacement to the supplied target, including the C test's stand-in.
pub fn relative(index: usize, target: Address) -> i32 {
    target.value().wrapping_sub(after(index).value()) as i32
}

/// Displacement to the original cache method.
fn original(index: usize) -> i32 {
    relative(index, image::address(site(index).target))
}

/// Zero for stock, one for ours, negative for a changed or unreadable instruction.
pub fn state(index: usize) -> i32 {
    let mut bytes = [0; INSTRUCTION];
    let instruction = site(index);
    if !image::address(instruction.rva).read_into(&mut bytes) || bytes[0] != instruction.op {
        return -1;
    }
    if bytes[1..] == original(index).to_le_bytes() {
        return 0;
    }
    if !c::stubs.get().is_null() && bytes[1..] == relative(index, stubs_write::stub(index)).to_le_bytes() {
        return 1;
    }
    -1
}

/// Restore only the displacement of each complete, recognized instruction in the pin's copy.
fn pin(pin: &Function) -> bool {
    let size = pin.size as usize;
    if size > PIN_BYTES {
        return false;
    }
    STATE.pin.with_mut(|buffer| {
        let copy = &mut buffer[..size];
        if !image::address(pin.rva).read_into(copy) {
            return false;
        }
        for i in 0..SITES {
            let rva = site(i).rva;
            if rva < pin.rva || rva.wrapping_add(INSTRUCTION as u32) > pin.rva.wrapping_add(pin.size) {
                continue;
            }
            if state(i) < 0 {
                return false;
            }
            let at = (rva - pin.rva) as usize;
            copy[at + 1..at + INSTRUCTION].copy_from_slice(&original(i).to_le_bytes());
        }
        x4::mem::hash_ok_c(copy, pin.sha)
    })
}

/// The snapshot pins precede the extra cache and lookup pins.
pub fn pins() -> bool {
    BASE_PINS.into_iter().all(pin)
        && (c::snapshot() == 0 || SNAPSHOT_PINS.into_iter().all(pin))
        && (c::mode() < DEADLINE || DEADLINE_PINS.into_iter().all(pin))
}

/// Every selected site must point to the native target before arming.
pub fn stock() -> bool {
    (0..SITES).all(|i| !used(i) || state(i) == 0)
}

/// The display paths whose lookup asks for a missing octree, with the ask flag's place in each block: the
/// processing module's route to a docked player's station, and the approach line a docking bay draws for this
/// PC's own player. Only one PC runs them, so their ask must not enter the list every PC shares.
static VIEW_CALLS: [(&Site, u32); 2] =
    [(&VIEW_ASK_CALL, VIEW_ASK_FLAG_AT), (&DOCK_LINE_ASK_CALL, DOCK_LINE_ASK_FLAG_AT)];

/// The display path's ask flag: one for X4's call, which may start a missing octree.
const VIEW_ASKS: u8 = 1;

/// Our flag: the display path only reads an octree that already exists.
const VIEW_READS: u8 = 0;

/// Room for the display call's block when it is read (ours, not an X4 number).
const VIEW_BLOCK_ROOM: usize = 32;

/// Zero for a native display lookup, one for ours, negative for any other block. Every byte other than
/// the ask flag must match, so a foreign change to the call or its arguments is never patched.
fn view_call_state((call, flag_at): (&Site, u32)) -> i32 {
    let block = call.original();
    let flag = flag_at as usize;
    let mut room = [0; VIEW_BLOCK_ROOM];
    let Some(now) = room.get_mut(..block.len()) else {
        return -1;
    };
    if flag >= block.len() || image::base().is_null() || !image::address(call.rva).read_into(now) {
        return -1;
    }
    if now[..flag] != block[..flag] || now[flag + 1..] != block[flag + 1..] {
        return -1;
    }
    match now[flag] {
        VIEW_ASKS => 0,
        VIEW_READS => 1,
        _ => -1,
    }
}

/// The state all display lookups share; negative when one is foreign or they differ.
pub fn view_ask_state() -> i32 {
    let [first, second] = VIEW_CALLS.map(view_call_state);
    if first == second { first } else { -1 }
}

/// Swap one ask flag between X4's value and ours; false when it did not hold the expected one.
fn view_call_patch((call, flag_at): (&Site, u32), ours: bool) -> bool {
    let (from, to) = if ours { (VIEW_ASKS, VIEW_READS) } else { (VIEW_READS, VIEW_ASKS) };
    c::replace_byte(call.rva + flag_at, &from, &to) != 0
}

/// Swap every ask flag. When one refuses, those already swapped go back and the answer is false.
pub fn view_ask_patch(ours: bool) -> bool {
    for (i, &call) in VIEW_CALLS.iter().enumerate() {
        if !view_call_patch(call, ours) {
            for &swapped in VIEW_CALLS.iter().take(i) {
                view_call_patch(swapped, !ours);
            }
            return false;
        }
    }
    true
}

/// Put X4's ask flags back, each once it is ours or already native; keep the mark for a retry otherwise.
fn view_ask_unpatch() {
    if c::view_ask_done() == 0 {
        return;
    }
    let mut native = true;
    for call in VIEW_CALLS {
        let state = view_call_state(call);
        native &= state == 0 || (state == 1 && view_call_patch(call, false));
    }
    if native {
        c::set_view_ask_done(0);
    }
}

/// A site already restored by another caller counts as clear. Retain every failed bit for a retry.
pub fn unpatch() -> bool {
    view_ask_unpatch();
    for i in 0..SITES {
        let bit = 1 << i;
        if c::done.get() & bit == 0 {
            continue;
        }
        let current = state(i);
        if current == 0
            || (current == 1 && c::swap_relative(i, relative(i, stubs_write::stub(i)), original(i)))
        {
            c::done.set(c::done.get() & !bit);
        }
    }
    c::done.get() == 0 && c::view_ask_done() == 0
}

/// Track each successful change before attempting the next one.
pub fn install() -> bool {
    for i in ORDER {
        if used(i) {
            if !c::swap_relative(i, original(i), relative(i, stubs_write::stub(i))) {
                return false;
            }
            c::done.set(c::done.get() | (1 << i));
        }
    }
    true
}

/// All marked sites still address their gate stubs.
pub fn owned() -> bool {
    (0..SITES).all(|i| c::done.get() & (1 << i) == 0 || state(i) == 1)
}
