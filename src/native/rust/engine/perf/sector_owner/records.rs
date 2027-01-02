//! What an owner tells everybody: a kind and eight numbers. The owner notes it while its sector's work runs; it goes out
//! with this PC's next input message, and in the step that message belongs to every PC, the owner too, does it: between
//! two steps, slot by slot, in the order it was told, but for what goes by a record that waits (`passing`). So nothing that
//! is told may be done on the owner before, and it happens as late as a player's own input does: some steps, never a
//! carry's hundreds.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Cell, Row, gate, guard, lockstep, os, tls};

use super::events::Kinds;
use super::{
    aboard, afoot, again, berths, borders, builders, built, choices, claims, clicks_wait, computers, crews,
    crystals, doings, drops, empties, equal, every_step, expands, fleets, flown, found, gives, hands,
    job_notes, job_ships, key_aboard, known, laid_out, landed, launched, leaders, leave, lent, local, loot,
    lots, melts, mend, mined, nearby, newborn, newer, news, numbers, octrees, open_zones, order_lists, parts,
    passing, people, pieces, promised, purse, quick, region_things, relations, rock_ore, salvage, saves,
    settled, skills, standing, stores, suit_home, taken_in, takers, throttles, trade, travel, truths, turned,
    turns, wanted, yards,
};
use crate::determinism::attention::view_points;

/// What a record says beside its kind; each kind has its own meaning for them.
pub(crate) type Numbers = [u64; NUMBERS];
/// How many numbers.
pub(super) const NUMBERS: usize = 8;
/// The bytes of a record, at most.
const LONGEST: usize = 2 + NUMBERS * 10;

/// Records not done yet at most: more than all sectors of one PC tell in a minute (forecast 0.4 a step), and room for what
/// ends when all of them are handed over at once (`travel::hurries`).
pub(super) const ROOM: usize = 4096;
/// The first byte of a message: this form.
const VERSION: u8 = 1;
/// The random word's domain for a record, "X4LTELLS".
const DOMAIN: u64 = 0x5834_4c54_454c_4c53;

/// The kind every owner tells by itself every `PULSE_EVERY` steps, so that a game shows that the way works, and how
/// late it is.
const PULSE: u8 = 64;
/// See `PULSE`.
const PULSE_EVERY: u64 = 100;
/// The kinds that tell which shared numbers a PC has laid aside (`numbers`), one for each of its lists. Every PC tells
/// them, in what room the other records leave in a message.
const LAID_ASIDE: [u8; 2] = [65, 66];
/// Fewer than eight of them go out only every so many steps.
const FEW_EVERY: u64 = 30;
/// A part of what a script outside hears of a sector, and the last part of it (`news`).
pub(super) const NEWS: [u8; 2] = [32, 33];
/// The same for news that went in front of all that waited (`tell_first`): the two never mix.
pub(super) const FIRST_NEWS: [u8; 2] = [118, 121];
/// A ship in an owner's sector dies (`leave::die`).
pub(super) const DEATH: u8 = 67;
/// A ship leaves an owner's sector (`pieces`).
pub(super) const PIECE: u8 = 68;
/// A sector's piece (`turns`).
pub(super) const TURN: u8 = 69;
/// The sums an owner asked for (`turns`).
pub(super) const SUMS: u8 = 70;
/// An owner asks one other PC for its sums of a sector (`turns`).
pub(super) const ASK: u8 = 71;

/// Some of the people of a sector that is handed over (`travel`).
pub(super) const PEOPLE: u8 = 72;
/// The sector is nobody's from now on (`travel`).
pub(super) const HANDED: u8 = 73;
/// The sectors of a cluster that are nobody's have an owner from now on (`travel`).
pub(super) const TAKEN: u8 = 74;
/// What a PC has in a sector that was handed over, as one number (`back`).
pub(super) const BACK: u8 = 75;
/// A stage of what is built in an owner's sector is over (`built`).
pub(super) const BUILT: u8 = 76;
/// A script of an owner's sector claimed a ship, or let it go (`claims`).
pub(super) const CLAIM: u8 = 77;
/// A script of an owner's sector gave a ship another leader, or took it from its own (`leaders`).
pub(super) const LEADER: u8 = 78;
/// A script of an owner's sector gave a slot a build (`built`).
pub(super) const BEGIN: u8 = 79;

/// A script of an owner's sector took a build task back (`yards`).
pub(super) const BACK_FROM_YARD: u8 = 80;
/// A script of an owner's sector gave a ship that waits in a yard a loadout of another level (`yards`).
pub(super) const LEVEL: u8 = 81;
/// What a ship has aboard for its weapons, before a yard fits it out (`stores`).
pub(super) const STORES: u8 = 82;
/// A script of an owner's sector gives a yard a task for a ship: some of the wares,
pub(super) const WARES: u8 = 83;
/// then the task (both: `gives`).
pub(super) const GIVEN: u8 = 84;
/// The order of a ship in an owner's sector is over, whose task a yard still has (`gives`).
pub(super) const OVER: u8 = 85;
/// Something in an owner's sector becomes known to a faction, or to all (`known`).
pub(super) const KNOWN: u8 = 86;
/// An engineer in an owner's sector has the wrecks of a station built anew (`expands`).
pub(super) const EXPAND: u8 = 87;
/// A script of an owner's sector tied a slot of a yard to a ship, cut that tie or ended a build (`berths`).
pub(super) const BERTH: u8 = 88;
/// A script of an owner's sector did something with a ship of a job of X4's (`job_ships`).
pub(super) const JOB_SHIP: u8 = 89;
/// The work of an owner's sector changed what a faction thinks of another (`relations`).
pub(super) const RELATION: u8 = 90;
/// A script of an owner's sector asks for a ship of a job,
pub(super) const WANTED: u8 = 91;
/// or for those a fleet lacks (both: `wanted`).
pub(super) const FLEET: u8 = 92;
/// A script of an owner's sector noted something about a ship for its job (`job_notes`).
pub(super) const NOTE: u8 = 93;
/// The work of an owner's sector changed what somebody thinks of a faction for a while (`standing`).
pub(super) const STANDING: u8 = 94;
/// A script of an owner's sector puts somebody at a post of a ship,
pub(super) const POST: u8 = 95;
/// or gives it its radar (both: `crews`).
pub(super) const RADAR: u8 = 96;
/// A script of an owner's sector does one of X4's actions, which every PC does (`doings`).
pub(super) const DOING: u8 = 97;
/// A script of an owner's sector gives a ship the crew it was ordered with (`people`).
pub(super) const CREW: u8 = 98;
/// A script of an owner's sector has a ship throw wares out (`drops`).
pub(super) const DROPPED: u8 = 99;
/// A script of an owner's sector has the whole fleet of a ship put in the order its jobs ask for (`fleets`).
pub(super) const FLEET_ORDER: u8 = 103;
/// The PC that chooses for all orders a new ship at a yard (`choices`).
pub(super) const CHOICE: u8 = 102;

/// The script of a ship of an owner's sector changed a table a mission script lent the ship (`lent`).
pub(super) const LENT: u8 = 101;
/// A module of an owner's sector has melted a wreck down (`melts`).
pub(super) const MELTED: u8 = 105;

/// A ship of an owner's sector picks something up, or its script gives a player money (`loot`).
pub(super) const LOOT: u8 = 106;

/// Somebody holds an empty zone of a sector that nobody owns (`empties`).
pub(super) const EMPTY: u8 = 104;

/// Who is aboard a ship or a station whose death is told next (`aboard`).
pub(super) const ABOARD: u8 = 107;

/// A script of an owner's sector gives somebody an experience (`skills`).
pub(super) const LESSON: u8 = 110;

/// A ship of an owner's sector looks for wrecks in one that is everybody's, and there are none (`salvage`).
pub(super) const SALVAGE: u8 = 111;

/// What a PC has of the ships of a sector that was handed over and is not open yet (`equal`).
pub(super) const EQUAL: u8 = 112;

/// A ship of a sector that is not open yet is put once more (`again`).
pub(super) const AGAIN: u8 = 113;

/// What a PC has of the ships of a sector that opened and goes on, and those that are put (`mend`).
pub(super) const MEND: u8 = 114;

/// What a ship of an owner's sector tows, has claimed or cuts up (`takers`).
pub(super) const TAKER: u8 = 115;

/// A ship of an owner's sector with a player aboard waits for another PC's sector (`borders`).
pub(super) const BORDER: u8 = 120;
/// How the ship a player flies in their own place flies (`flown`).
pub(super) const FLOWN: u8 = 117;
/// What a player's click names, and what of it is told (`clicks_wait`).
pub(super) const CLICK: u8 = 119;
/// A drone that a ship of an owner's sector has sent out (`launched`).
pub(super) const LAUNCHED: u8 = 122;
/// A wreck or a rock that X4 made out of a region in an owner's sector (`region_things`).
pub(super) const REGION: u8 = 123;
/// A few things of an owner's sector as they are now, in front of its turn (`quick`).
pub(super) const QUICK: u8 = 116;

/// A script of an owner's sector found a ship that is nobody's (`found`).
pub(super) const FOUND: u8 = 125;
/// Somebody in a suit comes aboard a ship or a station of an owner's sector (`taken_in`).
pub(super) const TAKEN_IN: u8 = 126;

/// How a ship of an owner's sector flies that is about to lay something out (`laid_out`).
pub(super) const LAYS: u8 = 100;

/// Orders a ship was given while those of its owner were on their way (`newer`).
pub(super) const NEWER: u8 = 127;

/// Octrees an owner has built in its sector (`octrees`).
pub(super) const OCTREES: u8 = 128;

/// Money goes into or out of the account a player's trader has while it trades (`purse`).
pub(super) const PURSE: u8 = 129;

/// Where a player on foot is in their own place (`afoot`).
pub(super) const AFOOT: u8 = 130;

/// A player's ship was promised a dock, or gave it back (`promised`).
pub(super) const PROMISED: u8 = 131;

/// A player's ship stands on another dock, or on none any longer (`landed`).
pub(super) const LANDED: u8 = 132;

/// Where a rock lay that was mined, just before its end (`mined`).
pub(super) const MINED: u8 = 133;

/// A zone in open space in which a player flies, made in their own place (`open_zones`).
pub(super) const ZONE: u8 = 134;

/// What the computer of the ship a player flies does in their own place (`computers`).
pub(super) const COMPUTER: u8 = 135;

/// The queues of some ships that belong to players, as they are on the PC that works them out (`order_lists`).
pub(super) const LISTS: u8 = 136;

/// What the ships of an owner's sector said to a building site that looks for one (`builders`).
pub(super) const BUILDER: u8 = 137;

/// How much a rock has left that a player mines by hand (`rock_ore`).
pub(super) const ORE: u8 = 138;

/// How far a player has the throttle open (`throttles`).
pub(super) const THROTTLE: u8 = 139;

/// X4 has just made a ship in a sector of this PC's (`newborn`).
pub(super) const NEW_SHIP: u8 = 140;

/// A player in a suit comes aboard a ship (`suit_home`).
pub(super) const SUIT_HOME: u8 = 142;

/// The undock key takes a player on foot aboard a docked ship (`key_aboard`).
pub(super) const KEY_ABOARD: u8 = 143;
/// Where the parts that turn stand on things a player looks at (`turned`).
pub(super) const TURNED: u8 = 145;

/// The mark on an abandoned ship by which a player claims it (`claim_marks`).
pub(super) const MARK: u8 = 146;

/// The rooms on a nav context of a ship or station go, for nobody is near any more (`rooms_go`).
pub(super) const ROOMS: u8 = 147;

/// A hit breaks something off the crystal on a rock (`chipped`).
pub(super) const CHIPPED: u8 = 148;

/// Enough of a player's ships have come to a coordination point, and they go on (`released`).
pub(super) const RELEASE: u8 = 149;

/// A player's ship explores a sector (`explored`),
pub(super) const EXPLORES: u8 = 150;
/// and cells of such a sector that are known.
pub(super) const CELLS: u8 = 151;

/// How many hold some rocks and wrecks of a sector that stands (`holders`).
pub(super) const HOLDERS: u8 = 152;

/// How much this PC's line carries up (`slow_lines`).
pub(super) const LINE: u8 = 153;

/// What became of the crystals on some rocks, or how long a sector's rare ones are not to follow each other (`crystals`).
pub(super) const CRYSTAL: u8 = 141;

/// What a save lacks of some objects of an owner's sector, or an owner's word that all of it is told (`saves`).
pub(super) const SAVED: u8 = 124;

/// This PC has told all it had to tell before a save (`settled`).
pub(super) const SETTLED: u8 = 108;

/// Records of this PC that go together, as a piece (`lots`).
pub(super) const LOT: u8 = 109;

/// What a record does with a ship that has become somebody else's since it was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OfWhom {
    /// It may end the ship, give it to somebody or take something from it. So it says whose the ship was, or asks whose it
    /// is, and is not done when it is another's by now (`hands`, `gives`).
    Asks,
    /// It takes something, too, but as one side of a deal: in X4 that stands whoever has the ship, and pays what it takes.
    Deals,
    /// It takes nothing: it gives something, or says how something is.
    Gives,
}

/// Who does the records of the kinds `first` to `last`.
pub(super) struct Door {
    /// The first kind.
    pub(super) first: u8,
    /// The last kind.
    pub(super) last: u8,
    /// What `go` makes has its runtime ID, order number and name code from the sectors' own lists, for the owner has
    /// made the same thing in its script; else from the lists all PCs share.
    pub(super) own_numbers: bool,
    /// Whether it asks whose a ship is.
    pub(super) of_whom: OfWhom,
    /// Do it in this PC's world: the slot that told it, the kind, the numbers.
    pub(super) go: fn(u32, u8, &Numbers),
}

/// Every door. Kinds 1 to 31: trades; 32 to 63: news to scripts outside; 64 and up: the sectors themselves.
pub(super) static DOORS: [Door; 82] = [
    Door {
        first: trade::KINDS[0],
        last: trade::KINDS[1],
        own_numbers: true,
        of_whom: OfWhom::Deals,
        go: trade::go,
    },
    Door { first: NEWS[0], last: NEWS[1], own_numbers: false, of_whom: OfWhom::Gives, go: news::go },
    Door {
        first: FIRST_NEWS[0],
        last: FIRST_NEWS[0],
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: news::go,
    },
    Door {
        first: FIRST_NEWS[1],
        last: FIRST_NEWS[1],
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: news::go,
    },
    Door { first: PULSE, last: PULSE, own_numbers: false, of_whom: OfWhom::Gives, go: pulse },
    Door {
        first: LAID_ASIDE[0],
        last: LAID_ASIDE[1],
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: laid_aside,
    },
    Door { first: DEATH, last: DEATH, own_numbers: false, of_whom: OfWhom::Asks, go: leave::die },
    Door { first: ABOARD, last: ABOARD, own_numbers: false, of_whom: OfWhom::Gives, go: aboard::hears },
    Door { first: PIECE, last: PIECE, own_numbers: false, of_whom: OfWhom::Gives, go: pieces::go },
    Door { first: TURN, last: ASK, own_numbers: false, of_whom: OfWhom::Gives, go: turns::record },
    Door { first: PEOPLE, last: BACK, own_numbers: false, of_whom: OfWhom::Gives, go: travel::record },
    Door { first: BUILT, last: BUILT, own_numbers: false, of_whom: OfWhom::Gives, go: built::go },
    Door { first: CLAIM, last: CLAIM, own_numbers: false, of_whom: OfWhom::Gives, go: claims::go },
    Door { first: LEADER, last: LEADER, own_numbers: false, of_whom: OfWhom::Asks, go: leaders::go },
    Door { first: BEGIN, last: BEGIN, own_numbers: false, of_whom: OfWhom::Asks, go: built::begins },
    Door {
        first: BACK_FROM_YARD,
        last: BACK_FROM_YARD,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: yards::takes_back,
    },
    Door { first: LEVEL, last: LEVEL, own_numbers: false, of_whom: OfWhom::Gives, go: yards::levels },
    Door { first: STORES, last: STORES, own_numbers: false, of_whom: OfWhom::Gives, go: stores::go },
    Door { first: WARES, last: WARES, own_numbers: false, of_whom: OfWhom::Gives, go: gives::hears },
    Door { first: GIVEN, last: GIVEN, own_numbers: false, of_whom: OfWhom::Asks, go: gives::go },
    Door { first: OVER, last: OVER, own_numbers: false, of_whom: OfWhom::Gives, go: gives::is_over },
    Door { first: KNOWN, last: KNOWN, own_numbers: false, of_whom: OfWhom::Gives, go: known::go },
    Door { first: EXPAND, last: EXPAND, own_numbers: false, of_whom: OfWhom::Gives, go: expands::go },
    Door { first: BERTH, last: BERTH, own_numbers: false, of_whom: OfWhom::Gives, go: berths::go },
    Door { first: JOB_SHIP, last: JOB_SHIP, own_numbers: false, of_whom: OfWhom::Gives, go: job_ships::go },
    Door { first: RELATION, last: RELATION, own_numbers: false, of_whom: OfWhom::Gives, go: relations::go },
    Door { first: WANTED, last: FLEET, own_numbers: false, of_whom: OfWhom::Gives, go: wanted::go },
    Door { first: NOTE, last: NOTE, own_numbers: false, of_whom: OfWhom::Gives, go: job_notes::go },
    Door { first: STANDING, last: STANDING, own_numbers: false, of_whom: OfWhom::Gives, go: standing::go },
    Door { first: POST, last: RADAR, own_numbers: false, of_whom: OfWhom::Gives, go: crews::go },
    Door { first: DOING, last: DOING, own_numbers: false, of_whom: OfWhom::Asks, go: doings::go },
    Door { first: CREW, last: CREW, own_numbers: false, of_whom: OfWhom::Gives, go: people::go },
    Door { first: DROPPED, last: DROPPED, own_numbers: false, of_whom: OfWhom::Asks, go: drops::go },
    Door { first: LENT, last: LENT, own_numbers: false, of_whom: OfWhom::Gives, go: lent::go },
    Door {
        first: FLEET_ORDER,
        last: FLEET_ORDER,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: fleets::go,
    },
    Door { first: CHOICE, last: CHOICE, own_numbers: false, of_whom: OfWhom::Gives, go: choices::go },
    Door { first: MELTED, last: MELTED, own_numbers: false, of_whom: OfWhom::Deals, go: melts::go },
    Door { first: EMPTY, last: EMPTY, own_numbers: false, of_whom: OfWhom::Gives, go: empties::go },
    Door { first: LOOT, last: LOOT, own_numbers: false, of_whom: OfWhom::Gives, go: loot::go },
    Door { first: LESSON, last: LESSON, own_numbers: false, of_whom: OfWhom::Gives, go: skills::go },
    Door { first: SETTLED, last: SETTLED, own_numbers: false, of_whom: OfWhom::Gives, go: settled::hears },
    Door { first: SALVAGE, last: SALVAGE, own_numbers: false, of_whom: OfWhom::Gives, go: salvage::go },
    Door { first: EQUAL, last: EQUAL, own_numbers: false, of_whom: OfWhom::Gives, go: equal::record },
    Door { first: AGAIN, last: AGAIN, own_numbers: false, of_whom: OfWhom::Gives, go: again::go },
    Door { first: MEND, last: MEND, own_numbers: false, of_whom: OfWhom::Gives, go: mend::record },
    Door { first: TAKER, last: TAKER, own_numbers: false, of_whom: OfWhom::Gives, go: takers::go },
    Door { first: BORDER, last: BORDER, own_numbers: false, of_whom: OfWhom::Gives, go: borders::go },
    Door { first: FLOWN, last: FLOWN, own_numbers: false, of_whom: OfWhom::Gives, go: flown::go },
    Door { first: SAVED, last: SAVED, own_numbers: false, of_whom: OfWhom::Gives, go: saves::record },
    Door { first: CLICK, last: CLICK, own_numbers: false, of_whom: OfWhom::Gives, go: clicks_wait::go },
    Door { first: QUICK, last: QUICK, own_numbers: false, of_whom: OfWhom::Gives, go: quick::go },
    Door { first: LAUNCHED, last: LAUNCHED, own_numbers: false, of_whom: OfWhom::Gives, go: launched::go },
    Door { first: REGION, last: REGION, own_numbers: false, of_whom: OfWhom::Gives, go: region_things::go },
    Door { first: TAKEN_IN, last: TAKEN_IN, own_numbers: false, of_whom: OfWhom::Gives, go: taken_in::go },
    Door { first: FOUND, last: FOUND, own_numbers: false, of_whom: OfWhom::Gives, go: found::go },
    Door { first: NEWER, last: NEWER, own_numbers: false, of_whom: OfWhom::Gives, go: newer::go },
    Door { first: LAYS, last: LAYS, own_numbers: false, of_whom: OfWhom::Gives, go: laid_out::go },
    Door { first: OCTREES, last: OCTREES, own_numbers: false, of_whom: OfWhom::Gives, go: octrees::record },
    Door { first: PURSE, last: PURSE, own_numbers: false, of_whom: OfWhom::Asks, go: purse::go },
    Door { first: AFOOT, last: AFOOT, own_numbers: false, of_whom: OfWhom::Gives, go: afoot::go },
    Door { first: PROMISED, last: PROMISED, own_numbers: false, of_whom: OfWhom::Gives, go: promised::go },
    Door { first: LANDED, last: LANDED, own_numbers: false, of_whom: OfWhom::Gives, go: landed::go },
    Door { first: MINED, last: MINED, own_numbers: false, of_whom: OfWhom::Gives, go: mined::go },
    Door { first: ZONE, last: ZONE, own_numbers: false, of_whom: OfWhom::Gives, go: open_zones::go },
    Door { first: COMPUTER, last: COMPUTER, own_numbers: false, of_whom: OfWhom::Gives, go: computers::go },
    Door { first: LISTS, last: LISTS, own_numbers: false, of_whom: OfWhom::Gives, go: order_lists::go },
    Door { first: BUILDER, last: BUILDER, own_numbers: false, of_whom: OfWhom::Gives, go: builders::record },
    Door { first: ORE, last: ORE, own_numbers: false, of_whom: OfWhom::Gives, go: rock_ore::go },
    Door { first: THROTTLE, last: THROTTLE, own_numbers: false, of_whom: OfWhom::Gives, go: throttles::go },
    Door { first: NEW_SHIP, last: NEW_SHIP, own_numbers: false, of_whom: OfWhom::Gives, go: newborn::go },
    Door { first: SUIT_HOME, last: SUIT_HOME, own_numbers: false, of_whom: OfWhom::Gives, go: suit_home::go },
    Door {
        first: KEY_ABOARD,
        last: KEY_ABOARD,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: key_aboard::go,
    },
    Door { first: TURNED, last: TURNED, own_numbers: false, of_whom: OfWhom::Gives, go: turned::record },
    Door { first: MARK, last: MARK, own_numbers: false, of_whom: OfWhom::Gives, go: super::claim_marks::go },
    Door { first: ROOMS, last: ROOMS, own_numbers: false, of_whom: OfWhom::Gives, go: super::rooms_go::go },
    Door { first: CRYSTAL, last: CRYSTAL, own_numbers: false, of_whom: OfWhom::Gives, go: crystals::go },
    Door {
        first: CHIPPED,
        last: CHIPPED,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::chipped::go,
    },
    Door {
        first: RELEASE,
        last: RELEASE,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::released::go,
    },
    Door {
        first: EXPLORES,
        last: EXPLORES,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::explored::explores,
    },
    Door {
        first: CELLS,
        last: CELLS,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::explored::cells,
    },
    Door {
        first: HOLDERS,
        last: HOLDERS,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::holders::go,
    },
    Door {
        first: LINE,
        last: LINE,
        own_numbers: false,
        of_whom: OfWhom::Gives,
        go: super::slow_lines::hears,
    },
];

/// One record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Record {
    /// What it is.
    pub(super) kind: u8,
    /// See `Numbers`.
    pub(super) numbers: Numbers,
}

impl Record {
    /// It is about a part of a turn (`parts`).
    const fn is_part(&self) -> bool {
        self.kind == TURN && self.numbers[pieces::PART] != 0
    }

    /// Write it into `out`; its bytes, None when they have no room.
    fn write(&self, out: &mut [u8]) -> Option<usize> {
        let [kind, which, ..] = out else {
            return None;
        };
        *kind = self.kind;
        *which = 0;
        for (i, _) in self.numbers.iter().enumerate().filter(|&(_, &number)| number != 0) {
            *which |= 1 << i;
        }
        let mut at = 2;
        for &number in self.numbers.iter().filter(|&&number| number != 0) {
            let mut left = number;
            while left != 0 {
                let more = u8::from(left > 0x7f) << 7;
                *out.get_mut(at)? = left as u8 & 0x7f | more;
                at += 1;
                left >>= 7;
            }
        }
        Some(at)
    }

    /// The record `bytes` begin with, and the bytes after it; None: there is none.
    fn read(bytes: &[u8]) -> Option<(Self, &[u8])> {
        let [kind, which, rest @ ..] = bytes else {
            return None;
        };
        let mut rest = rest;
        let mut numbers = [0; NUMBERS];
        for (_, number) in numbers.iter_mut().enumerate().filter(|&(i, _)| which & 1 << i != 0) {
            let mut shift = 0;
            loop {
                let (&byte, after) = rest.split_first()?;
                rest = after;
                let part = u64::from(byte & 0x7f);
                if shift > 63 || part << shift >> shift != part {
                    return None;
                }
                *number |= part << shift;
                shift += 7;
                if byte & 0x80 == 0 {
                    break;
                }
            }
        }
        Some((Self { kind: *kind, numbers }, rest))
    }
}

/// The records in a message; None when it is not whole.
pub(super) fn read(message: &[u8]) -> Option<impl Iterator<Item = Record> + '_> {
    let mut rest = match message {
        [] => message,
        [VERSION, rest @ ..] => rest,
        _ => return None,
    };
    let all = rest;
    while !rest.is_empty() {
        rest = Record::read(rest)?.1;
    }
    let mut rest = all;
    Some(core::iter::from_fn(move || {
        let (record, after) = Record::read(rest)?;
        rest = after;
        Some(record)
    }))
}

/// The records of this PC that are not done yet, on the frame thread.
pub(super) struct Queue {
    /// In a ring, with the step each was told in, as they go.
    kept: [Cell<(Record, u64)>; ROOM],
    /// The oldest.
    first: AtomicUsize,
    /// How many.
    count: AtomicUsize,
    /// How many of them, the oldest, have gone out in a message; the others wait for one.
    sent: AtomicUsize,
    /// How many of those the last message had.
    went: AtomicUsize,
    /// The one that could not go the last time a message came to it.
    stuck: Cell<Option<Record>>,
    /// It could not go the time before, either.
    is_stuck: Cell<bool>,
    /// Those of the ones that wait that go together.
    lots: lots::Lots,
    /// The last one that went is a part of news whose last part still waits.
    is_cut: Cell<bool>,
}

impl Queue {
    /// None.
    pub(super) const fn new() -> Self {
        const NOTHING: (Record, u64) = (Record { kind: 0, numbers: [0; NUMBERS] }, 0);
        Self {
            kept: [const { Cell::new(NOTHING) }; ROOM],
            first: AtomicUsize::new(0),
            count: AtomicUsize::new(0),
            sent: AtomicUsize::new(0),
            went: AtomicUsize::new(0),
            stuck: Cell::new(None),
            is_stuck: Cell::new(false),
            lots: lots::Lots::new(),
            is_cut: Cell::new(false),
        }
    }

    /// How many are not done.
    fn count(&self) -> usize {
        self.count.load(Relaxed)
    }

    /// How many wait for a message.
    fn waiting(&self) -> usize {
        self.count() - self.sent.load(Relaxed)
    }

    /// What goes next, a record or what names a lot, and the step it was told in, of a lot the oldest's.
    pub(super) fn next(&self) -> Option<(Record, u64)> {
        let (oldest, tick) = (self.waiting() > 0).then(|| self.at(self.sent.load(Relaxed)).get())?;
        Some((self.lots.first().filter(|lot| lot.ahead == 0).map_or(oldest, |lot| lot.name), tick))
    }

    /// A lot stands in the line, behind single ones or first.
    pub(super) fn has_lot(&self) -> bool {
        self.lots.first().is_some()
    }

    /// How many of them go one by one before the next lot.
    fn singles(&self) -> usize {
        self.lots.first().map_or_else(|| self.waiting(), |lot| lot.ahead)
    }

    /// The `index`-th, from the oldest on.
    fn at(&self, index: usize) -> &Cell<(Record, u64)> {
        &self.kept[(self.first.load(Relaxed) + index) % ROOM]
    }

    /// One that is not done has `number` among its numbers. Pieces do not count: they are about what was.
    pub(super) fn has(&self, number: u64) -> bool {
        (0..self.count()).any(|index| {
            let (record, _) = self.at(index).get();
            tells_things(record.kind) && record.numbers.contains(&number)
        })
    }

    /// One that is not done is of this `kind` and has `number` as its number `at`.
    pub(super) fn has_of(&self, kind: u8, at: usize, number: u64) -> bool {
        self.has_such(kind, |numbers| numbers[at] == number)
    }

    /// One that is not done is of this `kind`, and `is_it` says yes to its numbers.
    pub(super) fn has_such(&self, kind: u8, is_it: impl Fn(&Numbers) -> bool) -> bool {
        (0..self.count()).any(|index| {
            let (record, _) = self.at(index).get();
            record.kind == kind && is_it(&record.numbers)
        })
    }

    /// `hear` the numbers of all of this `kind` that are not done, the oldest first.
    pub(super) fn each_of(&self, kind: u8, mut hear: impl FnMut(&Numbers)) {
        for index in 0..self.count() {
            let (record, _) = self.at(index).get();
            if record.kind == kind {
                hear(&record.numbers);
            }
        }
    }

    /// How many parts of turns wait for a message.
    pub(super) fn parts(&self) -> u64 {
        (self.sent.load(Relaxed)..self.count()).filter(|&index| self.at(index).get().0.is_part()).count()
            as u64
    }

    /// How many that wait for a message name a piece: every PC keeps it till then.
    pub(super) fn pieces(&self) -> u64 {
        self.unsent().filter(|own| !pieces::names_none(own.kind, &own.numbers)).count() as u64
    }

    /// Those told up to step `tick` are done. One that waits may be older than one that went by it.
    pub(super) fn are_done_to(&self, tick: u64) -> bool {
        (0..self.count()).all(|index| self.at(index).get().1 > tick)
    }

    /// The step `record` of this PC's messages was told in, before it is `done`.
    pub(super) fn told_in(&self, record: &Record) -> Option<u64> {
        let (first, tick) = self.at(0).get();
        (self.sent.load(Relaxed) > 0 && first == *record).then_some(tick)
    }

    /// `record` of this PC's messages is done: they are done in the order they went. False: it is none of these.
    pub(super) fn done(&self, record: &Record) -> bool {
        let sent = self.sent.load(Relaxed);
        let is_mine = sent > 0 && self.at(0).get().0 == *record;
        if is_mine {
            self.first.store((self.first.load(Relaxed) + 1) % ROOM, Relaxed);
            self.sent.store(sent - 1, Relaxed);
            self.count.store(self.count() - 1, Relaxed);
        }
        is_mine
    }

    /// Those that wait for a message, the oldest first.
    pub(super) fn unsent(&self) -> impl Iterator<Item = Record> + '_ {
        (self.sent.load(Relaxed)..self.count()).map(|index| self.at(index).get().0)
    }

    /// The step the oldest of them was told in.
    pub(super) fn since(&self) -> Option<u64> {
        (self.waiting() > 0).then(|| self.at(self.sent.load(Relaxed)).get().1)
    }

    /// The last message was thrown away: no PC ever does what it had. The line goes on without it, or all behind it would wait
    /// for that for ever. How many records it had.
    pub(super) fn drop_last(&self) -> usize {
        let sent = self.sent.load(Relaxed);
        let many = self.went.swap(0, Relaxed).min(sent);
        for index in sent..self.count() {
            self.at(index - many).set(self.at(index).get());
        }
        self.sent.store(sent - many, Relaxed);
        self.count.store(self.count() - many, Relaxed);
        many
    }

    /// None any longer.
    fn clear(&self) {
        self.sent.store(0, Relaxed);
        self.went.store(0, Relaxed);
        self.count.store(0, Relaxed);
        self.stuck.set(None);
        self.is_stuck.set(false);
        self.lots.clear();
        self.is_cut.set(false);
    }

    /// The last one that went is a part of news whose last part still waits: nobody can say any longer what it is about.
    pub(super) fn is_cut(&self) -> bool {
        self.is_cut.get()
    }

    /// The oldest one that waits could not go, and not the time before, either. What goes by it does not change that, nor
    /// does a message so full of it that it never comes to the one that waits.
    pub(super) fn is_stuck(&self) -> bool {
        self.is_stuck.get()
    }

    /// The next that go by the one at `front` come to its place, and all before them move back, of the `among` records from
    /// there on; how many.
    fn bring_forward(
        &self,
        [front, among]: [usize; 2],
        look: &mut passing::Look,
        world: &impl passing::World,
    ) -> usize {
        let waits = |place: usize| (place < among).then(|| self.at(front + place).get().0);
        let Some((first, many)) = look.next(waits, world) else {
            return 0;
        };
        for to in front..front + many {
            let own = self.at(to + first).get();
            for place in (to..to + first).rev() {
                self.at(place + 1).set(self.at(place).get());
            }
            self.at(to).set(own);
        }
        many
    }

    /// Keep `record`, told in step `tick`. False: no room.
    pub(super) fn add(&self, record: Record, tick: u64) -> bool {
        let count = self.count();
        if count == ROOM {
            return false;
        }
        self.at(count).set((record, tick));
        self.count.store(count + 1, Relaxed);
        true
    }

    /// A message of the oldest records that wait, as many as `out` has room for, and once one may not go yet, of those that
    /// may go by it: its bytes, 0 when no record goes. For each record in it `told` hears the step it was told in.
    pub(super) fn message(
        &self,
        out: &mut [u8],
        world: &impl passing::World,
        may_go: impl Fn(&Record) -> bool,
        told: impl FnMut(&Record, u64),
    ) -> usize {
        self.message_of(u64::MAX, out, world, may_go, told)
    }

    /// The same of those told before step `until`.
    pub(super) fn message_of(
        &self,
        until: u64,
        out: &mut [u8],
        world: &impl passing::World,
        may_go: impl Fn(&Record) -> bool,
        mut told: impl FnMut(&Record, u64),
    ) -> usize {
        self.went.store(0, Relaxed);
        let Some((version, out)) = out.split_first_mut() else {
            return 0;
        };
        *version = VERSION;
        let before = self.sent.load(Relaxed);
        let (mut at, mut look, mut stuck) = (0, passing::Look::new(), None);
        // So many at the front have gone by the one that is stuck.
        let mut passed = 0;
        let mut has_lot = false;
        while self.waiting() > 0 {
            let sent = self.sent.load(Relaxed);
            if self.singles() == 0 {
                // One lot is work enough for a step.
                let goes = !has_lot && self.is_lot_before(until);
                let named = if goes { self.name_lot(&mut out[at..], &may_go, &mut told) } else { None };
                let Some(bytes) = named else {
                    break;
                };
                at += bytes;
                has_lot = true;
                continue;
            }
            if stuck.is_none() {
                stuck = Some(self.at(sent).get().0).filter(|oldest| !may_go(oldest));
            }
            if stuck.is_some() && passed == 0 {
                passed = self.bring_forward([sent, self.singles()], &mut look, world);
                if passed == 0 {
                    break;
                }
            }
            let (record, tick) = self.at(sent).get();
            if tick >= until {
                break;
            }
            let Some(bytes) = record.write(&mut out[at..]) else {
                break;
            };
            at += bytes;
            told(&record, tick);
            self.is_cut.set(record.kind == NEWS[0]);
            self.sent.store(sent + 1, Relaxed);
            self.lots.one_went();
            passed = passed.saturating_sub(1);
            if self.stuck.get() == Some(record) {
                self.stuck.set(None);
                self.is_stuck.set(false);
            }
        }
        if stuck.is_some() {
            self.is_stuck.set(self.stuck.get() == stuck);
            self.stuck.set(stuck);
        }
        self.went.store(self.sent.load(Relaxed) - before, Relaxed);
        if at == 0 { 0 } else { at + 1 }
    }

    /// All records of the first lot were told before step `until`.
    fn is_lot_before(&self, until: u64) -> bool {
        let sent = self.sent.load(Relaxed);
        let many = self.lots.first().map_or(0, |lot| lot.many);
        (sent..sent + many).all(|index| self.at(index).get().1 < until)
    }

    /// The lot at the front of the line goes, when every PC has its piece: the record that names it is in `out`, in so many
    /// bytes, and `told` hears the step each of its records was told in.
    fn name_lot(
        &self,
        out: &mut [u8],
        may_go: &impl Fn(&Record) -> bool,
        told: &mut impl FnMut(&Record, u64),
    ) -> Option<usize> {
        let lot = self.lots.first()?;
        let sent = self.sent.load(Relaxed);
        if !may_go(&lot.name) {
            self.is_stuck.set(self.stuck.get() == Some(lot.name));
            self.stuck.set(Some(lot.name));
            return None;
        }
        self.stuck.set(None);
        self.is_stuck.set(false);
        let bytes = lot.name.write(out)?;
        (sent..sent + lot.many).map(|index| self.at(index).get()).for_each(|(record, tick)| {
            told(&record, tick);
            self.is_cut.set(record.kind == NEWS[0]);
        });
        self.sent.store(sent + lot.many, Relaxed);
        self.lots.went();
        Some(bytes)
    }

    /// When at least `wait` wait behind the lots there are, the next of them become one (`lots::load`): `send` gets what
    /// writes them as a message has them, and returns the record that names the piece; None: it did not go, and they wait as before. One whose
    /// own piece is not `held` by every PC is in no lot, or all behind it would wait for that, too: those that may go by it
    /// come before it. How many go together.
    pub(super) fn gather(
        &self,
        wait: usize,
        world: &impl passing::World,
        held: impl Fn(&Record) -> bool,
        send: impl FnOnce(&dyn Fn(&mut [u8]) -> Option<usize>) -> Option<Record>,
    ) -> usize {
        let front = self.sent.load(Relaxed) + self.lots.records();
        let behind = self.count() - front;
        if wait == 0 || behind < wait || self.lots.is_full() {
            return 0;
        }
        let most = lots::load(wait);
        let record = |place: usize| self.at(front + place).get().0;
        // The first run that is worth it, and no further than one that waits for its piece.
        let mut ahead = 0;
        let many = loop {
            let many = self.run(front + ahead, most, &held);
            let next = ahead + many;
            if many >= lots::FEWEST {
                break many;
            }
            if next == behind {
                return 0;
            }
            if held(&record(next)) {
                ahead = next + 1;
                continue;
            }
            let (mut look, mut passed) = (passing::Look::new(), 0);
            while passed < most {
                match self.bring_forward([front + next + passed, behind - next - passed], &mut look, world) {
                    0 => break,
                    more => passed += more,
                }
            }
            match self.run(front + ahead, most, &held) {
                many if many >= lots::FEWEST => break many,
                _ => return 0,
            }
        };
        let first = front + ahead;
        let many = self.whole(first, many);
        let write = |out: &mut [u8]| {
            let (version, out) = out.split_first_mut()?;
            *version = VERSION;
            (first..first + many)
                .try_fold(0, |at, index| Some(at + self.at(index).get().0.write(out.get_mut(at..)?)?))
                .map(|bytes| bytes + 1)
        };
        let Some(name) = send(&write) else {
            return 0;
        };
        self.lots.add(lots::Lot { name, ahead, many });
        many
    }

    /// As many of these `many` from the `first`-th on as end with a whole piece of news: news that stands in two lots holds up
    /// what may go in front of it (`may_go_first`). All of them, when too few would be left.
    fn whole(&self, first: usize, many: usize) -> usize {
        let is_end = |many: &usize| self.at(first + many - 1).get().0.kind != NEWS[0];
        (lots::FEWEST..=many).rev().find(is_end).unwrap_or(many)
    }

    /// So many from the `index`-th on may go together, no more than `most` in weight and `lots::MOST` in number.
    fn run(&self, index: usize, most: usize, held: &impl Fn(&Record) -> bool) -> usize {
        let mut load = 0;
        (index..self.count())
            .take_while(|&index| {
                let record = self.at(index).get().0;
                load += lots::weight(record.kind).unwrap_or(most + 1);
                load <= most && held(&record)
            })
            .take(lots::MOST)
            .count()
    }
}

/// The numbers of a record of `kind` are the keys of what it is about, and it changes that.
const fn tells_things(kind: u8) -> bool {
    kind < PIECE && kind != PULSE && kind != NEWS[0] && kind != NEWS[1]
        || matches!(
            kind,
            BUILT
                | BEGIN
                | BACK_FROM_YARD
                | LEVEL
                | STORES
                | GIVEN
                | OVER
                | EXPAND
                | NOTE
                | STANDING
                | DOING
                | DROPPED
                | LOOT
                | ABOARD
                | PURSE
        )
}

/// This PC's.
static WAITING: Queue = Queue::new();
/// News that goes in front of those (`tell_first`).
static FIRST: Queue = Queue::new();
/// So many parts of it wait at most: what more there is goes behind the others, where many go in one step (`lots`).
const FIRST_MOST: usize = 6;
/// Pieces of news that went in front,
static WENT_FIRST: AtomicU64 = AtomicU64::new(0);
/// and those that could not, for something that waits is about the same, or too many were there.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// What kept those: the kind of the record in front (`passing::in_the_way`), or one of `FULL` and `CUT`.
static STAYED_BY: Kinds = Kinds::new();
/// See `STAYED_BY`: too many were there,
const FULL: u32 = 0x100;
/// a piece of news that goes one by one was not all gone, or somebody's names could not be said.
const CUT: u32 = 0x200;
/// Steps one of `FIRST` waited, at most.
static FIRST_WAITED: AtomicU64 = AtomicU64::new(0);

/// The slots somebody plays in, in the step whose messages are done: bit slot - 1.
static THERE: AtomicU32 = AtomicU32::new(0);

/// Records this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// The record that is done now, or was last: see `stamp`.
static STAMP: AtomicU64 = AtomicU64::new(0);
/// The bits of a stamp that say which one of its step it is.
const OF_A_STEP: u32 = 16;
/// Records done, of every slot: the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Records that could not be kept, or that nobody can do. More than 0 puts the game out of step (`lacks`).
static LOST: AtomicU64 = AtomicU64::new(0);
/// Those of them that were told on another thread than X4's MoveWorker: a fault in our own code, always 0.
static OFF_THREAD: AtomicU64 = AtomicU64::new(0);
/// The first record in whose step a part lost something (`leave::lost`), for the line that says why the game is out of
/// step: its kind, 0: there is none; its first number, mostly the key of what it changes; the step it was told in; the slot that told.
static LOST_WITH: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Steps a record waited for room in a message, at most.
static WAITED_MAX: AtomicU64 = AtomicU64::new(0);
/// Steps from an owner's pulse to its record, at most.
static DELAY_MAX: AtomicU64 = AtomicU64::new(0);

/// The owner, on the frame thread, while its sector's work runs: every PC does this, in the step this PC's next input
/// message belongs to. Not while `leave::is_as_is`: what runs then runs on every PC. False: it could not be kept, and
/// the game is out of step. A step begins on X4's main thread (`perf::step_begin`): nothing can be told there.
pub(crate) fn tell(kind: u8, numbers: &Numbers) -> bool {
    tell_in(&WAITING, kind, numbers)
}

/// The same for the parts of news that `may_go_first`: every PC does it about as soon as a player's own input, and what is
/// told after it still comes after it.
pub(super) fn tell_first(kind: u8, numbers: &Numbers) -> bool {
    tell_in(&FIRST, kind, numbers)
}

/// News of `count` words for those `also` names may go in front of all that waits here (`passing`).
pub(super) fn may_go_first(
    count: usize,
    word: impl Fn(usize) -> Option<u32>,
    also: impl Iterator<Item = u64>,
) -> bool {
    let by = if FIRST.waiting() + news::parts_of(count) > FIRST_MOST {
        Some(FULL)
    } else if WAITING.is_cut() {
        Some(CUT)
    } else {
        let by = passing::in_the_way(count, word, also, WAITING.unsent(), &passing::X4s);
        by.map(|kind| if kind == 0 { CUT } else { kind.into() })
    };
    if let Some(by) = by {
        STAYED_BY.add(by);
    }
    if by.is_none() { &WENT_FIRST } else { &STAYED }.fetch_add(1, Relaxed);
    by.is_none()
}

/// News that begins with `code` waits here in its place, or news nobody can say it of.
pub(super) fn has_news(code: u32) -> bool {
    WAITING.is_cut() || passing::has_news(WAITING.unsent(), code)
}

/// See `tell`: it waits in `line`.
fn tell_in(line: &Queue, kind: u8, numbers: &Numbers) -> bool {
    if tells_things(kind) {
        leave::count_after(numbers);
    }
    let is_here = gate::on_frame_thread();
    OFF_THREAD.fetch_add((!is_here).into(), Relaxed);
    let kept = is_here && door(kind).is_some() && line.add(Record { kind, numbers: *numbers }, gate::tick());
    let counter = if kept { &TOLD } else { &LOST };
    counter.fetch_add(1, Relaxed);
    kept
}

/// Nothing waits any longer: another session begins.
pub(super) fn forget() {
    WAITING.clear();
    FIRST.clear();
    STAMP.store(0, Relaxed);
    lots::forget();
    LOST.store(0, Relaxed);
    OFF_THREAD.store(0, Relaxed);
    LOST_WITH[0].store(0, Relaxed);
}

/// When this is among the records all PCs do: the step, and below it how many of the records of its gap are done or begun.
/// What is told now knows all up to that one, and none behind it: whether a PC tells before the records of a gap are done
/// or behind them does not matter. What X4 does by itself in a step comes before all records of the gap behind it.
pub(super) fn stamp() -> u64 {
    STAMP.load(Relaxed).max(gate::tick() << OF_A_STEP)
}

/// How many of them.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// This PC's last message was thrown away.
fn refused() {
    let many = WAITING.drop_last() + FIRST.drop_last();
    LOST.fetch_add(many.max(1) as u64, Relaxed);
}

/// Something was lost with `record`, which `slot` told. The first one counts.
fn lost_with(slot: u32, record: &Record) {
    if LOST_WITH[0].load(Relaxed) == 0 {
        let own = [u64::from(record.kind), record.numbers[0], record.numbers[NUMBERS - 1], u64::from(slot)];
        LOST_WITH.iter().zip(own).for_each(|(place, own)| place.store(own, Relaxed));
    }
}

/// See `LOST_WITH`.
pub(super) fn first_lost(which: usize) -> Option<u64> {
    LOST_WITH.get(which).map(|own| own.load(Relaxed))
}

/// The lowest slot somebody plays in, in the step whose messages are done: the same on every PC. 0: none yet.
pub(super) fn first_there() -> u32 {
    match THERE.load(Relaxed) {
        0 => 0,
        there => there.trailing_zeros() + 1,
    }
}

/// How many more can be told now.
pub(super) fn free() -> usize {
    ROOM - WAITING.count()
}

/// A record of this PC of that `kind` waits for a message, and its first number is `key`.
pub(super) fn waits_here(kind: u8, key: u64) -> bool {
    WAITING.unsent().any(|own| own.kind == kind && own.numbers[0] == key)
}

/// A record of this PC that is on its way, or waits for a message, is about the object with the key `key`.
pub(super) fn are_about(key: u64) -> bool {
    WAITING.has(key)
}

/// `hear` what this PC told in records of this `kind` that nobody has done yet, the oldest first.
pub(super) fn each_told(kind: u8, hear: impl FnMut(&Numbers)) {
    WAITING.each_of(kind, hear);
}

/// This PC told how the ship with the key `ship` is to be put anew (`again`), and it is not done. `are_about` does not say
/// so: a piece is about what was.
pub(super) fn is_put_anew(ship: u64) -> bool {
    WAITING.has_of(AGAIN, pieces::KEY, ship)
}

/// This PC told that a yard is to take the ship with the key `ship` apart, and it is not done.
pub(super) fn is_taken_apart(ship: u64) -> bool {
    WAITING.has_such(GIVEN, |numbers| gives::takes_apart(numbers, ship))
}

/// How many parts of this PC's turns wait for a message.
pub(super) fn parts_waiting() -> u64 {
    WAITING.parts()
}

/// What stands in no line, for a player is not to wait for it: the dock one of their ships was promised, or that it has landed
/// or started, and what this PC found in a sector another one hands over (`equal`). The next record of these; what to call when a
/// message has it, and with which number.
fn at_once() -> Option<(Record, fn(usize, u64), usize)> {
    let of = |kind, went: fn(usize, u64)| move |(at, numbers)| (Record { kind, numbers }, went, at);
    let landed = || landed::due().map(of(LANDED, landed::went));
    let found = || equal::due().map(of(EQUAL, equal::went));
    promised::due().map(of(PROMISED, promised::went)).or_else(landed).or_else(found)
}

/// Steps in which something else left the message to a record of this PC (`one_is_ready`).
static LEFT_TO_US: AtomicU64 = AtomicU64::new(0);

/// A record of this PC may go now. What a PC tells beside its sectors, and may tell later just as well, leaves it the step
/// (`players::slots::ship_fittings`): beside a part of that a message has hardly room for one record.
pub(crate) fn one_is_ready() -> bool {
    let is_ready = |(next, _): (Record, u64)| pieces::is_held(next.kind, &next.numbers);
    at_once().is_some() || FIRST.next().is_some() || WAITING.next().is_some_and(is_ready)
}

/// It did.
pub(crate) fn count_left() {
    LEFT_TO_US.fetch_add(1, Relaxed);
}

/// The part of the row `PERF_LATEST`.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_rec_left_us", LEFT_TO_US.load(Relaxed));
}

/// The bytes of step `tick`'s message the player's hits, which go in it first, leave free for the next record: 0 unless it
/// has waited too long and may go now.
pub(crate) fn room_wanted(tick: u64) -> usize {
    // The section's kind and length, and the version.
    let around = 3;
    // What is told of a player's ship at once had no room in the message before.
    if let Some((own, ..)) = at_once() {
        return around + own.write(&mut [0; LONGEST]).unwrap_or(0);
    }
    let first = FIRST.next();
    let is_first = first.is_some();
    let next = first.or_else(|| WAITING.next().filter(|(next, _)| pieces::is_held(next.kind, &next.numbers)));
    let Some((next, told)) = next else {
        return 0;
    };
    let bytes = next.write(&mut [0; LONGEST]).unwrap_or(0);
    let steps = tick.saturating_sub(told);
    if lots::is_too_long(steps, is_first || WAITING.has_lot()) { around + bytes } else { 0 }
}

/// Every record this PC told up to step `tick` is done.
pub(super) fn are_done_to(tick: u64) -> bool {
    WAITING.are_done_to(tick) && FIRST.are_done_to(tick)
}

/// Who does the records of `kind`.
fn door(kind: u8) -> Option<&'static Door> {
    DOORS.iter().find(|door| (door.first..=door.last).contains(&kind))
}

/// A message of two lines, as `Queue::message`: of the `first` in its first `share` bytes, behind them of the `others`, but
/// nothing that was told when something of the `first` was that still waits: what is told later is done later.
pub(super) fn message_of_two(
    [first, others]: [&Queue; 2],
    out: &mut [u8],
    share: usize,
    world: &impl passing::World,
    may_go: impl Fn(&Record) -> bool,
    mut told: impl FnMut(&Record, u64),
) -> usize {
    let front = first.message(&mut out[..share], world, |_| true, &mut told);
    // The others' version comes to stand on the last byte of these.
    let at = front.saturating_sub(1);
    let last = out.get(at).copied();
    let until = first.since().unwrap_or(u64::MAX);
    let behind = others.message_of(until, &mut out[at..], world, may_go, told);
    if let Some(last) = last.filter(|_| front > 0) {
        out[at] = last;
    }
    if behind > 0 { at + behind } else { front }
}

/// The bytes of `room` that are for `FIRST` while others wait, too (`is_shared`): half of them, or where a half may be too
/// little for one record all of them in every second step.
pub(super) const fn first_has(room: usize, is_shared: bool, tick: u64) -> usize {
    if !is_shared {
        room
    } else if room >= 2 * LONGEST {
        room / 2
    } else if tick.is_multiple_of(2) {
        room
    } else {
        0
    }
}

/// This PC's message for its next input, as hexadecimal text into `out`; its letters, 0: nothing to tell.
fn message(tick: u64, out: &mut [u8]) -> usize {
    let mut calls = every_step::TELLS.begin();
    if tick.is_multiple_of(PULSE_EVERY) && super::owns_some() {
        tell(PULSE, &[tick, super::plan_sum(), 0, 0, 0, 0, 0, 0]);
    }
    calls.next();
    launched::tell(tick); // in front of all that may name one of them
    calls.next();
    region_things::tell(tick); // as well
    calls.next();
    super::leave::tell_aside();
    super::with_a_drone::by_test(gate::tick());
    super::dies_docked::shoots();
    calls.next();
    super::known::tell_finds();
    super::standing::tell_named();
    calls.next();
    takers::look();
    calls.next();
    pieces::tell(tick);
    calls.next();
    again::write(tick);
    calls.next();
    mend::write(tick);
    calls.next();
    quick::write(tick);
    calls.next();
    truths::write();
    calls.next();
    promised::look(tick);
    calls.next();
    landed::look(tick);
    calls.next();
    nearby::look(tick);
    calls.next();
    let mut bytes = [0u8; 240];
    let room = bytes.len().min(out.len() / 2);
    let load = parts::Load::new(parts::now());
    let is_held = |record: &Record| pieces::is_held(record.kind, &record.numbers);
    let may_go = |record: &Record| is_held(record) && load.takes(record.kind, &record.numbers);
    // What is, and not what happened, stands in no line: the ship a player flies, or in the steps between a player on foot.
    let afoot = || afoot::due(tick).map(|numbers| Record { kind: AFOOT, numbers });
    let flown = flown::due(tick).map(|numbers| Record { kind: FLOWN, numbers }).or_else(afoot);
    let waits_long =
        |own: &Record| if own.kind == FLOWN { flown::waits_long(tick) } else { afoot::waits_long(tick) };
    let kept = [flown.filter(waits_long), at_once().map(|(own, ..)| own)].into_iter().flatten();
    let kept: usize = kept.filter_map(|own| own.write(&mut [0; LONGEST])).sum();
    let left = room - Some(kept).filter(|bytes| bytes + 1 < room).unwrap_or(0);
    let from = os::performance_counter();
    let share = first_has(left, WAITING.waiting() > 0, tick);
    let mut length = message_of_two(
        [&FIRST, &WAITING],
        &mut bytes[..left],
        share,
        &passing::X4s,
        may_go,
        |record, told| {
            let steps = tick.saturating_sub(told);
            if FIRST_NEWS.contains(&record.kind) {
                FIRST_WAITED.fetch_max(steps, Relaxed);
            }
            WAITED_MAX.fetch_max(steps, Relaxed);
            passing::count_wait(record.kind, steps);
        },
    );
    lots::count_sent(WAITING.gather(lots::size(), &passing::X4s, is_held, |write| {
        Some(Record { kind: LOT, numbers: pieces::send_lot(tick, write)? })
    }));
    passing::count_time(pieces::us_since(from));
    pieces::count_behind(WAITING.pieces());
    pieces::count_shut(WAITING.is_stuck());
    while let Some((own, went, ship)) = at_once() {
        let at = length.max(1);
        let Some(more) = own.write(&mut bytes[at.min(room)..room]) else {
            break;
        };
        went(ship, tick);
        TOLD.fetch_add(1, Relaxed);
        length = at + more;
    }
    if let Some(own) = flown {
        let at = length.max(1);
        if let Some(more) = own.write(&mut bytes[at.min(room)..room]) {
            let went = if own.kind == FLOWN { flown::went } else { afoot::went };
            went(&own.numbers, tick);
            TOLD.fetch_add(1, Relaxed);
            length = at + more;
        }
    }
    for (list, kind) in LAID_ASIDE.into_iter().enumerate() {
        while let Some(own) = numbers::to_tell(list, tick.is_multiple_of(FEW_EVERY)) {
            let at = length.max(1);
            let Some(more) = Record { kind, numbers: own }.write(&mut bytes[at.min(room)..room]) else {
                break;
            };
            numbers::told(list, &own);
            TOLD.fetch_add(1, Relaxed);
            length = at + more;
        }
    }
    if let Some((kind, numbers, ship)) = nearby::due() {
        let at = length.max(1);
        if let Some(more) = (Record { kind, numbers }).write(&mut bytes[at.min(room)..room]) {
            nearby::went(kind, ship, tick);
            TOLD.fetch_add(1, Relaxed);
            length = at + more;
        }
    }
    for (to, byte) in out.chunks_exact_mut(2).zip(&bytes[..length]) {
        let digit = |half: u8| b"0123456789abcdef"[usize::from(half & 15)];
        to.copy_from_slice(&[digit(byte >> 4), digit(*byte)]);
    }
    calls.next();
    length * 2
}

/// The bytes of the hexadecimal `text` in `out`; None when it is none, or too long.
pub(super) fn bytes_of<'a>(text: &[u8], out: &'a mut [u8]) -> Option<&'a [u8]> {
    let digit = |letter: u8| char::from(letter).to_digit(16).map(|digit| digit as u8);
    let out = out.get_mut(..text.len() / 2).filter(|_| text.len().is_multiple_of(2))?;
    for (to, pair) in out.iter_mut().zip(text.chunks_exact(2)) {
        *to = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

/// Every PC, between two steps: do what the slots' messages in `text` (hexadecimal, a comma between two slots) say. The
/// records done; None when a message is not whole or names a kind nobody does: then none is done, on any PC, and it is lost.
fn go(text: &[u8]) -> Option<u64> {
    let block = tls::x4_block();
    if !gate::on_frame_thread() || block.is_null() {
        return None;
    }
    let messages = || text.split(|&letter| letter == b',').zip(1u32..);
    let mut bytes = [0u8; 240];
    for (message, _) in messages() {
        if !read(bytes_of(message, &mut bytes)?)?
            .all(|record| record.kind == LOT || door(record.kind).is_some())
        {
            return None;
        }
    }
    THERE.store(super::there(messages().count() as u32), Relaxed);
    super::missed::note(); // a ship that is flown on asks for the pass that was before this
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    let mut done = 0;
    let own = view_points::local_slot_now();
    // Do what this record of `slot` says.
    let go = |slot: u32, record: &Record, done: &mut u64| {
        let Some(door) = door(record.kind) else {
            LOST.fetch_add(1, Relaxed); // only in a lot: what a message has was looked at before
            return;
        };
        let seed = lockstep::seed(DOMAIN, gate::tick(), u64::from(slot), *done, 0, 0);
        word.store_plain::<u64>(seed);
        local::carry(door.own_numbers);
        if door.of_whom == OfWhom::Asks {
            hands::one_comes();
        }
        let lost = leave::lost();
        STAMP.store(stamp() + 1, Relaxed);
        super::kinds::timed(record.kind, || (door.go)(slot, record.kind, &record.numbers));
        if leave::lost() > lost {
            lost_with(slot, record);
        }
        if slot == own {
            let told = FIRST.told_in(record).or_else(|| WAITING.told_in(record));
            if let Some(told) = told.filter(|_| record.kind != PULSE) {
                super::delays::of_record(record.kind, told);
            }
            if !FIRST.done(record) {
                WAITING.done(record);
            }
        } else if tells_things(record.kind) {
            leave::count_race(&record.numbers);
        }
        *done += 1;
    };
    leave::as_is(true);
    local::records(true);
    guard::finally(
        || {
            // First the ships that were told before and may go in now.
            for (slot, record) in super::meanwhile::due() {
                go(slot, &record, &mut done);
            }
            for (message, slot) in messages() {
                let Some(records) = bytes_of(message, &mut bytes).and_then(read) else {
                    return;
                };
                for record in records {
                    if record.kind != LOT {
                        go(slot, &record, &mut done);
                        continue;
                    }
                    let mut lot = [0u8; lots::BYTES];
                    let Some(records) = lot_of(slot, &record.numbers, &mut lot).and_then(read) else {
                        LOST.fetch_add(1, Relaxed);
                        continue;
                    };
                    records.for_each(|record| go(slot, &record, &mut done));
                    lots::count_done();
                }
            }
        },
        || {
            local::carry(false);
            local::records(false);
            leave::as_is(false);
            word.store_plain::<u64>(before);
        },
    );
    DONE.fetch_add(done, Relaxed);
    Some(done)
}

/// The lot of `slot` that these numbers name, in `out`; None: it did not come, or is longer than any.
fn lot_of<'a>(slot: u32, numbers: &Numbers, out: &'a mut [u8]) -> Option<&'a [u8]> {
    let lot = pieces::fetch(slot, numbers)?;
    let out = out.get_mut(..lot.len())?;
    out.copy_from_slice(lot);
    Some(out)
}

/// The pulse is back: note how long it was on its way. With an owner of another plan than ours the game is out of step.
fn pulse(_: u32, _: u8, numbers: &Numbers) {
    if numbers[1] != super::plan_sum() {
        LOST.fetch_add(1, Relaxed);
    }
    DELAY_MAX.fetch_max(gate::tick().saturating_sub(numbers[0]), Relaxed);
}

/// Slot `slot` has laid these shared numbers aside.
fn laid_aside(slot: u32, kind: u8, numbers: &Numbers) {
    numbers::heard(usize::from(kind - LAID_ASIDE[0]), slot, THERE.load(Relaxed) as u8, numbers);
}

/// What C asks (session/own_snap/own_snap.h, ops 14 and 15).
mod to_c {
    use x4::c::{slice, slice_mut};

    use super::super::clock::{Part, count};

    x4::c_api_function! { [] x4sown records_message(tick: u64, out: *mut u8, capacity: usize) -> usize =
    count(Part::Tell, || super::message(tick, slice_mut(out, capacity))) }
    x4::c_api_function! { [] x4sown records_go(text: *const u8, length: usize) -> i64 =
    count(Part::Records, || super::go(slice(text, length))).map_or_else(
        || {
            super::LOST.fetch_add(1, super::Relaxed);
            -1
        },
        |done| done as i64,
    ) }
    x4::c_api_function! { [] x4sown records_refused() = super::refused() }
    x4::c_api_function! { [] x4sown records_lost() -> u64 = super::lost() }
    x4::c_api_function! { [] x4sown records_room(tick: u64) -> usize = super::room_wanted(tick) }
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_rec_off_thread", OFF_THREAD.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row, each PC's own: news that went in front of all that waited, news that could not, and
/// the most steps the former waited for a message.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_nf_went", WENT_FIRST.load(Relaxed));
    row.u64("sown_nf_stayed", STAYED.load(Relaxed));
    row.u64("sown_nf_waited", FIRST_WAITED.load(Relaxed));
    STAYED_BY.show(row, "sown_nf_by");
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rec_told", TOLD.load(Relaxed));
    row.u64("sown_rec_done", DONE.load(Relaxed));
    row.u64("sown_rec_lost", LOST.load(Relaxed));
    row.u64("sown_rec_left", (WAITING.waiting() + FIRST.waiting()) as u64);
    row.u64("sown_rec_waited", WAITED_MAX.load(Relaxed));
    row.u64("sown_rec_delay", DELAY_MAX.load(Relaxed));
    lots::fields(row);
}
