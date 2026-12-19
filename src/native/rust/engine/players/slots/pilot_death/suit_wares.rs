//! Inventory and built-in wares for the probe's suit request. X4 may replace the map's inline storage.
use core::ffi::{CStr, c_char, c_uint};

use x4::c::{cstr_bounded, refer, slice_mut};
use x4::data::{component, r#macro, macro_holder, macro_properties, player, std_string, ware};
use x4::guard::{Filter, catch};
use x4::{Address, CText, Row};

use super::c_api;
use super::suit_state;
use super::types::{PLAYER_SLOTS, SUIT_ID, SUIT_WARES};
use super::x4_needs::map_alignment;

/// One ware of a suit list (C's psuit_ware): X4's ware, how many and its id.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SuitWare {
    /// X4's ware.
    pub ware: Address,
    /// How many of it.
    pub count: u32,
    /// The ware's id, NUL-terminated.
    pub id: [c_char; SUIT_ID],
}

impl SuitWare {
    /// The ware's id.
    fn name(&self) -> &[u8] {
        cstr_bounded(self.id.as_ptr(), SUIT_ID).expect("ware id")
    }
}

/// The list the probe asks for (C's psuit_list): the wares by id, the suit macro, and why a request stopped
/// ("-": it did not).
#[repr(C)]
pub struct SuitList {
    /// Wares in use.
    pub n: c_uint,
    /// "-", or why the request stopped.
    pub why: CText,
    /// The suit macro's id, NUL-terminated.
    pub r#macro: [c_char; SUIT_ID],
    /// The wares.
    pub w: [SuitWare; SUIT_WARES],
}

impl SuitList {
    /// An empty list whose request has not stopped (C's memset to zero, then why = "-").
    const OPEN: Self = Self {
        n: 0,
        why: CText::of(c"-"),
        r#macro: [0; SUIT_ID],
        w: [SuitWare { ware: Address::NULL, count: 0, id: [0; SUIT_ID] }; SUIT_WARES],
    };

    /// Whether the request is still going.
    fn going(&self) -> bool {
        self.why.is(c"-")
    }

    /// Stop the request for this reason (the partial list stays).
    fn stop(&mut self, why: &'static CStr) {
        self.why = CText::of(why);
    }

    /// The wares in use.
    fn wares(&self) -> &[SuitWare] {
        &self.w[..self.n as usize]
    }
}

/// The eject's stack map, checked against psuit_map.
#[repr(C)]
pub struct SuitMap {
    /// Two entries or a pointer to the grown array.
    pub storage: [u8; 32],
    /// Two while inline.
    pub capacity: u64,
    /// Entries in use.
    pub count: u64,
}

impl SuitMap {
    /// The empty inline map.
    pub fn open() -> Self {
        Self { storage: [0; 32], capacity: 2, count: 0 }
    }

    /// The pointer in the first word after X4 grows the map.
    fn heap(&self) -> Address {
        Address::new(usize::from_ne_bytes(self.storage[..8].try_into().expect("ware storage")))
    }

    /// Release only grown storage, in X4's allocation units. A fault skips the remainder of the guard.
    pub fn close(&mut self) {
        if self.capacity != 2 {
            let memory = self.heap();
            if !memory.is_null() && suit_state::can_release() {
                let mask = map_alignment() - 1;
                let bytes = (self.capacity as usize).wrapping_mul(16).wrapping_add(mask) & !mask;
                suit_state::release_map(memory, bytes, map_alignment() as u32);
            }
        }
        *self = Self::open();
    }
}

/// The tests also fill inline entries through this address.
pub fn entries(map: *const SuitMap) -> *const u8 {
    let record = refer(map).expect("suit map");
    if record.capacity == 2 { map.cast() } else { record.heap().as_c() }
}

/// Read the two ends separately, even for an empty vector.
pub fn bounds(vector: Address) -> Option<(Address, Address)> {
    let first = vector.read::<Address>()?;
    let last = vector.offset(8).read::<Address>()?;
    (!first.is_null() && last >= first).then_some((first, last))
}

/// Read exactly the string's bytes, including the invalid characters on a rejected identifier.
fn identifier(at: Address, out: &mut [c_char; SUIT_ID]) -> bool {
    if at.is_null() {
        return false;
    }
    let Some(size) = at.offset(std_string::SIZE).read::<usize>() else {
        return false;
    };
    let Some(capacity) = at.offset(std_string::CAPACITY).read::<usize>() else {
        return false;
    };
    if size == 0 || size >= SUIT_ID || capacity < size {
        return false;
    }
    let inline = capacity < std_string::proposed::INLINE_CAPACITY_10 as usize;
    let data = if inline { at } else { at.read().unwrap_or(Address::NULL) };
    let bytes = slice_mut(out.as_mut_ptr().cast::<u8>(), SUIT_ID);
    if data.is_null() || !data.read_into(&mut bytes[..size]) {
        return false;
    }
    bytes[size] = 0;
    bytes[..size].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// Merge by ware identity before applying the limit on distinct identifiers.
fn add(list: &mut SuitList, item: Address, count: u32) {
    if item.is_null() || count == 0 {
        return;
    }
    let n = list.n as usize;
    if let Some(known) = list.w[..n].iter_mut().find(|known| known.ware == item) {
        known.count = known.count.wrapping_add(count);
    } else if n >= SUIT_WARES {
        list.stop(c"too_many");
    } else if !identifier(item.offset(ware::ID), &mut list.w[n].id) {
        list.stop(c"ware_id");
    } else {
        list.w[n].ware = item;
        list.w[n].count = count;
        list.n += 1;
    }
}

/// Decode a ware and count using the address of the entry X4 filled.
fn decode(entry: Address) -> Option<(Address, u32)> {
    let key = entry.read::<usize>()?;
    let value = entry.offset(8).read::<u32>()?;
    Some((Address::new(key ^ entry.value()), (key as u32 & 0x7fff_ffff) ^ value))
}

/// Append inventory wares in map order, keeping the partial list on a failed read (C's psuit_take).
pub fn take(list: *mut SuitList, map: *const SuitMap) {
    take_into(&mut slice_mut(list, 1)[0], map);
}

/// Append inventory wares in map order, keeping the partial list on a failed read.
fn take_into(list: &mut SuitList, map: *const SuitMap) {
    let mut entry = Address::new(entries(map) as usize);
    let count = refer(map).expect("suit map").count;
    if count > 4 * SUIT_WARES as u64 || (count != 0 && entry.is_null()) {
        list.stop(c"map");
        return;
    }
    for _ in 0..count {
        let Some((item, n)) = decode(entry) else {
            list.stop(c"map");
            return;
        };
        add(list, item, n);
        entry = entry.offset(16);
    }
}

/// The suit macro contributes one ware per built-in connection, including X4's empty connection.
fn built_ins(list: &mut SuitList, suit: Address) {
    let range = suit_state::built_in(suit);
    if range.is_null() {
        return;
    }
    let Some((mut at, end)) = bounds(range) else {
        return;
    };
    if (end.value() - at.value()) / 8 > 64 {
        return;
    }
    while at < end && list.going() {
        let Some(mut item) = at.read::<Address>() else {
            break;
        };
        at = at.offset(8);
        if item.is_null() {
            let Some(holder) = suit_state::empty_holder().read::<Address>().filter(|p| !p.is_null()) else {
                continue;
            };
            item = holder.offset(macro_holder::proposed::EMPTY_CONNECTION_MACRO);
        }
        let data = suit_state::properties(item);
        if data.is_null() {
            continue;
        }
        if let Some(ware) = data.offset(macro_properties::proposed::WARE).read() {
            add(list, ware, 1);
        }
    }
}

/// The guarded part of the probe's request, including the release before the built-in walk.
fn gather(player: Address, list: &mut SuitList, map: &mut SuitMap) -> bool {
    let character = player.offset(component::MACRO).read::<Address>().filter(|p| !p.is_null());
    let suit = character.map(|item| suit_state::suit_macro(suit_state::character(item)));
    let Some(suit) = suit.filter(|p| !p.is_null()) else {
        list.stop(c"no_suit_macro");
        return false;
    };
    if !identifier(suit.offset(r#macro::NAME), &mut list.r#macro) {
        list.stop(c"suit_macro_name");
        return false;
    }
    if let Some(inv) = player.offset(player::INVENTORY).read::<Address>().filter(|p| !p.is_null()) {
        suit_state::fill(inv, map, suit_state::equipment_filter());
    }
    take_into(list, map);
    map.close();
    built_ins(list, suit);
    list.going()
}

/// Slots above one have their own inventory when a player exists; slot 1's is X4's own player's (its own suit
/// when X4 made no eject suit: respawn::stay_first).
pub fn owner(k: u32) -> Address {
    match k {
        1 => c_api::first_player(),
        2..=PLAYER_SLOTS => c_api::slot_player(k),
        _ => Address::NULL,
    }
}

/// Compare the identifiers of two adjacent wares.
fn misplaced(list: &SuitList, j: usize) -> bool {
    list.w[j - 1].name() > list.w[j].name()
}

/// Return a sorted list only after the whole guarded request succeeds.
pub fn collect(k: u32, list: *mut SuitList) -> bool {
    let player = owner(k);
    let list = &mut slice_mut(list, 1)[0];
    *list = SuitList::OPEN;
    let mut map = SuitMap::open();
    if player.is_null() {
        list.stop(c"no_player");
        return false;
    }
    if !suit_state::can_fill() {
        list.stop(c"off");
        return false;
    }
    match catch(Filter::AccessViolation, || gather(player, list, &mut map)) {
        Ok(true) => {}
        Ok(false) => return false,
        Err(_) => {
            list.stop(c"fault");
            suit_state::suit_fault();
            return false;
        }
    }
    for i in 1..list.n as usize {
        let mut j = i;
        while j > 0 && misplaced(list, j) {
            list.w.swap(j, j - 1);
            j -= 1;
        }
    }
    suit_state::list_ready();
    true
}

/// Write the probe's comma-separated list. A truncated list has an empty first byte.
pub fn text(list: *const SuitList, out: *mut c_char, capacity: usize) -> usize {
    if capacity == 0 {
        return 0;
    }
    let list = refer(list).expect("suit list");
    let mut row = Row::begin_c(out, capacity);
    row.finish();
    for (i, item) in list.wares().iter().enumerate() {
        if i > 0 {
            row.append_text(",");
        }
        row.append_chars(item.name());
        row.append_text(":").append_uint(item.count);
        if !row.fits() {
            Row::begin_c(out, capacity).finish();
            return 0;
        }
    }
    row.len()
}
