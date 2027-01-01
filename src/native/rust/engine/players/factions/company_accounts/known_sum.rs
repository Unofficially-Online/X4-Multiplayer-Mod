//! Whose offers each player knows, in sums (the COMPANY_ACCOUNTS row, every 60 steps). A trader's search passes over a
//! station whose offers its player does not know before it asks for ware, price or amount, and nothing tells that it did.
//! X4 asks two things (READING, 0x726610 and 0x6d5900): whether the radar sees the station now, and a list of stations it
//! remembers, each with the second until which. Both are the same on every PC as long as the worlds are.
//!
//! `list` writes one player's list down, for a save's notes and for a player who joins (`sector_owner::price_memory`).
//! Read only. A third thing X4 asks, the radar access a script gave for a while, is not in the row.
use x4::data::thread_state;
use x4::{Address, Component, Row, os, tls};

use super::offers_sum::{galaxy, mix, station, stations};
use crate::determinism::creation::world_identity;
use crate::players::factions::players_property::tree;
use crate::players::slots::pilot_death::c_api::{first_player, slot_player};

/// Players, at most.
const PLAYERS: u32 = 8;
/// Factions, at most.
const FACTIONS: usize = 1024;
/// Entries of one list, at most.
const ENTRIES: u32 = 1 << 16;
/// Entries named for each player: those that end last, so the ones written last.
const NAMED: usize = 3;
/// Room in the row for them.
const NAMED_BYTES: usize = NAMED * 36 + 4;
/// Microseconds in a second.
const MICROSECONDS: u64 = 1_000_000;

/// [player]: the map of the stations whose offers it remembers, by their numbers of this run.
const REMEMBERED: usize = 0x7420;
/// [entry]: the station's number of this run (8 bytes).
const RUNTIME: usize = 0x20;
/// [entry]: the second until which it is remembered (8 bytes).
const UNTIL: usize = 0x28;
/// Up to here a second means for ever, as X4 asks.
const FOR_EVER: f64 = -0.9999;
/// Seconds that are the same but for how they were reckoned.
const A_HAIR: f64 = 1e-6;
/// What ends within so many seconds is counted on its own.
const SOON: f64 = 600.0;
/// [station]: 1 while the radar sees it (1 byte).
const SEEN: usize = 0x3c8;

/// What one player remembers.
#[derive(Clone, Copy)]
struct Remembered {
    /// All entries, those still open, those of them that end soon, those for ever.
    counts: [u32; 4],
    /// Over all entries: station and second.
    sum: u64,
    /// The entries that end last, the last one first: the second, the station's key.
    last: [(f64, u64); NAMED],
}

impl Remembered {
    /// Nothing.
    const NEW: Self = Self { counts: [0; 4], sum: 0, last: [(0.0, 0); NAMED] };

    /// The station with `key`, remembered until `until`; it is `now`.
    fn add(&mut self, key: u64, until: f64, now: f64) {
        let ever = until <= FOR_EVER;
        let open = ever || until >= now;
        let of = [true, open, open && !ever && until - now <= SOON, ever];
        for (count, is) in self.counts.iter_mut().zip(of) {
            *count += u32::from(is);
        }
        self.sum = self.sum.wrapping_add(mix(mix(key) ^ until.to_bits()));
        if let Some(at) = self.last.iter().position(|last| (until, key) > *last) {
            self.last[at..].rotate_right(1);
            self.last[at] = (until, key);
        }
    }
}

/// The second it is in the game, for this thread; 0 without one.
fn now() -> f64 {
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
        return 0.0;
    }
    block.offset(thread_state::GAME_TIME).load_plain::<f64>()
}

/// What `player` remembers.
fn remembered(player: Address, now: f64, key: impl Fn(u64) -> u64) -> Remembered {
    let mut all = Remembered::NEW;
    let _: Option<()> = tree::find(player.offset(REMEMBERED), |entry| {
        let runtime = entry.offset(RUNTIME).read::<u64>()?;
        all.add(key(runtime), entry.offset(UNTIL).read::<f64>()?, now);
        (all.counts[0] == ENTRIES).then_some(())
    });
    all
}

/// Entries in one part of a player's list,
pub(super) const PART: u32 = 100;
/// and the letters of one, at most.
pub(super) const PART_BYTES: usize = PART as usize * (2 * (16 + 1)) + 1;

/// What the player at `player` remembers, in the order of X4's numbers: `row` gets part `part` (from 1 on) as "station:until
/// station:until", both in hex, a station by `name` (0: left out) and the second by its bits. How many there are in all.
pub(super) fn list(player: Address, part: u32, row: &mut Row<'_>, name: impl Fn(u64) -> u64) -> u32 {
    let mut count = 0;
    if player.is_null() {
        return count;
    }
    let _: Option<()> = tree::find(player.offset(REMEMBERED), |entry| {
        let (runtime, until) = (entry.offset(RUNTIME).read::<u64>()?, entry.offset(UNTIL).read::<f64>()?);
        let name = Some(name(runtime)).filter(|&name| name != 0)?;
        if count / PART + 1 == part {
            if count % PART != 0 {
                row.append_text(" ");
            }
            row.append_hex_u64(name).append_text(":").append_hex64(until.to_bits());
        }
        count += 1;
        (count == ENTRIES).then_some(())
    });
    count
}

/// The entries of the player at `player` that were written again from a list end at the very second they had there: X4 reckons it
/// from now on, which can miss it by the last digit, and `known=` is a sum of the digits. `given`: station and second's bits, by
/// station. One X4 let end later than that since stays as it is.
pub(crate) fn end_as_given(player: Address, given: &[(u64, u64)]) {
    let _: Option<()> = tree::find(player.offset(REMEMBERED), |entry| {
        let runtime = entry.offset(RUNTIME).read::<u64>()?;
        let at = given.binary_search_by_key(&runtime, |&(station, _)| station).ok()?;
        let (is, was) = (entry.offset(UNTIL).read::<f64>()?, f64::from_bits(given[at].1));
        if is != was && (is - was).abs() < A_HAIR {
            entry.offset(UNTIL).store_plain::<f64>(was);
        }
        None
    });
}

/// The stations the radar sees now: how many, and a sum of their keys. Two sums that differ by one station give its key.
fn seen() -> (u32, u64) {
    let galaxy = galaxy();
    let (mut count, mut sum) = (0, 0u64);
    if galaxy.is_null() {
        return (count, sum);
    }
    let mut each = |at: u64| {
        let seen = Address::new(at as usize).offset(SEEN).read::<u8>().is_some_and(|seen| seen != 0);
        if let Some(runtime) = seen.then(|| station(at)).flatten().and_then(Component::runtime_id) {
            count += 1;
            sum = sum.wrapping_add(mix(world_identity::portable_key(runtime)));
        }
    };
    let _: Option<usize> = (0..FACTIONS).find(|&number| stations(galaxy, number, &mut each).is_none());
    (count, sum)
}

/// The row's fields: `known=` for each player entries:open:of them ending within 600 s:for ever:sum; `known_last=` the
/// three that end last, station:second (its bits); `radar=` stations:sum; `known_us=` what all this took, this PC's own.
pub fn fields(row: &mut Row<'_>) {
    let from = os::performance_counter();
    let now = now();
    let players = (1..=PLAYERS)
        .map(|player| (player, if player == 1 { first_player() } else { slot_player(player) }))
        .filter(|(_, object)| !object.is_null());
    let mut all = [None; PLAYERS as usize];
    for (to, (player, object)) in all.iter_mut().zip(players) {
        *to = Some((player, remembered(object, now, world_identity::portable_key)));
    }
    row.key("known");
    for (player, known) in all.iter().flatten() {
        row.append_uint(*player);
        for count in known.counts {
            row.append_text(":").append_uint(count);
        }
        row.append_text(":").append_hex64(known.sum).append_text(";");
    }
    row.key("known_last");
    for (player, known) in all.iter().flatten().filter(|(_, known)| known.counts[0] != 0) {
        if !row.has_room(NAMED_BYTES) {
            break;
        }
        row.append_uint(*player);
        for (until, key) in known.last {
            row.append_text(":").append_hex_u64(key).append_text(":").append_hex64(until.to_bits());
        }
        row.append_text(";");
    }
    let (count, sum) = seen();
    row.key("radar").append_uint(count).append_text(":").append_hex64(sum);
    let took = u64::try_from(os::performance_counter() - from).unwrap_or(0);
    let second = u64::try_from(os::performance_frequency()).unwrap_or(0).max(1);
    row.key("known_us").append_u64(took.saturating_mul(MICROSECONDS) / second);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry of X4's map: above, left, right, colour, station, second.
    fn entry(left: usize, right: usize, runtime: u64, until: f64) -> [u64; 6] {
        [0, left as u64, right as u64, 0, runtime, until.to_bits()]
    }

    /// Where something of a test lies.
    fn at<T>(of: &T) -> usize {
        core::ptr::from_ref(of) as usize
    }

    /// A player's list is read whole: open ones, those that end soon, those for ever and those that ran out.
    #[test]
    fn a_list_is_counted() {
        let [low, high] = [entry(0, 0, 3, 90.0), entry(0, 0, 9, -1.0)];
        let right = entry(0, at(&high), 7, 18_100.0);
        let root = entry(at(&low), at(&right), 5, 500.0);
        let mut player = [0u64; REMEMBERED / 8 + 2];
        player[REMEMBERED / 8 + 1] = at(&root) as u64;
        let read = remembered(Address::new(at(&player)), 100.0, |runtime| runtime * 16);
        assert_eq!(read.counts, [4, 3, 1, 1]);
        assert_eq!(read.last, [(18_100.0, 7 * 16), (500.0, 5 * 16), (90.0, 3 * 16)]);
    }

    /// The list in parts, each entry by the name asked for; what has none is left out and not counted.
    #[test]
    fn a_list_is_written_in_parts() {
        let [low, high] = [entry(0, 0, 3, 90.0), entry(0, 0, 9, -1.0)];
        let root = entry(at(&low), at(&high), 5, 500.0);
        let mut player = [0u64; REMEMBERED / 8 + 2];
        player[REMEMBERED / 8 + 1] = at(&root) as u64;
        let part = |part: u32| {
            let mut out = [0u8; PART_BYTES];
            let mut row = Row::begin(&mut out);
            let name = |runtime| if runtime == 5 { 0 } else { runtime * 16 };
            let count = list(Address::new(at(&player)), part, &mut row, name);
            let length = row.len();
            (count, length, out)
        };
        let (count, length, out) = part(1);
        assert_eq!((count, &out[..length]), (2, b"30:4056800000000000 90:bff0000000000000".as_slice()));
        assert_eq!((part(2).0, part(2).1), (2, 0));
        let mut out = [0u8; 8];
        assert_eq!(list(Address::NULL, 1, &mut Row::begin(&mut out), |runtime| runtime), 0);
    }

    /// Behind a load an entry ends at the very second the list had; one that ends later by now, one for ever and one that was not in
    /// the list stay.
    #[test]
    fn an_entry_ends_at_the_very_second() {
        let was = 500.3f64.to_bits();
        let mut low = entry(0, 0, 3, 90.0);
        let mut high = entry(0, 0, 9, -1.0);
        let [low, high] = [&raw mut low, &raw mut high].map(|entry| entry as usize);
        let mut root = entry(low, high, 5, f64::from_bits(was + 1));
        let root = &raw mut root as usize;
        let mut player = [0u64; REMEMBERED / 8 + 2];
        player[REMEMBERED / 8 + 1] = root as u64;
        let list = [(3, 80.0f64.to_bits()), (5, was), (9, (-1.0f64).to_bits())];
        end_as_given(Address::new(at(&player)), &list);
        let ends = [low, root, high].map(|entry| Address::new(entry).offset(UNTIL).load_plain::<f64>());
        assert_eq!(ends, [90.0, 500.3, -1.0]);
    }

    /// The order in which entries come does not matter; another second or another station does.
    #[test]
    fn the_sum_sees_station_and_second() {
        let sum = |entries: [(u64, f64); 2]| {
            let mut all = Remembered::NEW;
            entries.iter().for_each(|&(key, until)| all.add(key, until, 0.0));
            all.sum
        };
        let one = sum([(1, 5.0), (2, 6.0)]);
        assert_eq!(one, sum([(2, 6.0), (1, 5.0)]));
        assert_ne!(one, sum([(1, 6.0), (2, 5.0)]));
        assert_ne!(one, sum([(1, 5.0), (3, 6.0)]));
        assert_ne!(one, sum([(1, 5.0), (2, 6.000_000_1)]));
    }

    /// Nobody there, nothing remembered.
    #[test]
    fn an_empty_list_is_empty() {
        let player = [0u64; REMEMBERED / 8 + 2];
        let read = remembered(Address::new(at(&player)), 0.0, |runtime| runtime);
        assert_eq!((read.counts, read.sum), ([0; 4], 0));
    }
}
