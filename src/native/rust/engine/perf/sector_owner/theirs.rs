//! What X4 tells a PLAYER of a fight, or of a thing they own: a ship of theirs has attacked something, has killed it, was hit
//! or is lost, has mined or dropped something, an account of theirs has changed. X4 posts all this on the player, who is its
//! source, and the player may stand in another sector than the ship, with another owner or with none. So the sector of the
//! PLAYER decided whose event it was. With a ship of theirs that fights far away, in the sector of another PC, that PC works
//! the hit out and hears of it, as the only one, or throws it away as something from a sector that is not its own.
//! READING of X4 (ScriptEventHandler::OnPlayerOwnedObjectAttackedObject, OnPlayerOwnedObjectKilled, OnKilledComponent) and of
//! its own words for the events: of the first nine kinds five leave the first value empty and name the ship or its victim behind
//! it, so what an event is about (`events::about`) was not found either.
//! Now the first thing such an event names that lies in a sector says whose it is, and where one thing hit another the one
//! that was hit is asked first: a hit is worked out where the victim lies, and the shooter may be through a gate while its
//! missile still flies. Two kinds name the shooter before the victim (`VICTIM_BEHIND`). The scripts that wait for it note the loss
//! of standing, the warning, the police, the crew's experience, a mission's kill: they hear it on every PC, with the
//! sector's turn, as everything else that happens there.
//! A HIT ON THE SHIP A PLAYER IS ON (`SHIP_HIT`) is the tenth: nothing first, then what was hit, the shooter, and the missile or the
//! bullet. MEASURED (volley438-0594, both logs): unguided missiles burst at player 1's ship in a sector that was PC 1's from step
//! 1,950 on. PC 1 told 45 hits with its turns, and both PCs' scripts heard them. PC 2, where the same ship was hit by its own
//! copies of the missiles, handed 45 more to the script at once and alone. That took two shared numbers each time, the first in
//! 1,956, and the game parted in 1,957. READING: X4 posts it past its queue (0x608020 for a missile, 0xd528f0 for a bullet), and a
//! copy's touch comes out of the physics, so neither a Move nor a source said where it was, and it was everybody's. Now the
//! place of what was hit decides. `sown_ev_ship_hits`: such hits in a place with an owner that came with no sector's Move, once
//! for every script that listened: each PC's own number. `X4MP_SHIP_HIT_TOLD=0`, the same on every PC, is for the test that shows
//! the fault: they are counted, and everybody's as before.
//! A DEAL of the player's own that begins, is called off or is over (`DEALS`) is posted on the player, too, and names nothing but
//! the deal: so the player's sector decided. MEASURED (sells-buys-0498, step 7,868): the player stood in a sector nobody owns,
//! a deal in an owned one was over, and its owner's PC heard of that at once and alone; the worlds parted there. Now the
//! place of the deal decides (`trade::sector`), and the scripts hear of it on every PC with the end of the ship's order, as
//! of the deals of all others (`events::OVER`). `sown_ev_deals_away`: so many times that was another sector than the player's.
//! A deal that is gone, or of which neither side is in a sector, is nobody's, and no PC hears of it (`sown_ev_deals_lost`, has
//! to be 0): the one that worked it out would be alone with it.
//! A DRIVE AND A MODE of the player's own (`DRIVES`: travel drive, boost, travel or scan mode) belong to who works the
//! player's place out, whoever started them. X4 tells of them in the moment they begin, past its queue, so nothing said whose
//! they are, and what a mission script starts was everybody's. MEASURED (docks12-stays, 0512): player 1's ship travelled by
//! autopilot in a sector of PC 1; in 2,192 a script started its travel drive on PC 2, and the script that tells the player so
//! ran there alone and took a shared number. READING: the autopilot has X4's script of the modes set the travel mode, on both
//! PCs in one step; on PC 1 the drive was charging by then, and on PC 2, which hears of it with the turn, setting the mode
//! starts it. Now the player's own PC tells of the drive, and what comes of the others' copies is heard by nobody.
//! THE AUTOPILOT of the player's own is one of them: that it has a goal, and that it is off. X4 tells of both past its queue as
//! well. MEASURED (docks14-land1, 0514): player 1 landed by autopilot in a sector of PC 1 in 2,317; in 2,339 X4 ended the
//! autopilot on PC 2 alone, and a mission's script that heard of it took a shared number there. READING: every PC did a press
//! of player 1 then that ends the autopilot. On PC 1 it was off since the landing, and X4 does nothing then; PC 2 hears of a
//! landing by a record, and that had not come yet.
//! WHAT X4 SIGNALS TO THE SHIP'S COMPUTER THEN, 'autopilot_disengaged', IS ONE OF THEM, TOO (`says_off`): the voice says it, and
//! that takes shared numbers. MEASURED (find42f-ap, 0542f): player 2's autopilot ended by itself in 2,895 on PC 2, which works
//! their place out, and all heard of it in 2,912. The player had pressed the stop in 2,901, every PC did that in 2,915, and PC 1,
//! where the autopilot was on until then, heard of it once more, alone. Player 2's place had an owner, player 1's had none.
//! READING: our code hands what X4 signals to the computer of players 2 to 8 to the scripts that listen at player 1's, and does
//! not say whose it is, so player 1's place decided; and a click's signal to player 1's own computer is taken for a menu's, which
//! is everybody's (`clicks`). Now the owner of the player's own place tells it, whatever ended the autopilot, and what another PC's
//! X4 says of its copy is heard by nobody. `sown_ev_off_said` counts these signals in a place with an owner, once for every script
//! that listened: each PC's own number.
//! LATER THAN X4 ITSELF: in a place with an owner the voice says that the autopilot is off when the owner's word is here, some 17
//! steps behind the press (0.3 s). The ship is the player's in the step of the press, as before.
//! Not covered: 'autopilot_engaged' stays as it was. X4 does not start the autopilot of a ship that lies in a dock, say, and a PC
//! that has not heard of a landing yet would not say it. READING, no game has shown it.
//! WHAT X4 SIGNALS TO A PLAYER WHOSE COPY IS PUT INTO ITS DOCK, 'stopactivity', IS ONE OF THEM (`docks_a_copy`). X4 ends the
//! player's activity whenever their ship lands, and says so also when there was none (READING, 0x9fd330 and 0x9b30d0,
//! share-roads). The PC that works the place out does that at the landing and tells it with the turn; the others put the ship into
//! the dock when they hear of it (players/slots/pilot_places), and their X4 said it once more, to the scripts of that PC alone.
//! MEASURED (stays1-0562, both logs): player 1 landed in a sector of PC 1 in 2,696, PC 2 put the ship there in 2,699, and 86
//! scripts heard 'stopactivity' on PC 2 alone in that step (`sown_hx_said`). Nothing parted, for no mode was on; a mode that is
//! on ends by this word, and that takes shared numbers, as in game D below. Now it is heard by nobody there.
//! `sown_ev_stop_said` counts these signals, once for every script that listened: each PC's own number, above 0 on the PC of
//! another player says that this stood. Only while a ship is put into a dock: a player's own press of a mode is heard as ever.
//! Not covered: the same landing in a place that is everybody's, where every PC's copy lands by itself.
//! THE START OF A TRAVEL waits in X4's queue until the drive is charged, twice: on the ship, and on the player who flies it. The
//! ship's goes with its state (session/own_snap/drives_of.h), the player's stood where each PC had begun to charge. MEASURED
//! (docks21-stays and docks19-stays, 0521 and 0519): player 1 flew by autopilot, on PC 1 the drive charged from about 2,009 on;
//! on PC 2 the script of the modes began a charge of its own in 2,064. In 2,074 the ship came into a sector nobody owns, and
//! the scripts heard that the travel had started in 2,091 on PC 1 and in 2,146 on PC 2. Now the player's goes with the ship's
//! (`flier_of`), at a crossing, with a turn and at an opening. `sown_ts_put`: times it was put here, and `sown_ts_else` those of
//! them where it had stood at another moment or not at all: each PC's own.
//! `sown_ev_drives` counts these events in a place with an owner, once for every script that listened, and `sown_ev_pilots`
//! those of them of the autopilot: each PC's own.
//! INSIDE A RECORD the same holds (`in_a_record`). A signal to a player whose place has an owner is told by that one, so the
//! scripts of the modes hear 'startactivity' and 'stopactivity' while a record is done, when each PC's scripts hear by
//! themselves whatever X4 raises. MEASURED (recorded game D, 0536): player 1's travel mode was to end in 996, on both PCs by the
//! same script. On PC 1, which works that place out, the mode's end had been kept and was told in 998; on PC 2 alone the script
//! that tells a player of a mode heard of it in 996 and again in 998, and took one shared number more. INFERENCE: PC 1's mode had
//! ended by itself before the signal came, and X4 does nothing then; PC 2's was still on, so the script ended it there.
//! `sown_ev_drives_told` counts those: each PC's own, above 0 somewhere says that this stands. `X4MP_DRIVE_TOLD=0`: as before,
//! for a counter-proof, the same on every PC.
//! WHAT X4'S SCAN FOR LEAKS AND LOCKS TELLS THE PLAYER (`LEAKS`: an unlock begins, fails, is done, is impossible) is one of them, too.
//! Where a player's place has an owner that PC alone scans for them (`scans`), and X4 posts these words on the player past its queue.
//! What our code hands to the scripts that listen at player 1 for players 2 to 8 has its source (`late::at_once`); X4's own post, to
//! the scripts that are that player's own, and for player 1 to all, has none, and was everybody's. MEASURED (a round on 0.29.9.3,
//! both logs): player 2, in the suit, opened a leak of their story in 41,565; their PC alone heard the word 5e6 then (`sown_hx_by`),
//! the story's step went on there alone and took a shared number, and the two parted in 41,566. Now the owner of the player's
//! place, who did the scan, tells it, and all hear it in one step. `sown_ev_leaks` counts them in a place with an owner, once for
//! every script that listened: each PC's own. `X4MP_LEAK_TOLD=0`, the same on every PC: as before, for the test that shows the fault.
//! WHAT IS MADE FOR THE PLAYER'S COMPANY (`WORKS`: a building begins, a part or all of it is ready, a ship or a station stands, a
//! ship is fitted, a module begins and ends what it makes, a bomb sticks, a wreck is taken in, a crew is hired) has no place
//! either. X4 posts it on the thing, which says where it is, and once more on X4's player, whose first value it leaves empty,
//! and it lets that one wait in the player's queue until the sector's Move is over. So the player's own place decided. READING
//! (0x761720, 0x38eb90, 0x397420, 0x391b20, 0x39ac80, 0x7639d0, 0x43a080, 0x8479c0, 0x5783c0, 0x5773c0, 0x45a900 and their
//! handlers): with a factory of the company in the sector of player 2, and player 1 in a place that is everybody's, player 2's
//! PC alone hears of it, which parts the worlds; with player 1 in a sector of their own no PC hears of it, and a mission that
//! waits for it waits for good. The scripts that listen are 87 places in stories, subscriptions and notes. Now the thing says
//! where, as with a deed. `sown_ev_works`: so many were told, the same on every PC; `sown_ev_works_away`: so many times that was
//! another sector than the player's, once for every script that listened: each PC's own. NOT PROVEN by a game yet.
//! A HIT ON A ROCK, ITS CRYSTAL OR A PLACE TO MINE, AND THE END OF ONE BY A PLAYER, ARE HEARD BY NOBODY in a sector with an owner
//! (`is_at_a_rock`): each PC makes the rocks around its own player alone (`strewn`), so such an event was told with the name of a
//! thing the other PCs do not have in their world. MEASURED (mine2q-0591, both logs): player 2, alone in a sector of PC 2, shot at the
//! crystal of a rock from 1,361 on. X4 told of a hit on a rock 28 times up to 1,953, and each time the check of the script of
//! a player who attacks (Notifications) waited for the owner's word on PC 2 alone; in 1,675, 1,716 and 1,953 the same script's check
//! for a hit on a ship elsewhere waited in the same step. READING: a check that waits has a number of its step, so from there on PC 1
//! takes the word of one check for that of another. The same scene parted in 1,802 (mine2-0587) and 1,798 (mine2-0591): the script of
//! a ship of theirs that attacks went on on PC 2 alone and took a shared number.
//! Of the 28 places in X4's scripts that wait for these kinds three do something for a rock (READING); the others ask for its owner
//! first, or for a ship.
//! Those three are the lesson in mining and the mining contest, both SCENARIOS (`SCENARIO`): these hear as before, for their players
//! are all beside the rocks. The lock of a lockbox hangs on the box, not on a rock: a player gets their experience for it as ever.
//! `sown_ev_at_rocks`: so many were kept from a script, each PC's own.
//! Not covered: a scenario whose players are apart; and a wreck or a lockbox out of a field that is there on one PC alone: the same
//! script asks the same of it when a player shoots at it (READING, share-audit; no game has shown it).
//! Not covered: when the sector opens in the very moment between X4's post and its delivery, its owner hears of it alone.
//! Not covered: a claimed object (0x4bd), which is done by a script, or by a click every PC does. And when none of the things
//! lies in a sector any longer, the player's sector decides as before.
use core::ffi::CStr;
use core::ops::RangeInclusive;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{event, script_event_handler};
use x4::{Address, Row, net, registry};

use super::events::{FIRST, VALUES, component_in, count, deal_in, in_sector};
use super::near::Rule;
use super::values::VALUE;
use super::{Decides, PLAN, asked, borders, decides, leave, local, looks, region_things, scans, trade};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::slots::pilot_fire;

/// The nine kinds: event_player_killed_object, _owned_attacked, _owned_attacked_object, _owned_destroyed,
const FIGHTS: [u32; 4] = [0x4ba, 0x4bb, 0x4bc, 0x4be];
/// _owned_killed_object, _owned_collected_resource, _owned_dropped_objects, _owned_money_updated, event_player_attacked_object.
const OTHERS: [u32; 5] = [0x4bf, 0x4c0, 0x4c1, 0x4c2, 0x4c5];
/// event_player_ship_hit: nothing, what was hit, the shooter, the missile or the bullet (0x9b8440, 0xcac0d0). See the head.
pub(super) const SHIP_HIT: u32 = 0x4c3;

/// The two of them whose values are nothing, the shooter, the victim; in the others the victim, or the one thing there is,
/// comes first.
const VICTIM_BEHIND: [u32; 2] = [0x4bc, 0x4bf];

/// Those that tell of a hit on something, or of its end: event_player_killed_object, _owned_attacked_object, _owned_killed_object,
/// _attacked_object.
const HITS: [u32; 4] = [0x4ba, 0x4bc, 0x4bf, 0x4c5];

/// With this the names of the files begin in which X4 has its scenarios, lessons among them.
const SCENARIO: &[u8] = b"Scenario_";

/// event_player_build_started, _build_finished, _build_finished_components, _build_cancelled, _built_ship, _built_station,
/// _build_loadout_applied, _production_started, _production_finished, _production_cancelled: nothing, and the thing.
const MADE: RangeInclusive<u32> = 0x544..=0x54d;
/// event_player_bomb_attached, _assigned_hired_actor, _recyclable_processing_started and _recyclable_processed: the same, and in
/// the second of them who was hired stands before the ship or station.
const WORKS: [u32; 4] = [0x5ed, 0x5ff, 0x60e, 0x60f];

/// event_player_trade_started, _cancelled, _completed: nothing, and the deal in the second value.
const DEALS: [u32; 3] = [0x4f1, 0x4f2, 0x4f3];

/// event_player_changed_activity, event_player_boost_* and event_player_travelmode_*.
const DRIVES: [u32; 9] = [0x4fa, 0x58a, 0x58b, 0x58c, 0x58d, 0x5e0, 0x5e1, 0x5e2, 0x5e3];
/// event_autopilot_deactivated, and event_autopilot_target_set, whose first value is the goal (0xcb8bd0, 0xcb8b20).
const PILOTS: [u32; 2] = [0x59b, 0x59c];
/// event_player_signal_unlock_started, _failed, _finished, _impossible: nothing, and the leak (0xcbadb0, 0xcbae60, 0xcbaf10, 0xcbb010).
const LEAKS: RangeInclusive<u32> = 0x5e4..=0x5e7;
/// What X4 signals to the ship's computer when the autopilot is off (0x72bb10).
pub(super) const IS_OFF: &[u8] = b"autopilot_disengaged";
/// What X4 signals to a player when an activity of theirs ends (0x9fd330).
pub(super) const STOPS: &[u8] = b"stopactivity";

/// Those handed over behind a turn, or by themselves: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those another sector decided than the player's own, each once for every script that listened: this PC's own number.
static AWAY: AtomicU64 = AtomicU64::new(0);
/// See the head: `sown_ev_ship_hits`.
static SHIP_HITS: AtomicU64 = AtomicU64::new(0);
/// The same as `TOLD` and `AWAY`, of `MADE` and `WORKS`.
static WORKS_TOLD: AtomicU64 = AtomicU64::new(0);
static WORKS_AWAY: AtomicU64 = AtomicU64::new(0);
/// The same of `DEALS`.
static DEALS_AWAY: AtomicU64 = AtomicU64::new(0);
/// Those of `DEALS` no sector was found for.
static DEALS_LOST: AtomicU64 = AtomicU64::new(0);
/// Those of `HITS` on a rock in a sector with an owner, each once for every script that listened: this PC's own number.
static AT_ROCKS: AtomicU64 = AtomicU64::new(0);
/// Those of `DRIVES` and `PILOTS` in a place with an owner, each once for every script that listened: this PC's own number.
static DRIVES_OWNED: AtomicU64 = AtomicU64::new(0);
/// The same of `PILOTS` alone.
static PILOTS_OWNED: AtomicU64 = AtomicU64::new(0);
/// The same of `says_off`.
static OFF_SAID: AtomicU64 = AtomicU64::new(0);

/// The player whose ship this PC puts into its dock right now, a copy; 0: nobody's.
static LANDS: AtomicU32 = AtomicU32::new(0);
/// Signals of `STOPS` that came meanwhile in a place with an owner, once for every script that listened: each PC's own number.
static STOP_SAID: AtomicU64 = AtomicU64::new(0);

/// Those of `DRIVES` and `PILOTS` that came while a record was done: this PC's own number.
static IN_RECORDS: AtomicU64 = AtomicU64::new(0);
/// See the head; read as a session begins.
const SWITCH: &CStr = c"X4MP_DRIVE_TOLD";
static ASKS_IN_RECORDS: AtomicBool = AtomicBool::new(true);
/// The same for `SHIP_HIT`.
const HIT_SWITCH: &CStr = c"X4MP_SHIP_HIT_TOLD";
static ASKS_AT_HITS: AtomicBool = AtomicBool::new(true);
/// Those of `LEAKS` in a place with an owner, each once for every script that listened: this PC's own number.
static LEAKS_OWNED: AtomicU64 = AtomicU64::new(0);
/// The switch of `LEAKS`; on, unless it says 0.
const LEAK_SWITCH: &CStr = c"X4MP_LEAK_TOLD";
static ASKS_AT_LEAKS: AtomicBool = AtomicBool::new(true);

/// Players whose start of a travel was put where their ship's stands,
static STARTS: AtomicU64 = AtomicU64::new(0);
/// and those of them who had another one here, or none: each PC's own.
static STARTS_ELSE: AtomicU64 = AtomicU64::new(0);

/// The player at the controls of `ship`; null: nobody, or no place has an owner by distance. The same on every PC.
fn flier_of(ship: Address) -> Address {
    if PLAN.rule() != Some(Rule::Near) {
        return Address::NULL;
    }
    let seated = (2..=PLAYERS_MAX as u32).find(|&slot| pilot_fire::at_helm(slot, ship));
    seated.or_else(|| borders::has_player(ship).then_some(1)).map_or(Address::NULL, scans::player_in)
}

/// X4 tells a player of a deed or a thing of theirs with this keyword.
pub(super) fn is_deed(keyword: u32) -> bool {
    FIGHTS.contains(&keyword) || OTHERS.contains(&keyword) || keyword == SHIP_HIT
}

/// X4 tells its player with this keyword of something that is made for their company.
pub(super) fn is_work(keyword: u32) -> bool {
    MADE.contains(&keyword) || WORKS.contains(&keyword)
}

/// X4 tells a player of a deal of their own with this keyword.
pub(super) fn is_deal(keyword: u32) -> bool {
    DEALS.contains(&keyword)
}

/// X4 tells a player of a drive, a mode or the autopilot of their own with this keyword.
pub(super) fn is_drive(keyword: u32) -> bool {
    DRIVES.contains(&keyword) || PILOTS.contains(&keyword)
}

/// X4's scan for leaks and locks tells its player with this keyword.
pub(super) fn is_leaks(keyword: u32) -> bool {
    LEAKS.contains(&keyword)
}

/// The event `handler` hears is X4's signal to a ship's computer that the autopilot is off: its second value is that word.
pub(super) fn says_off(handler: Address) -> bool {
    signals(handler, IS_OFF)
}

/// The event `handler` hears is a signal, and its second value is `word`.
pub(super) fn signals(handler: Address, word: &[u8]) -> bool {
    handler.offset(script_event_handler::EVENT_ID).read::<u32>() == Some(event::MD_OBJECT_SIGNALLED)
        && asked::is_note(handler.offset(FIRST + VALUE), word)
}

/// `put` puts this PC's copy of the ship of `player` into its dock: what X4 tells that player of it is told by whoever works
/// their place out.
pub(crate) fn docks_a_copy<R>(player: u32, put: impl FnOnce() -> R) -> R {
    LANDS.store(player, Relaxed);
    let done = put();
    LANDS.store(0, Relaxed);
    done
}

/// Whose copy lands right now (`docks_a_copy`).
pub(super) fn lands() -> Option<u32> {
    Some(LANDS.load(Relaxed)).filter(|&player| player != 0)
}

/// X4 signals the end of an activity because a copy is put into its dock, in a place with an owner: who that is, and the sector.
fn of_a_landing(handler: Address) -> Option<(Decides, u64)> {
    let player = lands().filter(|_| signals(handler, STOPS)).map(scans::player_in)?;
    let known = in_sector(local::sector_key(player.value()));
    if known.0 == Decides::Everyone {
        return None;
    }
    count(&STOP_SAID);
    Some(known)
}

/// The event tells of a drive, a mode, the autopilot or a leak's scan of X4's player, whose place has an owner: who that is, and the sector.
/// None: it is another event, or the place is everybody's.
pub(super) fn of_a_drive(handler: Address) -> Option<(Decides, u64)> {
    if let Some(known) = of_a_landing(handler) {
        return Some(known);
    }
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    let is_said = says_off(handler);
    let is_leaks = is_leaks(keyword) && ASKS_AT_LEAKS.load(Relaxed);
    if !is_said && !is_leaks && !is_drive(keyword) {
        return None;
    }
    let player = scans::x4s_player();
    let known = in_sector(local::sector_key(player.value()));
    if known.0 == Decides::Everyone {
        return None;
    }
    if is_said {
        count(&OFF_SAID);
        return Some(known);
    }
    if is_leaks {
        count(&LEAKS_OWNED);
        return Some(known);
    }
    count(&DRIVES_OWNED);
    PILOTS_OWNED.fetch_add(PILOTS.contains(&keyword).into(), Relaxed);
    Some(known)
}

/// The same while a record is done on every PC, when all else is everybody's: the owner keeps such an event and tells it, the
/// others hear it from there. None: no record is done, what is done is the sector's own work (`local::by_some`), or as above.
pub(super) fn in_a_record(handler: Address) -> Option<(Decides, u64)> {
    if !asks(leave::is_as_is(), local::in_sector(), ASKS_IN_RECORDS.load(Relaxed)) {
        return None;
    }
    let known = of_a_drive(handler)?;
    count(&IN_RECORDS);
    Some(known)
}

/// See `in_a_record`; `is_on`: the switch.
pub(super) fn asks(is_record: bool, is_sectors: bool, is_on: bool) -> bool {
    is_on && is_record && !is_sectors
}

/// Who works out the sector the deed was done in, and the sector; None: the event is none, or nothing it names lies in one.
pub(super) fn raised_by(handler: Address) -> Option<(Decides, u64)> {
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    if is_deal(keyword) {
        let sector = deal_in(handler, 1).and_then(trade::sector);
        match sector {
            None => count(&DEALS_LOST),
            Some(sector) if sector != local::source_sector() => count(&DEALS_AWAY),
            Some(_) => {}
        }
        return Some(of_deal(sector, in_sector));
    }
    let sector_at = |n| {
        let object = registry::find(component_in(handler, n)?)?;
        Some(local::sector_key(Address::of(object).value()))
    };
    let sector = done_in(keyword, sector_at)?;
    let known = in_sector(sector);
    if keyword == SHIP_HIT {
        SHIP_HITS.fetch_add((known.0 != Decides::Everyone).into(), Relaxed);
        return Some(known).filter(|_| ASKS_AT_HITS.load(Relaxed));
    }
    if sector != local::source_sector() {
        count(if is_deed(keyword) { &AWAY } else { &WORKS_AWAY });
    }
    Some(known)
}

/// The sector a deed or a work was done in, as `place_of` finds it; None: the event is neither, or it lies in no sector.
pub(super) fn done_in(keyword: u32, sector_at: impl Fn(usize) -> Option<u64>) -> Option<u64> {
    if is_deed(keyword) || is_work(keyword) { place_of(keyword, sector_at) } else { None }
}

/// Who works out a deal in the sector `sector` (`known` says it of a sector), and the sector. None: it is nowhere, and nobody
/// does, whichever PC asks.
pub(super) fn of_deal(sector: Option<u64>, known: impl Fn(u64) -> (Decides, u64)) -> (Decides, u64) {
    sector.map_or((Decides::Elsewhere, 0), known)
}

/// Where the deed was done: of the sectors the event's values lie in (`sector_at` a value's number; None or 0: in none) the
/// victim's, else the first there is.
pub(super) fn place_of(keyword: u32, sector_at: impl Fn(usize) -> Option<u64>) -> Option<u64> {
    let victim = VICTIM_BEHIND.contains(&keyword).then_some(2);
    victim.into_iter().chain(0..VALUES).filter_map(sector_at).find(|&sector| sector != 0)
}

/// What was hit, or has ended, by the event `keyword`: of the things its values name (`named` a value's number; None or 0: none)
/// the victim. None: another event, or it names none.
pub(super) fn victim_of(keyword: u32, named: impl Fn(usize) -> Option<u64>) -> Option<u64> {
    if !HITS.contains(&keyword) {
        return None;
    }
    let named = |n| named(n).filter(|&own| own != 0);
    // Never the shooter, when the victim is nowhere any more.
    if VICTIM_BEHIND.contains(&keyword) { named(2) } else { (0..VALUES).find_map(named) }
}

/// The mission script with this name, its file's first, belongs to a scenario.
pub(super) fn is_a_scenarios(name: &[u8]) -> bool {
    name.starts_with(SCENARIO)
}

/// The event `script` is about to hear tells of a player's hit on a rock, or on what hangs on one, in a sector with an owner, or
/// of its end: no script hears of it, on no PC, but those of a scenario. See the head.
pub(super) fn is_at_a_rock(script: Address) -> bool {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>().unwrap_or(0);
    let Some(victim) = victim_of(keyword, |n| component_in(script, n)) else { return false };
    let Some(thing) = registry::find(victim).map(Address::of) else { return false };
    let is_so = decides(local::sector_key(thing.value())) != Decides::Everyone
        && region_things::is_of_a_rock(thing)
        && !is_a_scenarios(&looks::name_of(script));
    AT_ROCKS.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// An event with this keyword is handed to its scripts.
pub(super) fn told(keyword: u32) {
    TOLD.fetch_add(is_deed(keyword).into(), Relaxed);
    WORKS_TOLD.fetch_add(is_work(keyword).into(), Relaxed);
}

/// Another session begins.
pub(super) fn forget() {
    for (switch, is_on) in
        [(SWITCH, &ASKS_IN_RECORDS), (HIT_SWITCH, &ASKS_AT_HITS), (LEAK_SWITCH, &ASKS_AT_LEAKS)]
    {
        let mut text = [0; 4];
        let length = net::environment_variable(switch, &mut text);
        is_on.store(!(length == 1 && text[0] == b'0'), Relaxed);
    }
    [
        &TOLD,
        &AWAY,
        &SHIP_HITS,
        &WORKS_TOLD,
        &WORKS_AWAY,
        &DEALS_AWAY,
        &DEALS_LOST,
        &AT_ROCKS,
        &DRIVES_OWNED,
        &PILOTS_OWNED,
        &OFF_SAID,
        &STOP_SAID,
        &IN_RECORDS,
        &STARTS,
        &STARTS_ELSE,
        &LEAKS_OWNED,
    ]
    .iter()
    .for_each(|counter| counter.store(0, Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_drives", DRIVES_OWNED.load(Relaxed));
    row.u64("sown_ev_pilots", PILOTS_OWNED.load(Relaxed));
}

/// The part of the `PERF_NEWER` row: the first the same on every PC, the others each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ev_deeds", TOLD.load(Relaxed));
    row.u64("sown_ev_deeds_away", AWAY.load(Relaxed));
    row.u64("sown_ev_deals_away", DEALS_AWAY.load(Relaxed));
    row.u64("sown_ev_deals_lost", DEALS_LOST.load(Relaxed));
}

/// The part of the newest row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ts_put", STARTS.load(Relaxed));
    row.u64("sown_ts_else", STARTS_ELSE.load(Relaxed));
    row.u64("sown_ev_drives_told", IN_RECORDS.load(Relaxed));
}

/// The newest: see `says_off`.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_off_said", OFF_SAID.load(Relaxed));
    row.u64("sown_ev_ship_hits", SHIP_HITS.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row: the first the same on every PC, the others each PC's own.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_works", WORKS_TOLD.load(Relaxed));
    row.u64("sown_ev_works_away", WORKS_AWAY.load(Relaxed));
    row.u64("sown_ev_stop_said", STOP_SAID.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_at_rocks", AT_ROCKS.load(Relaxed));
    row.u64("sown_ev_leaks", LEAKS_OWNED.load(Relaxed));
}

/// For session/own_snap/drives_of.h.
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown flier_of(ship: Address) -> Address = super::flier_of(ship) }
    x4::c_api_function! { [] x4sown flier_put(was_else: i32) = {
        super::count(&super::STARTS);
        super::STARTS_ELSE.fetch_add((was_else != 0).into(), super::Relaxed);
    } }
}
