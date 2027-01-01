//! What a script of an owned sector does to somebody by one of X4's own actions, and every PC must do: a station's
//! manager sells what is in its way, a supply ship opens its shop, a commander gives a part of the fleet another task.
//! The script runs on the owner's PC alone, so there alone the station sold that, and a trader every PC works out found
//! it on one PC and not on the next; a ship that builds came to its site, and the station grew there alone.
//! There is one door for all such actions, and a table (`ACTS`) says what stands in each. X4 leaves the action out. The
//! owner works out what its places hold, as X4 would, and tells it (`records`): an object by its key, a ware or a role
//! by its name, a number as it is. In the step of the record every PC, the owner too, runs X4's own whole action, with
//! these values in the places of the script's expressions.
//! What a ship lays out goes the same way (`laid_out`), and so do a station's module a ship has hacked and a ship with
//! another owner: a scout that turned pirate was one on its owner's PC alone, a friend to all others. A drone that
//! collected something gave it to the pilot of its ship there alone, and a ship repaired at a player's yard paid there
//! alone: what is put into somebody's pockets or taken out of them, and money from one account to another.
//! So does what an engineer or a yard makes whole again: a turn tells how much hull and shield a thing has, but not that a
//! wreck is none any longer. A station's turret or shield that was shot to pieces and repaired worked on its owner's PC and
//! stayed a wreck on all others (MEASURED in ten games of 0479b and 0480: 20 such things, one of them for 3,500 steps to the
//! end; the scripts of one PC make 5 to 75 things whole in a game).
//! And so does the lock box a player's scout opens out of sight. On its owner's PC alone X4 opened it at once; on the others
//! its locks died by record, and a lock box that has lost its locks opens by itself a second later: with other things in it,
//! under other keys (READING of 0x84dbb0 and 0x84c4c0). Locks that are shot off need nothing: that is a death like any other.
//! In its next line that scout looks once for what fell out, and goes home when there is nothing: so its script rests first,
//! as `salvage` has one do it. A script can not rest at an action that is no wait of its own: X4 asks the action a script
//! rests at what to do when somebody comes near, and only a wait has an answer (READING of 0x106d250).
//! So does the drone with which a ship calls for help: its script does nothing with it but hide a player's own. Who attacks
//! goes with it, and when that one is known to this PC alone, or gone, the drone goes out all the same. (Not covered: a
//! player sees the drone of a ship of their own on the radar, for the script has none yet when it hides it.)
//! Any other action here fits a script that does not look in its next lines whether it has worked: that comes later. A
//! list of wares is told ware by ware. Whom a crate belongs to is told, too, but X4 does that at once (`reserved`). What
//! only this PC has, X4 does at once. A thing made under an owner keeps a number of each PC's own, but every PC has it when
//! a turn has told it (`leave::key_told`): it is no such stranger.
//! X4 may say no to a builder that is tied to another site, or to a group's task. So right after the action every PC looks
//! whether it is so now: `sown_do_not` counts where it is not, and `sown_do_so`, made of what is there, is the same on every PC.
//! A part of a fleet that is to guard a gate gets three such actions one after the other: the sector, the place in it, the
//! task. The task alone was told once, and on all other PCs that part had to guard nothing. The place is that of an object
//! every PC has, so that one is told, and X4 works the place out; one made of numbers no script of X4 gives.
//! What X4 makes out of a region, a rock or a wreck, it takes away again as soon as nobody holds it and no player is near
//! enough to see it. X4 counts who does, and a script holds what it has set out for (`HOLD`). The rock a miner of an owned
//! sector had made is on its owner's PC alone, and so is that count. But a wreck every PC has was held on one of them and
//! taken away on the others (READING). So that is told as well; in a sector of its own the owner has X4 do it at once, for a
//! wreck beside a player would be gone before the record. What a script gives back while we end it counts on no PC, as a
//! rope does (`tows`): the same script may stand elsewhere on each.
//! A ship that goes for somebody raises its alarm, and ends it afterwards; so does a station. Whether there is one a story asks
//! that every PC runs: it puts the people aboard where a player comes near, and nobody strolls about during an alarm. So five
//! people of a carrier were there on its owner's PC alone, and so were the numbers of their scripts (MEASURED, hl99-near: asked
//! in step 1,077, apart from 1,109 on). Each fight says it anew, and X4 does nothing when it is so already: then nothing
//! is told, unless a word about an alarm is still on its way.
//! A place where a station is taken down gets the station's wares. X4's drones carry some of them over, deals that are told
//! (`trade`); what is left the script of the place puts there by add_cargo, and then has the building begin. That script
//! runs on the owner's PC alone, and nobody told the others: the place had the wares there and nothing on all other PCs.
//! (MEASURED, hulls45-down: place b0a0b in the renewal of 811, the one unlike of 1,675. READING: that it was this action.) So it
//! is told as well, before the word that the building begins, and noted as wares a record moves (`trade::holds`).
//! `sown_do_cargo` counts these, ware by ware, the same on every PC. X4's remove_cargo, with which a ship that trades for
//! itself throws away what nobody buys, stays the owner's: what a ship holds is told when it leaves.
//! So is the end of the computer that trades for a player: X4 lets no ship start that has one (`trade_computer`).
//! A ship that is somebody else's by the step of the record keeps its owner and what it carries (`hands`).
//! Not covered: `organise_job_ship_subordinates`, whose script goes on with its result. When a sector gets another owner while its scout rests, the order begins anew there: an opened box stands for
//! some minutes, and opening it again gives nothing twice.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::assignment_table::proposed as roles;
use x4::data::{component, faction_tree_node, npc_roles, script_node, value, value_list, ware_tree_node};
use x4::{Address, Row, gate, guard, image, lockstep, registry};

use super::commands::{Runs, tells};
use super::events::count;
use super::gives::seen;
use super::hands::{self, Takes};
use super::lacks::{self, CHANGES, Did, STEP};
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::values::{self, Fresh, Maker, VALUE};
use super::{
    Decides, berths, built, crews, decides, drops, laid_out, leaders, leave, local, order_lists, pilot,
    region_things, reserved, salvage, stores, trade, trade_computer, undone,
};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng;
use crate::players::factions::faction_present;

/// X4's action: the action, the script's state, its frame.
pub(super) type ActFn = extern "C" fn(Address, usize, usize);

/// Where the entries stand, in the order of `on_act`'s number.
const SITES: [Site; 22] = [
    Site::TradeWare,
    Site::Offers,
    Site::GroupRole,
    Site::GroupOver,
    Site::Reinstate,
    Site::Builder,
    Site::NoBuilder,
    Site::LayOut,
    Site::Hack,
    Site::Owner,
    Site::Pockets,
    Site::Money,
    Site::Cover,
    Site::Restore,
    Site::LockBox,
    Site::Distress,
    Site::GuardPlace,
    Site::GuardSector,
    Site::Stays,
    Site::Alarm,
    Site::Cargo,
    Site::Ends,
];
/// Where an action says for whom it is.
const WHO: usize = 0x28;
/// Places of an action beside that one, at most.
const PLACES: usize = 4;
/// Which of them is none of X4's when it takes something: whose the ship was.
const FROM: usize = PLACES - 1;
/// Bytes of the largest action.
const BYTES: usize = 0x118;
/// Wares one action names, at most.
const WARES: usize = 32;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Bits of a number of the record for one kind.
const KIND_BITS: usize = 8;
/// The random word's domain of `SUM`, "X4LDOING".
const DOMAIN: u64 = 0x5834_4c44_4f49_4e47;

/// One place of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// An expression of the script's, here in the action.
    Asked(usize),
    /// A yes or no that stands in the action itself.
    Fixed(usize),
}

/// One action.
pub(super) struct Act {
    /// X4's number of it.
    pub(super) number: u32,
    /// Its places beside `WHO`.
    pub(super) places: &'static [Place],
    /// What it takes from the ship it is for; None: nothing, it gives something or says how something is. One that takes has
    /// at most `FROM` places: whose the ship was stands behind them (`hands`).
    pub(super) takes: Option<Takes>,
}

/// All actions that go through this door.
pub(super) static ACTS: [Act; 29] = [
    // assign_construction_vessel, for the ship: the module of the building site
    Act { number: ASSIGN, places: &[Place::Asked(0x38)], takes: None },
    // deploy_construction_vessel, the same
    Act { number: DEPLOY, places: &[Place::Asked(0x38)], takes: None },
    // disengage_construction_vessel, for the ship or the module
    Act { number: DISENGAGE, places: &[], takes: None },
    // add_tradeware: the ware or wares, to sell, to buy, for some buyers only
    Act {
        number: 0x6a2,
        places: &[Place::Asked(0x38), Place::Asked(0x48), Place::Asked(0x58), Place::Asked(0x68)],
        takes: None,
    },
    // remove_tradeware
    Act { number: 0x83a, places: &[Place::Asked(0x38)], takes: None },
    // set_tradeoffers_enabled
    Act { number: 0x93f, places: &[Place::Fixed(0x38)], takes: None },
    // set_subordinate_group_assignment, for one of the group: the leader, the role, the group
    Act {
        number: GROUP_TASK,
        places: &[Place::Asked(0x38), Place::Asked(0x48), Place::Asked(0x58)],
        takes: None,
    },
    // set_subordinate_group_protected_position, for the leader: the group, the object to guard, the sector it is in
    Act {
        number: GUARD_PLACE,
        places: &[Place::Asked(0x38), Place::Asked(0x90), Place::Asked(0xa0)],
        takes: None,
    },
    // set_subordinate_group_protected_sector, for the leader: the group, the sector
    Act { number: GUARD_SECTOR, places: &[Place::Asked(0x38), Place::Asked(0x48)], takes: None },
    // release_detached_subordinate_group, for the leader: the group
    Act { number: 0x80a, places: &[Place::Asked(0x38)], takes: None },
    // reinstate_fleet_ship: whether a ship is named, not its unit
    Act { number: 0x805, places: &[Place::Fixed(0x38)], takes: None },
    // launch_lasertower, for the ship: which kind, how good a one, for how long
    Act { number: 0x7cb, places: LAID_OUT, takes: Some(Takes::Out) },
    // launch_mine, the same,
    Act { number: 0x7cc, places: LAID_OUT, takes: Some(Takes::Out) },
    // launch_navbeacon,
    Act { number: 0x7cd, places: LAID_OUT, takes: Some(Takes::Out) },
    // launch_resourceprobe
    Act { number: 0x7ce, places: LAID_OUT, takes: Some(Takes::Out) },
    // and launch_satellite
    Act { number: 0x7cf, places: LAID_OUT, takes: Some(Takes::Out) },
    // launch_distressdrone, for the ship: which kind, who attacks it
    Act { number: DISTRESS, places: &[Place::Asked(0x38), Place::Asked(ATTACKER)], takes: Some(Takes::Out) },
    // set_object_hacked, for a module: for how long, by whom
    Act { number: 0x8fa, places: &[Place::Asked(0x38), Place::Asked(0x48)], takes: None },
    // set_owner, for a ship: the faction, and whether who sits at the controls goes with it
    Act { number: OWNER, places: &[Place::Asked(0x38), Place::Asked(0x48)], takes: Some(Takes::Owner) },
    // set_cover_owner, for a ship or its pilot: the faction it seems to be of; none: it shows its true one
    Act { number: COVER, places: &[Place::Asked(0x38)], takes: Some(Takes::Owner) },
    // add_inventory, for a person: the ware, how many
    Act { number: 0x680, places: POCKETS, takes: None },
    // and remove_inventory
    Act { number: 0x827, places: POCKETS, takes: None },
    // add_cargo, for a building place: the ware, how many
    Act { number: CARGO, places: POCKETS, takes: None },
    // transfer_money: from whom, to whom, how much
    Act {
        number: MONEY,
        places: &[Place::Asked(WHO), Place::Asked(TO), Place::Asked(HOW_MUCH)],
        takes: None,
    },
    // restore_object, for a wreck or what is damaged: to how much of its hull, whether with all that hangs on it, and one
    // more yes or no
    Act {
        number: RESTORE,
        places: &[Place::Asked(0x38), Place::Asked(0x48), Place::Asked(0x58)],
        takes: None,
    },
    // open_lockbox, for the ship: the box
    Act { number: LOCK_BOX, places: &[Place::Asked(0x38)], takes: None },
    // set_region_object_persistence, for a wreck or a rock: whether it is to stay
    Act { number: HOLD, places: &[Place::Fixed(0x38)], takes: None },
    // set_alert_level, for a ship or a station: the level
    Act { number: ALARM, places: &[Place::Fixed(0x38)], takes: None },
    // destroy_object, for somebody at a post of a ship: whether it blows up
    Act { number: ENDS, places: &[Place::Fixed(0x38)], takes: None },
];
/// The numbers of assign_construction_vessel,
const ASSIGN: u32 = 0x6b1;
/// deploy_construction_vessel,
const DEPLOY: u32 = 0x6b7;
/// disengage_construction_vessel,
const DISENGAGE: u32 = 0x6b8;
/// set_subordinate_group_assignment,
const GROUP_TASK: u32 = 0x8f6;
/// set_subordinate_group_protected_position
pub(super) const GUARD_PLACE: u32 = 0x8f7;
/// and set_subordinate_group_protected_sector.
pub(super) const GUARD_SECTOR: u32 = 0x8f8;
/// Where an action that names a place says that it is made of numbers, and where that dice are thrown for it.
const BY_NUMBERS: [usize; 2] = [0x48, 0xb8];
/// The number of add_cargo: a building place gets what the station had that is taken down there.
pub(super) const CARGO: u32 = 0x66f;
/// The number of destroy_object: here only for who trades for a player (`trade_computer`).
pub(super) const ENDS: u32 = 0x71b;
/// The places of add_inventory, remove_inventory and add_cargo. How many is told as `exact`, as all of X4's scripts of ships
/// and stations write it.
const POCKETS: &[Place] = &[Place::Asked(0x38), Place::Fixed(0x50), Place::Asked(0x60)];
/// The number of transfer_money. One of its two sides is a station, the other one may be a faction: the record is about
/// the station.
pub(super) const MONEY: u32 = 0x97d;
/// Who gets the money,
const TO: usize = 0x38;
/// and how much.
const HOW_MUCH: usize = 0x48;
/// X4's type of a whole number of 8 bytes.
const NUMBER: u32 = 2;
/// The script that has a yard's builds begun: what it pays belongs to the build it begins next.
const YARDS: [u8; 17] = *b"build.shiptrader\0";
/// The number of launch_distressdrone,
pub(super) const DISTRESS: u32 = 0x7c9;
/// and where it says who attacks. X4 does without.
const ATTACKER: usize = 0x48;
/// The number of set_owner. Ships reserve a crate with it before they take it (`reserved`).
pub(super) const OWNER: u32 = 0x91c;
/// The number of set_cover_owner: a laser tower that is found out loses its cover.
pub(super) const COVER: u32 = 0x881;
/// The number of restore_object.
pub(super) const RESTORE: u32 = 0x85f;
/// The number of open_lockbox. Its record says beside the box where that floats: what falls out has its key from there.
pub(super) const LOCK_BOX: u32 = 0x7f2;
/// The number of set_region_object_persistence.
pub(super) const HOLD: u32 = 0x923;
/// The number of set_alert_level,
pub(super) const ALARM: u32 = 0x86e;
/// and where a ship or a station has its level: 1 when it is made, no alarm (READING of 0xbcf550 and 0x4c5a50). A save has it.
const LEVEL: usize = 0x6a8;
/// Seconds until the script that opened one looks for what fell out. A record comes within 60 steps of 0.05 s.
const OPENS: f64 = 3.0;
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// The places of those five.
const LAID_OUT: &[Place] = &[Place::Asked(0x38), Place::Asked(0x48), Place::Asked(0x58)];

/// What stands in a place, as every PC can read it: X4's type of the value, and the key, the name or the number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    /// X4's type, 0: nothing stands there.
    pub(super) kind: u32,
    /// See above.
    pub(super) held: u64,
}

/// The numbers of a record: the action `number` for the object with the key `who`, told in step `tick`.
pub(super) fn numbers(who: u64, number: u32, places: [Told; PLACES], tick: u64) -> Numbers {
    let kinds = places.iter().rev().fold(0, |all, own| all << KIND_BITS | u64::from(own.kind));
    let [a, b, c, d] = places.map(|own| own.held);
    [who, kinds << 16 | u64::from(number), a, b, c, d, 0, tick]
}

/// The action and its places in such a record; None: an action that is not in the table.
pub(super) fn act_of(numbers: &Numbers) -> Option<(&'static Act, [Told; PLACES])> {
    let [_, marks, held @ .., _, _] = *numbers;
    let act = ACTS.iter().find(|act| u64::from(act.number) == marks & 0xffff)?;
    let kind = |i: usize| (marks >> (16 + i * KIND_BITS) & 0xff) as u32;
    Some((act, core::array::from_fn(|i| Told { kind: kind(i), held: held[i] })))
}

/// X4's action, with values in the places of a script's expressions.
#[repr(C, align(16))]
pub(super) struct Node(pub(super) [u64; BYTES / 8]);

impl Node {
    /// The action `number`, with nothing in its places.
    pub(super) fn new(number: u32) -> Self {
        let mut own = Self([0; BYTES / 8]);
        own.0[script_node::proposed::TYPE / 8] = u64::from(number);
        own
    }

    /// Its number.
    fn number(&self) -> u32 {
        self.0[script_node::proposed::TYPE / 8] as u32
    }

    /// `held`, of X4's type `kind`, stands in `place`.
    pub(super) fn put(&mut self, place: Place, kind: u32, held: u64) {
        match place {
            Place::Asked(at) => self.0[at / 8..][..VALUE / 8].copy_from_slice(&[u64::from(kind), held]),
            Place::Fixed(at) => self.0[at / 8] = held & 0xff,
        }
    }
}

/// The action that runs now is a record's.
static DOING: AtomicBool = AtomicBool::new(false);
/// What this PC has done.
static DID: Did<CHANGES> = Did::new();

/// Actions this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// For somebody only this PC has: done here at once.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Scripts that rest until their box is open,
static RESTED: AtomicU64 = AtomicU64::new(0);
/// and those that can not: they find nothing.
static RESTLESS: AtomicU64 = AtomicU64::new(0);
/// Drones that called for help on every PC, by a record: the same on every PC.
static DISTRESSED: AtomicU64 = AtomicU64::new(0);
/// Crew pods a script of an owned sector sent out. X4 does that on this PC alone, for nothing tells it: 0 so far.
static PODS: AtomicU64 = AtomicU64::new(0);
/// Things a script holds, or lets go of, on every PC by a record: the same on every PC.
static HOLDS: AtomicU64 = AtomicU64::new(0);
/// The same with a thing only this PC has: X4 does it.
static HOLDS_ALONE: AtomicU64 = AtomicU64::new(0);
/// Such records about a thing that is gone here.
static HOLDS_GONE: AtomicU64 = AtomicU64::new(0);
/// Things a script would have let go of, or held, while we ended it.
static HOLDS_ON: AtomicU64 = AtomicU64::new(0);
/// Alarms raised or ended on every PC, by a record: the same on every PC.
static ALARMS: AtomicU64 = AtomicU64::new(0);
/// Wares put into the holds of a building place on every PC, by a record: the same on every PC.
static CARGOES: AtomicU64 = AtomicU64::new(0);
/// Words about an alarm this PC told that are not done yet.
static ALARMS_ON_WAY: AtomicU64 = AtomicU64::new(0);
/// Alarms that were as the script wants them: nothing was told.
static ALARMS_SO: AtomicU64 = AtomicU64::new(0);
/// Calls for help from somebody who was told and is gone: the same on every PC.
static LONE: AtomicU64 = AtomicU64::new(0);
/// The last one's action, and whom it was for: the kind of value, and that object's key or runtime ID, 0: no object.
static STRANGE: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Something stands in them that can not be told: no PC does them.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// No room among the records: no PC does them.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Records about somebody or something that was gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Another PC could not do what this one did. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// X4 had not done it right after, see `is_now`.
static NOT: AtomicU64 = AtomicU64::new(0);
/// Made of what was there right after: the same number on every PC.
static SO: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// The action that runs now is a record's, on every PC.
pub(super) fn is_doing() -> bool {
    DOING.load(Relaxed) && gate::on_frame_thread()
}

/// Actions this PC or another one could not do.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    DOING.store(false, Relaxed);
    MISSING.store(0, Relaxed);
    DID.clear();
    SUM.store(0, Relaxed);
    SO.store(0, Relaxed);
    ALARMS_ON_WAY.store(0, Relaxed);
}

/// A script comes to one of these actions, `own`, whose entry is `SITES[SITE]`.
pub(super) extern "C" fn on_act<const SITE: usize>(own: Address, state: usize, frame: usize) {
    if !is_held(own, frame) {
        original::<ActFn>(SITES[SITE])(own, state, frame);
    }
}

/// A script sends a pod with a new crew to a ship: only counted when not all PCs run it. The one that does it in X4's own
/// game talks to a player, and those run everywhere.
pub(super) extern "C" fn on_pod(own: Address, state: usize, frame: usize) {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if is_work && !leave::is_everybodys() && tells() != Runs::Everyone {
        count(&PODS);
    }
    original::<ActFn>(Site::Pod)(own, state, frame);
}

/// See `on_act`; true: X4 does nothing now.
fn is_held(own: Address, frame: usize) -> bool {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || DOING.load(Relaxed) || leave::is_everybodys() {
        return false;
    }
    let number = own.offset(script_node::proposed::TYPE).load_plain::<u32>();
    if number == HOLD && pilot::stops() {
        return goes_on(own, frame);
    }
    // One function of X4's may be more actions than are in the table.
    let Some(act) = ACTS.iter().find(|act| act.number == number) else {
        return false;
    };
    if number == ENDS && !trade_computer::is_at_post(own.offset(WHO), frame) {
        return false;
    }
    match tells() {
        Runs::Everyone => {
            if number == OWNER {
                order_lists::owner_changes();
            }
            return false;
        }
        Runs::Elsewhere => {
            count(&LEFT);
            return true;
        }
        Runs::Here => {}
    }
    let key_in =
        |kind: u32, held: u64| Some(held).filter(|_| kind == value::TYPE_COMPONENT).and_then(leave::key_told);
    let whom = seen(own.offset(WHO), frame, |kind, held| (kind, held));
    if number == OWNER && whom.0 == value::TYPE_COMPONENT && reserved::is_thing(whom.1) {
        if reserved::stays(whom.1) {
            return true; // it ends
        }
        let tick = gate::tick();
        reserved::tell(whom.1, |key| {
            let mut numbers = payment(own, frame, act, key)?;
            numbers[STEP] = tick;
            Some(numbers)
        });
        return false; // its script goes on with it
    }
    let to = || Some(own.offset(TO)).filter(|_| number == MONEY).and_then(|at| seen(at, frame, key_in));
    let held = Some(whom.1).filter(|_| number == HOLD && whom.0 == value::TYPE_COMPONENT);
    let waits = held.and_then(registry::find).map(Address::of).is_some_and(region_things::wants);
    let who = if waits { None } else { key_in(whom.0, whom.1).or_else(to) };
    let Some(who) = who else {
        if number == HOLD {
            // When the thing itself can only be told later, who holds it is told with it.
            count(&HOLDS_ALONE);
            return false;
        }
        count(&STRANGERS);
        note(number, whom);
        return false;
    };
    if number == MONEY && script_rng::running_name() == YARDS {
        match payment(own, frame, act, who) {
            Some(payment) => built::owes(who, payment),
            None => count(&REFUSED),
        }
        return true;
    }
    match tell(own, frame, act, who) {
        Some(Went::Told) => {
            count(&TOLD);
            if number == LOCK_BOX && salvage::may_wait() {
                let bed = salvage::Bed::find();
                count(if bed.is_some() { &RESTED } else { &RESTLESS });
                bed.into_iter().for_each(|bed| bed.rest(OPENS));
            }
        }
        Some(Went::Unsent) => count(&UNSENT),
        Some(Went::Idle) => {}
        None => count(&REFUSED),
    }
    number != HOLD || !is_mine(who)
}

/// A script comes to `HOLD`, which stands at `own`, while we end it. True: every PC has that thing, and who holds it stays as it
/// is on all of them.
fn goes_on(own: Address, frame: usize) -> bool {
    let is_known = seen(own.offset(WHO), frame, |kind, held| {
        (kind == value::TYPE_COMPONENT).then(|| leave::key_told(held)).flatten()
    });
    if is_known.is_some() {
        count(&HOLDS_ON);
    }
    is_known.is_some()
}

/// The thing with the key `who` lies in a sector of this PC's own: X4 holds it there at once.
fn is_mine(who: u64) -> bool {
    leave::here(who).is_some_and(|own| decides(local::sector_key(own.value())) == Decides::Here)
}

/// X4 does the action `number` at once, for what stands in its place: the kind of value and the value.
fn note(number: u32, (kind, held): (u32, u64)) {
    let whom = if kind == value::TYPE_COMPONENT { leave::key_by_all(held).unwrap_or(held) } else { 0 };
    for (to, own) in STRANGE.iter().zip([number.into(), kind.into(), whom]) {
        to.store(own, Relaxed);
    }
}

/// The record of `act`, which stands at `own`, for the station or the thing with the key `who`, without its step: all its
/// places are asked. None: something in it can not be told.
fn payment(own: Address, frame: usize, act: &Act, who: u64) -> Option<Numbers> {
    let mut places = [Told::default(); PLACES];
    for (to, &place) in places.iter_mut().zip(act.places) {
        let Place::Asked(at) = place else { return None };
        *to = seen(own.offset(at), frame, told)?;
    }
    Some(numbers(who, act.number, places, 0))
}

/// Tell the payment `kept` now that its build begins. False: there is no room.
pub(super) fn tell_kept(mut kept: Numbers) -> bool {
    kept[STEP] = gate::tick();
    let is_told = records::tell(records::DOING, &kept);
    count(if is_told { &TOLD } else { &UNSENT });
    is_told
}

/// What becomes of an action a script came to.
enum Went {
    /// It is told.
    Told,
    /// There was no room for its records.
    Unsent,
    /// X4 would do nothing.
    Idle,
}

impl Went {
    /// `Told` or `Unsent`.
    fn of(is_sent: bool) -> Self {
        if is_sent { Self::Told } else { Self::Unsent }
    }
}

/// Tell `act`, which stands at `own`, for the object with the key `who`. None: something in it can not be told.
fn tell(own: Address, frame: usize, act: &Act, who: u64) -> Option<Went> {
    if act.number == GUARD_PLACE && !is_an_objects(BY_NUMBERS.map(|at| own.offset(at).load_plain())) {
        return None;
    }
    let mut places = [Told::default(); PLACES];
    let mut wares = [0; WARES];
    let mut several = None;
    for (i, (to, place)) in places.iter_mut().zip(act.places).enumerate() {
        *to = match *place {
            Place::Fixed(at) => {
                let is = own.offset(at).load_plain::<u8>();
                Told { kind: value::proposed::TYPE_INTEGER, held: u64::from(is) }
            }
            Place::Asked(at) => {
                let own = seen(own.offset(at), frame, |kind, held| {
                    if kind != value::proposed::TYPE_LIST {
                        return told(kind, held);
                    }
                    let count = names(Address::new(held as usize), &mut wares)?;
                    several = Some((i, count));
                    Some(Told { kind: value::SCRIPT_VALUE_TYPE_WARE, held: 0 })
                });
                if can_do_without(act, *place) { own.unwrap_or_default() } else { own? }
            }
        };
    }
    if let Some(sort) = laid_out::sort_of(act.number) {
        // On another PC the ship may have something else, or lie where X4 says no: the owner's answer goes.
        let is_named = places[0].kind == value::SCRIPT_VALUE_TYPE_MACRO;
        let asked = if is_named { stores::macro_of(places[0].held) } else { None };
        let Some(thing) = leave::here(who).and_then(|ship| laid_out::choose(ship, sort, asked)) else {
            return Some(Went::Idle);
        };
        places[0] = told(value::SCRIPT_VALUE_TYPE_MACRO, thing.value() as u64)?;
        // The thing comes out where the ship is now, on every PC.
        if records::free() <= SPARE + 1 || !laid_out::tell(who) {
            return Some(Went::Unsent);
        }
    }
    let calls = act.number == DISTRESS && leave::here(who).is_some_and(pilot::is_ship);
    if calls && records::free() > SPARE + 1 {
        // The drone of a ship without a bay comes out where the ship is. A ship nobody can place calls all the same.
        laid_out::tell(who);
    }
    if act.number == LOCK_BOX {
        places[1].held = leave::here(places[0].held).map_or(0, |own| drops::told_place(own, true));
    }
    if act.number == HOLD {
        places[1].held = is_mine(who).into();
    }
    if act.number == ALARM
        && says_nothing(leave::here(who).map(level_of), places[0].held, ALARMS_ON_WAY.load(Relaxed))
    {
        count(&ALARMS_SO);
        return Some(Went::Idle);
    }
    if act.takes.is_some() {
        places[FROM].held = leave::here(who).map_or(0, hands::whose);
    }
    let tick = gate::tick();
    let send = |places| records::tell(records::DOING, &numbers(who, act.number, places, tick));
    let Some((at, count)) = several else {
        let is_told = records::free() > SPARE && send(places);
        if act.number == OWNER && is_told {
            hands::tells(who, places[FROM].held, places[0].held);
        }
        if act.number == ALARM && is_told {
            count(&ALARMS_ON_WAY);
        }
        return Some(Went::of(is_told));
    };
    let has_room = records::free() > SPARE + count;
    Some(Went::of(
        has_room
            && wares[..count].iter().all(|&ware| {
                places[at].held = ware;
                send(places)
            }),
    ))
}

/// The alarm of the ship or the station `own`, as X4 keeps it; 0: nothing can be read there.
fn level_of(own: Address) -> u64 {
    own.offset(LEVEL).read::<u32>().map_or(0, u64::from)
}

/// A script wants the level `wanted` where `is` is the one now, with so many words `on_way`: X4 would do nothing, now or when
/// they are done. X4 takes 0 for no level.
pub(super) fn says_nothing(is: Option<u64>, wanted: u64, on_way: u64) -> bool {
    wanted == 0 || on_way == 0 && is == Some(wanted)
}

/// A place is that of an object alone, by what stands at `BY_NUMBERS`: which kind of value beside it, whether x, y and z
/// are named, and how far around it dice are thrown.
pub(super) fn is_an_objects([value, dice]: [u64; 2]) -> bool {
    value & 0xff_ffff_ffff == 0 && dice as u32 == 0
}

/// `act` is done also when nobody knows, or has any longer, what stands in `place`.
pub(super) fn can_do_without(act: &Act, place: Place) -> bool {
    act.number == DISTRESS && place == Place::Asked(ATTACKER)
}

/// The value `held` of X4's type `kind`, as every PC can read it; None: it can not be told.
fn told(kind: u32, held: u64) -> Option<Told> {
    let at = Address::new(held as usize);
    let own = match kind {
        0..=value::proposed::SCRIPT_VALUE_TAG_NUMERIC_MAX => held,
        value::TYPE_COMPONENT => leave::key_told(held)?,
        value::SCRIPT_VALUE_TYPE_WARE | value::proposed::TYPE_FACTION => values::name_hash(at)?,
        value::SCRIPT_VALUE_TYPE_MACRO => stores::name_of(at)?,
        value::proposed::TYPE_ASSIGNMENT | value::proposed::TYPE_PURPOSE => values::given_name(kind, at)?,
        _ => return None,
    };
    Some(Told { kind, held: own })
}

/// The names of the wares in the list at `list`, into `wares`; how many. None: something else is in it, or too much.
fn names(list: Address, wares: &mut [u64; WARES]) -> Option<usize> {
    let [first, last] = list.offset(value_list::proposed::VALUES).load_plain::<[usize; 2]>();
    let all = (first..last).step_by(VALUE);
    let count = all.len();
    for (to, at) in wares.get_mut(..count)?.iter_mut().zip(all) {
        let [kind, held] = Address::new(at).load_plain::<[u64; 2]>();
        if kind as u32 != value::SCRIPT_VALUE_TYPE_WARE {
            return None;
        }
        *to = values::name_hash(Address::new(held as usize))?;
    }
    Some(count)
}

/// The entry whose name has this hash in X4's table `table`, as a value holds it: assignments, posts and the roles of the crew
/// stand in tables of one layout (READING, 0xcce9a0). None: there is none.
fn in_table(table: Address, name: u64) -> Option<u64> {
    leaders::named(table.offset(roles::TREE_ANCHOR as usize), name).map(|own| own.value() as u64)
}

/// What X4 has here for `own`; None: it is gone.
pub(super) fn here(own: Told) -> Option<u64> {
    match own.kind {
        value::TYPE_COMPONENT => leave::here(own.held).map(|_| leave::runtime_of(own.held)),
        value::SCRIPT_VALUE_TYPE_WARE => {
            let [wares, _] = (Maker::of_x4(leave::runtime_of).tables)();
            let entry = values::entry(wares, own.held)?;
            Some(entry.offset(ware_tree_node::proposed::WARE).load_plain::<u64>())
        }
        value::proposed::TYPE_FACTION => {
            let [_, factions] = (Maker::of_x4(leave::runtime_of).tables)();
            let entry = values::entry(factions, own.held)?;
            Some(entry.offset(faction_tree_node::proposed::FACTION).value() as u64)
        }
        value::SCRIPT_VALUE_TYPE_MACRO => stores::macro_of(own.held).map(|kind| kind.value() as u64),
        value::proposed::TYPE_ASSIGNMENT => in_table(image::load_global(&roles::global::INSTANCE), own.held),
        values::ROLE => in_table(image::load_global(&npc_roles::proposed::global::INSTANCE), own.held),
        values::POST => in_table(crews::posts(), own.held),
        value::proposed::TYPE_PURPOSE => values::purpose_named(own.held).map(|own| own.value() as u64),
        _ => Some(own.held),
    }
}

/// X4's action of the record `numbers`, with what this PC has in its places. None: something is gone.
fn made(who: u64, (act, places): (&Act, [Told; PLACES])) -> Option<Node> {
    let mut node = Node::new(act.number);
    let who = Told { kind: value::TYPE_COMPONENT, held: who };
    node.put(Place::Asked(WHO), who.kind, here(who)?);
    for (&place, own) in act.places.iter().zip(places) {
        match here(own) {
            Some(held) => node.put(place, own.kind, held),
            // Who it was may be gone: on every PC, or this number is another one here.
            None if can_do_without(act, place) => {
                LONE.fetch_add(u64::from(own.held != 0), Relaxed);
            }
            None => return None,
        }
    }
    Some(node)
}

/// Every PC: do the record.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let (who, tick) = (numbers[0], numbers[STEP]);
    if reserved::is_marked(numbers) {
        let node = act_of(numbers).and_then(|own| made(who, own));
        let own =
            node.zip(leave::here(who)).map(|(node, thing)| (move || run(&node, thing, [who, 0]), thing));
        return reserved::go(slot, numbers, own);
    }
    if act_of(numbers).is_some_and(|(act, _)| act.number == HOLD) {
        return holds(numbers, slot == view_points::local_slot_now());
    }
    if lacks::is_lacking(numbers) {
        MISSING.fetch_add(u64::from(DID.has(lacks::what(slot, numbers), tick)), Relaxed);
        return;
    }
    let act = act_of(numbers);
    let is_own = slot == view_points::local_slot_now();
    if is_own && act.is_some_and(|(act, _)| act.number == ALARM) {
        ALARMS_ON_WAY.store(ALARMS_ON_WAY.load(Relaxed).saturating_sub(1), Relaxed);
    }
    if is_own && act.is_some_and(|(act, _)| act.number == OWNER) {
        hands::comes(who);
    }
    let takes = act.and_then(|(act, places)| Some((act.takes?, places[FROM].held)));
    if let Some(((takes, whose), ship)) = takes.zip(leave::here(who))
        && hands::has_changed(takes, who, ship, whose)
    {
        return;
    }
    let own = act.and_then(|own| Some((own.0.number, made(who, own)?)));
    let Some(((number, node), object)) = own.zip(leave::here(who)) else {
        lacks::tell(kind, (slot, numbers), is_own);
        return count(&GONE);
    };
    DID.add_to(lacks::what(slot, numbers), tick, object);
    count(&DONE);
    let [_, what, a, b, c, ..] = *numbers;
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), who ^ c, what, a, b), Relaxed);
    if number == LOCK_BOX {
        drops::into_place(a, b);
    }
    if number == ALARM {
        count(&ALARMS);
    }
    let does = || run(&node, object, [who, what]);
    if number == CARGO {
        count(&CARGOES);
        trade::holds::through([who, 0, 0, 0], does);
    } else if number == ENDS {
        trade_computer::ends(object, is_own, does);
    } else if number == DISTRESS {
        count(&DISTRESSED);
        laid_out::calls(object, stores::macro_of(a), does);
    } else {
        does();
    }
    if let Some([is, wanted]) = act_of(numbers).and_then(|(_, places)| is_now(number, object, places)) {
        NOT.fetch_add(u64::from(is != wanted), Relaxed);
        if number == OWNER {
            undone::owns(who, is == wanted);
        }
        SO.store(lockstep::seed(SO.load(Relaxed) ^ DOMAIN, gate::tick(), who, what, is, 0), Relaxed);
    }
}

/// Every PC: do the record of a thing that is held from now on, or let go of. A rock its miner has taken in since is gone, and
/// that is no fault.
fn holds(numbers: &Numbers, is_teller: bool) {
    count(&HOLDS);
    if is_done(numbers, is_teller) {
        return;
    }
    let node = act_of(numbers).and_then(|own| made(numbers[0], own));
    match node.zip(leave::here(numbers[0])) {
        Some((node, thing)) => run(&node, thing, [numbers[0], numbers[1]]),
        None => count(&HOLDS_GONE),
    }
}

/// X4 has done the action of the record on the PC that told it, when that is this one (`is_teller`).
pub(super) fn is_done(numbers: &Numbers, is_teller: bool) -> bool {
    let is_marked = |(act, places): (&Act, [Told; PLACES])| act.number == HOLD && places[1].held != 0;
    is_teller && act_of(numbers).is_some_and(is_marked)
}

/// Every PC, in the step of some record: `station` gives the faction at `faction` so much `money`, as a script's
/// transfer_money does; `what` makes the random word.
pub(super) fn gives(station: Address, faction: Address, money: u64, what: u64) {
    let Some(from) = station.offset(component::RUNTIME_ID.offset).read::<u64>() else { return };
    let mut node = Node::new(MONEY);
    node.put(Place::Asked(WHO), value::TYPE_COMPONENT, from);
    node.put(Place::Asked(TO), value::proposed::TYPE_FACTION, faction.value() as u64);
    node.put(Place::Asked(HOW_MUCH), NUMBER, money);
    run(&node, station, [leave::key_of(from).unwrap_or(0), what]);
}

/// X4 does the action `node`, about `object`, with a random word of its own that `word` makes.
fn run(node: &Node, object: Address, word: [u64; 2]) {
    let Some(site) = site_of(node.number()) else { return };
    if node.number() == OWNER {
        order_lists::owner_changes();
    }
    let execute = || {
        let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
        let at = Address::new(node.0.as_ptr().expose_provenance());
        original::<ActFn>(site)(at, 0, frame.at().value());
        0
    };
    DOING.store(true, Relaxed);
    // What belongs to a player is changed as that player's, as its script does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(object.value()));
    guard::finally(
        || _ = built::with_word(word[0], word[1], execute),
        || {
            if is_players {
                faction_present::sim_leave();
            }
            DOING.store(false, Relaxed);
        },
    );
}

/// X4's types of values up to this one are whole numbers.
const WHOLE: u32 = 3;
/// A leader's groups,
const GROUPS: usize = 0x458;
/// how many,
const GROUP_COUNT: u64 = 11;
/// how many bytes each has,
const GROUP: usize = 0x50;
/// and its task in them,
const TASK: usize = 8;
/// the runtime ID of the sector it guards something in,
const SECTOR: usize = 0x20;
/// and where that is there.
const PLACE: usize = 0x30;

/// What `leader` keeps about its `group`; None: it has no such group.
fn group_of(leader: Address, group: Told) -> Option<Address> {
    // X4 reads whole numbers as they stand (0xd347d0).
    let group = u64::from(group.held as u32);
    let groups = leader.offset(GROUPS).load_plain::<Address>();
    let is_group = !groups.is_null() && (1..GROUP_COUNT).contains(&group);
    is_group.then(|| groups.offset(group as usize * GROUP))
}

/// What is there now of what the action `number` was to do with `object`, and what was to be there, by their names. None: it
/// is none of the actions X4 may say no to.
fn is_now(number: u32, object: Address, places: [Told; PLACES]) -> Option<[u64; 2]> {
    let [first, role, group, _] = places;
    match number {
        ASSIGN | DEPLOY | DISENGAGE if pilot::is_ship(object) => {
            let site = berths::named(berths::of(berths::SITE, object));
            Some([site, if number == DISENGAGE { 0 } else { first.held }])
        }
        GROUP_TASK if group.kind <= WHOLE => {
            let task =
                group_of(leave::here(first.held)?, group).map(|own| own.offset(TASK).load_plain::<Address>());
            Some([task.map_or(0, leaders::name_of), role.held])
        }
        // Here the leader is `object`, and the group stands first.
        GUARD_SECTOR if first.kind <= WHOLE => {
            let sector = group_of(object, first).map(|own| own.offset(SECTOR).load_plain::<u64>());
            Some([sector.and_then(leave::key_of).unwrap_or(0), role.held])
        }
        // No PC knows beforehand which numbers X4 makes: only that they are the same everywhere (`SO`).
        GUARD_PLACE if first.kind <= WHOLE => {
            let place = group_of(object, first).map(|own| own.offset(PLACE).load_plain::<[u64; 2]>());
            // The fourth number behind x, y and z X4 never sets on purpose.
            let own = place.map_or(0, |[across, along]| across ^ u64::from(along as u32).rotate_left(32));
            Some([own; 2])
        }
        ALARM => Some([level_of(object), first.held]),
        // Without a faction it is to be nobody's, and that has no name to compare.
        OWNER if pilot::is_ship(object) && first.kind == value::proposed::TYPE_FACTION => {
            Some([hands::owner_of(object), first.held])
        }
        // The event that does it comes at once.
        RESTORE => Some([(object.offset(component::CREATION_MODE).load_plain::<u32>() != WRECK).into(), 1]),
        _ => None,
    }
}

/// The entry of X4's action `number`.
pub(super) fn site_of(number: u32) -> Option<Site> {
    let at = match number {
        0x6a2 | 0x83a => 0,
        0x93f => 1,
        GROUP_TASK => 2,
        0x80a => 3,
        0x805 => 4,
        ASSIGN | DEPLOY => 5,
        DISENGAGE => 6,
        0x7cb..=0x7cf => 7,
        0x8fa => 8,
        OWNER => 9,
        0x680 | 0x827 => 10,
        MONEY => 11,
        COVER => 12,
        RESTORE => 13,
        LOCK_BOX => 14,
        DISTRESS => 15,
        GUARD_PLACE => 16,
        GUARD_SECTOR => 17,
        HOLD => 18,
        ALARM => 19,
        CARGO => 20,
        ENDS => 21,
        _ => return None,
    };
    Some(SITES[at])
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_do_told", &TOLD),
        ("sown_do_left", &LEFT),
        ("sown_do_strangers", &STRANGERS),
        ("sown_do_refused", &REFUSED),
        ("sown_do_unsent", &UNSENT),
        ("sown_do_done", &DONE),
        ("sown_do_gone", &GONE),
        ("sown_do_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_do_sum", SUM.load(Relaxed));
    row.u64("sown_do_not", NOT.load(Relaxed));
    row.hex_u64("sown_do_so", SO.load(Relaxed));
}

/// The last action X4 did at once, for the row that has room.
pub(super) fn last_fields(row: &mut Row<'_>) {
    let [act, kind, whom] = STRANGE.each_ref().map(|own| own.load(Relaxed));
    row.hex_u64("sown_do_strange_act", act);
    row.u64("sown_do_strange_kind", kind);
    row.hex64("sown_do_strange", whom);
}

/// What scripts hold, and the alarms, for the `PERF_UNLIKE` row. The first of each is the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_do_holds", HOLDS.load(Relaxed));
    row.u64("sown_do_holds_alone", HOLDS_ALONE.load(Relaxed));
    row.u64("sown_do_holds_gone", HOLDS_GONE.load(Relaxed));
    row.u64("sown_do_holds_on", HOLDS_ON.load(Relaxed));
    row.u64("sown_do_alarms", ALARMS.load(Relaxed));
    row.u64("sown_do_alarms_so", ALARMS_SO.load(Relaxed));
}

/// The scripts that opened a lock box, and what set out for help or with a crew, for the `PERF_NEAR` row.
pub(super) fn rest_fields(row: &mut Row<'_>) {
    row.u64("sown_do_rested", RESTED.load(Relaxed));
    row.u64("sown_do_restless", RESTLESS.load(Relaxed));
    row.u64("sown_do_distress", DISTRESSED.load(Relaxed));
    row.u64("sown_do_pods", PODS.load(Relaxed));
    row.u64("sown_do_lone", LONE.load(Relaxed));
}

/// Wares scripts put into holds, for the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_do_cargo", CARGOES.load(Relaxed));
}
