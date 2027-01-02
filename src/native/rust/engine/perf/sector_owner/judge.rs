//! What this PC has of each player, for whoever lays the rows of all PCs side by side. Players who stay apart are worked out on
//! two PCs, and once sectors are loaded per player the step check compares neither their ships nor what is in them: the game
//! would call itself equal while one player's hold is another one on the other PC. So every PC writes, every 60 steps beside
//! its receipt of the step, whose rows have each ship's place, hull and shield and each company's money already, what these do
//! not say: what each player is in, in which sector, who works that out, what is in its holds, and that player's missions.
//! The truth is the row of the player's own PC. Another PC may be late by as long as the owner's word needs, not otherwise.
//! It only reads, and nothing in the game asks what comes of it.
//!
//! WHO WORKS OUT WHICH SECTOR (`owners`, the row `SECTOR_OWNERS`). Whoever lays the saves of two PCs side by side has to know that:
//! what is otherwise in a sector of one PC is that PC's to say, in everybody's sector it is a fault. MEASURED (share-audit, 45
//! sharing games): half of the answers stayed open, for the other rows that say it (`SECTOR_OWNER_SUMS`) are only in games that ask
//! for them. So every sharing game writes the whole list when it is another one than it was, and every `SAY_AGAIN` steps: the
//! newest row at or before a step holds for that step. A look a step, no more. The list is the same on every PC.
//!
//! THE SAME FOR A PLAYER'S EYES (`map`, `gate.path_parallel_status('map'[, FIRST])`): a page of the menu shows how the sectors are split
//! (the owner's wish, 1 January). It asks for it while it is open, and it gets every sector there is, those of all players too.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep};

use super::plan::NAMED_MAX;
use super::{PLAN, equal, hangs, leave, local, near, owner_now, pilot, scans, trade};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::missions::mission_owners;

/// What the row calls each player: the number of the slot.
const NAMES: [&str; PLAYERS_MAX] = ["1", "2", "3", "4", "5", "6", "7", "8"];
/// What stands behind it, in this order. A `-`: this PC has nothing there.
const OF: &str = "aboard/sector/owner/cargo/missions/mission";
/// Steps after which `SECTOR_OWNERS` is written though nobody got or gave a sector.
const SAY_AGAIN: u64 = 600;
/// Sectors that `map` says at once: they have room in one text.
pub(super) const AT_ONCE: usize = 200;
/// The bits of `SINCE` a slot takes.
const SLOT_BITS: u32 = 4;
/// One number of the list written last; 0: none was.
static SAID: AtomicU64 = AtomicU64::new(0);
/// For each sector of the plan whose it was at the last look, and behind that the step it has been theirs since.
static SINCE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];

/// Another session begins.
pub(super) fn forget() {
    SAID.store(0, Relaxed);
    SINCE.iter().for_each(|own| own.store(0, Relaxed));
}

/// The sector with the note `before` in `SINCE` belongs to `slot` in step `tick`: the note it has now.
pub(super) const fn since(before: u64, slot: u32, tick: u64) -> u64 {
    if before & ((1 << SLOT_BITS) - 1) == slot as u64 { before } else { tick << SLOT_BITS | slot as u64 }
}

/// One number of who works out what: never 0.
pub(super) fn number_of(all: impl Iterator<Item = (u64, u32)>) -> u64 {
    all.fold(0, |sum, (key, slot)| lockstep::mix(lockstep::mix(sum ^ key) ^ u64::from(slot))) | 1
}

/// Whether a list with the number `now` is to be written in step `tick`, when `said` is the one written last.
pub(super) const fn is_due(said: u64, now: u64, tick: u64) -> bool {
    said != now || tick.is_multiple_of(SAY_AGAIN)
}

/// All sectors of the plan, each with its place there and the slot of the player whose PC works it out in the step running now; 0: every PC.
fn all() -> impl Iterator<Item = (usize, u64, u32)> {
    let named = (0..PLAN.count()).filter_map(|place| Some((place, PLAN.named(place)?.0)));
    named.map(|(place, key)| (place, key, owner_now(key)))
}

/// Of `all` those one PC works out, each with the slot of its player.
fn owned(all: impl Iterator<Item = (usize, u64, u32)>) -> impl Iterator<Item = (u64, u32)> {
    all.filter(|&(_, _, slot)| slot != 0).map(|(_, key, slot)| (key, slot))
}

/// The row `SECTOR_OWNERS`: how many sectors are known, how many of them one PC works out, and each of these with the slot of its
/// player; the others are everybody's. Nothing when there is nothing new to say.
pub(crate) fn owners(row: &mut Row<'_>) {
    if !super::requested() {
        return;
    }
    let tick = gate::tick();
    let now = number_of(owned(all().inspect(|&(place, _, slot)| {
        let own = &SINCE[place];
        own.store(since(own.load(Relaxed), slot, tick), Relaxed);
    })));
    if !is_due(SAID.swap(now, Relaxed), now, tick) {
        return;
    }
    row.uint("known", PLAN.count() as u32);
    row.uint("owned", owned(all()).count() as u32);
    say_owners(row, owned(all()));
}

/// How the sectors are split now, `AT_ONCE` of them from the `first` on: how many there are, and of each its runtime ID on this PC, the
/// slot of the player whose PC works it out (0: every PC), 1 while it is handed over and not open yet, the step it has been so
/// since, how many objects it had as the sectors were first split, and the players near it and those in it (bit slot - 1; near is in its
/// cluster or one jump away, by the rule that splits the sectors). Nothing in a game whose sectors have no owners.
pub(crate) fn map(row: &mut Row<'_>, first: usize) {
    if !super::requested() {
        return;
    }
    row.uint("known", PLAN.count() as u32).uint("first", first as u32);
    let players = [1, 2, 3, 4, 5, 6, 7, 8].map(|slot| {
        let player = scans::player_in(slot);
        if player.is_null() { 0 } else { local::sector_key(player.value()) }
    });
    for (place, key, slot) in all().skip(first).take(AT_ONCE) {
        let inside = players.iter().enumerate().filter(|&(_, &own)| own == key);
        let step = SINCE[place].load(Relaxed) >> SLOT_BITS;
        say_place(row, leave::runtime_of(key), [
            slot,
            equal::is_standing(place).into(),
            step as u32,
            PLAN.objects(place) as u32,
            near::near_to(place),
            inside.fold(0, |all, (at, _)| all | 1 << at),
        ]);
    }
}

/// One sector of `map`: its runtime ID and what stands behind it.
pub(super) fn say_place(row: &mut Row<'_>, runtime: u64, of: [u32; 6]) {
    row.append_char(b' ').append_hex_u64(runtime);
    for own in of {
        row.append_char(b'/').append_uint(own);
    }
}

/// Each sector of `all` and its slot.
pub(super) fn say_owners(row: &mut Row<'_>, all: impl Iterator<Item = (u64, u32)>) {
    for (key, slot) in all {
        row.append_char(b' ').append_hex_u64(key).append_char(b'/').append_uint(slot);
    }
}

/// The row `PLAYERS_LOOK`: `pc` is the slot of the player on this PC. Empty in a game whose sectors have no owners.
pub(crate) fn write(row: &mut Row<'_>) {
    if !super::requested() {
        return;
    }
    row.uint("pc", view_points::local_slot_now());
    row.text("of", OF);
    for (slot, name) in (1..).zip(NAMES) {
        let player = scans::player_in(slot);
        if !player.is_null() {
            row.key(name);
            say(row, slot, player);
        }
    }
}

/// What this PC has of the player in `slot`, the live object at `player`.
fn say(row: &mut Row<'_>, slot: u32, player: Address) {
    let sector = local::sector_key(player.value());
    let aboard = view_points::player_ship(slot).map(Address::of);
    let key = aboard.and_then(|own| leave::key_told(hangs::runtime_of(own)));
    row.append_hex_u64(key.unwrap_or(0)).append_char(b'/');
    row.append_hex_u64(sector).append_char(b'/');
    row.append_uint(owner_now(sector)).append_char(b'/');
    match aboard.filter(|&own| pilot::has_posts(own)) {
        Some(own) => row.append_hex(trade::cargo(own)),
        None => row.append_char(b'-'),
    };
    row.append_char(b'/');
    match mission_owners::missions_look(slot) {
        Some((many, all)) => row.append_uint(many).append_char(b'/').append_hex_u64(all),
        None => row.append_text("-/-"),
    };
}
