//! A mission's or offer's lasting name found and read on this PC (names_compute), and the names used so far: an
//! offer leaves X4's list when it is taken, while its briefing is still to be closed.
use x4::lockstep::mix;
use x4::{Address, Cell, Row, data};

use super::c_api;
use super::cues_find::cue;
use super::managers_read::{read_list, read_manager};
use super::names_compute::{Entry, LIST_MAX, List, Name, World, find, key_of, name_of, read_cue};

/// Names kept after their use (a player has one briefing open at a time).
const KEPT: usize = 64;
/// The digits a save keeps of a cue's time.
const SAVED_DIGITS: i32 = 6;

/// The list being named (the UI thread's; one at a time).
static ENTRIES: Cell<[Entry; LIST_MAX]> = Cell::new([Entry { id: 0, place: 0 }; LIST_MAX]);
/// The IDs of the list being named.
static IDS: Cell<[u64; LIST_MAX]> = Cell::new([0; LIST_MAX]);
/// The names used so far with this PC's cue of each, the oldest overwritten.
static USED: Cell<[(Name, u64); KEPT]> = Cell::new([(Name { key: 0, alike: 0 }, 0); KEPT]);
/// The next place in USED.
static USED_NEXT: Cell<usize> = Cell::new(0);

/// Whether cues travel by their names: dynamic sector loading is on, so runtime IDs differ between the PCs.
pub fn on() -> bool {
    x4::perf_hooks::satt_mode() == 2
}

/// A time as a save keeps it, hashed: the same on a PC that loaded it.
fn time_key(time: f64) -> u64 {
    let mut text = [0u8; 32];
    Row::begin(&mut text).append_general(time, SAVED_DIGITS);
    let mut key = 0;
    for part in text.chunks_exact(8) {
        key = mix(key ^ u64::from_le_bytes(part.try_into().unwrap_or_default()));
    }
    key
}

/// The place of the cue `id`, None when it is gone or unreadable.
fn read_live(id: u64) -> Option<u64> {
    let at = cue(id);
    if at.is_null() {
        return None;
    }
    let word = |at: usize| Address::new(at).read::<usize>();
    let world = World { word: &word, path: &c_api::static_key, time: &time_key, vtable: c_api::cue_vtable() };
    read_cue(&world, at.value())
}

/// One of X4's lists read into ENTRIES, then `ask`ed.
fn with_list<T>(list: List, ask: impl FnOnce(&[Entry]) -> Option<T>) -> Option<T> {
    let manager = read_manager(data::mission_manager::global::INSTANCE.rva);
    let (at, size) = match list {
        List::Offers => (data::mission_manager::OFFERS, data::mission_offer::proposed::SIZE),
        List::Missions => (data::mission_manager::MISSIONS, data::mission_entry::proposed::SIZE),
    };
    let count = IDS.with_mut(|ids| read_list(manager, at, size, ids))?;
    ENTRIES.with_mut(|entries| {
        for (i, entry) in entries[..count].iter_mut().enumerate() {
            let id = IDS.at(i);
            *entry = Entry { id, place: read_live(id).unwrap_or(0) };
        }
        ask(&entries[..count])
    })
}

/// The lasting name of the mission or offer `id`, None when it is in neither list and was never used.
pub fn name(id: u64) -> Option<Name> {
    [List::Offers, List::Missions]
        .into_iter()
        .find_map(|list| {
            with_list(list, |entries| {
                name_of(list, entries, entries.iter().position(|entry| entry.id == id)?)
            })
        })
        .or_else(|| {
            USED.load().iter().find(|(used, own)| *own == id && kept(*used, id)).map(|(used, _)| *used)
        })
}

/// This PC's mission or offer of that name, 0 when it has none. A name found is kept for later.
pub fn own_id(name: Name) -> u64 {
    if name == Name::default() {
        return 0;
    }
    let found = [List::Offers, List::Missions]
        .into_iter()
        .find_map(|list| with_list(list, |entries| find(list, entries, name)));
    if let Some(id) = found {
        keep(name, id);
        return id;
    }
    USED.load().iter().find(|(used, id)| *used == name && kept(name, *id)).map_or(0, |(_, id)| *id)
}

/// Whether the cue `id` still is the one that was used under `name`.
fn kept(name: Name, id: u64) -> bool {
    name != Name::default()
        && read_live(id).is_some_and(|place| {
            [List::Offers, List::Missions].into_iter().any(|list| key_of(list, place) == name.key)
        })
}

/// `name` is this PC's `id`, for as long as it is among the last KEPT.
fn keep(name: Name, id: u64) {
    if USED.load().contains(&(name, id)) {
        return;
    }
    let next = USED_NEXT.get();
    USED.set_at(next, (name, id));
    USED_NEXT.set((next + 1) % KEPT);
}

/// A new world: its cues have other IDs.
pub fn forget() {
    USED.fill((Name { key: 0, alike: 0 }, 0));
    USED_NEXT.set(0);
}
