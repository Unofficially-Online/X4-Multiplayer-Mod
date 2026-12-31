//! A mission's or offer's lasting name found and read on this PC (names_compute), and the names used so far: an
//! offer leaves X4's list when it is taken, while its briefing is still to be closed.
use x4::lockstep::mix;
use x4::{Address, Cell, Row, data};

use super::c_api;
use super::cues_find::cue;
use super::managers_read::{read_count, read_list, read_manager};
use super::names_compute::{Entry, LIST_MAX, List, Name, World, find, key_of, name_of, read_cue};
use super::offers_log;
use crate::perf::sector_owner;

/// Names kept after their use (a player has one briefing open at a time).
const KEPT: usize = 64;
/// Objectives of a briefing that count for `content`, at most.
const STEPS_READ: usize = 64;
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

/// Dynamic sector loading is on: each PC works out its own player's surroundings alone, and people, talks and what
/// happens to a player's ship there are known to that PC first.
pub fn loading() -> bool {
    x4::perf_hooks::satt_mode() == 2
}

/// Whether cues travel by their names, and who has them is asked first: with dynamic sector loading their runtime IDs
/// differ between the PCs; when sectors have owners (perf/sector_owner) a script may have made another offer here.
pub fn on() -> bool {
    loading() || sector_owner::requested()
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
pub(super) fn read_live(id: u64) -> Option<u64> {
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

/// What the open offer of that name holds here, as one number that is never 0; 0: there is none. The same offer can hold
/// something else on another PC: its script chose the target or the level by what that PC knows of the sectors.
pub fn content(name: Name) -> u32 {
    use data::mission_offer::proposed::SIZE;

    let list = data::mission_manager::OFFERS;
    let manager = read_manager(data::mission_manager::global::INSTANCE.rva);
    let own = own_id(name);
    let read = || {
        let count = IDS.with_mut(|ids| read_list(manager, list, SIZE, ids))?;
        let at = IDS.load()[..count].iter().position(|&id| id == own)?;
        content_at(manager.offset(list).read::<Address>()?.offset(at * SIZE as usize))
    };
    if own == 0 { 0 } else { read().unwrap_or(0) }
}

/// `content` of the entry of X4's list at `offer`.
pub(super) fn content_at(offer: Address) -> Option<u32> {
    use data::mission_offer::proposed::{KIND, LEVEL, REWARD, STEP_KIND, STEP_SIZE, STEPS, THEME};

    let plain = |at: usize| offer.offset(at).read::<u32>();
    let first = offer.offset(STEPS).read::<Address>()?;
    let steps = usize::try_from(read_count(offer, STEPS, STEP_SIZE)).ok()?.min(STEPS_READ);
    let kinds = (0..steps).map(|step| first.offset(step * STEP_SIZE as usize + STEP_KIND).read::<u32>());
    Some(content_of(
        [plain(KIND)?, plain(THEME)?, plain(LEVEL)?],
        offer.offset(REWARD).read::<u64>()?,
        kinds.map(|kind| kind.unwrap_or(u32::MAX)),
    ))
}

/// `content` of what was read: type, main type and level, the reward, each objective's type. No text: every PC has its
/// own language.
fn content_of(plain: [u32; 3], reward: u64, steps: impl Iterator<Item = u32>) -> u32 {
    let numbers = plain.into_iter().map(u64::from).chain([reward]).chain(steps.map(u64::from));
    numbers.fold(0, |key, number| mix(key ^ number.wrapping_add(1))) as u32 | 1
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
    offers_log::forget();
}

#[cfg(test)]
mod tests {
    use super::content_of;

    /// The two PCs' offers of pre-1: one place, another level. Every number counts, and none is no offer (0).
    #[test]
    fn another_level_reward_or_objective_is_another_content() {
        let of = |plain, reward, steps: &[u32]| content_of(plain, reward, steps.iter().copied());
        let own = of([3, 7, 3], 1_250_000, &[4, 9]);
        assert_eq!(own, of([3, 7, 3], 1_250_000, &[4, 9]));
        for other in [
            of([3, 7, 4], 1_250_000, &[4, 9]),
            of([7, 3, 3], 1_250_000, &[4, 9]),
            of([3, 7, 3], 1_250_100, &[4, 9]),
            of([3, 7, 3], 1_250_000, &[4]),
            of([3, 7, 3], 1_250_000, &[9, 4]),
        ] {
            assert!(other != own && other != 0);
        }
        assert_ne!(of([0; 3], 0, &[]), 0);
    }
}
