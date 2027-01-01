//! A ROCK THAT X4 MAKES WHERE A PLAYER LOOKS ON, and the one store it keeps for rocks that are not looked at any more.
//! X4 has a rock of a field made (`MAKES`) in the Move of its region, for whoever is near, or for a miner whose script asks
//! for one. The zone it is to lie in is known. A region hangs in its cluster, so its Move belongs to no sector's work, to no
//! event and to no script: nothing X4 is at then says whose rock it is. By the rule `near` each PC fills the place around its
//! own player, so one PC alone made it, and the rock and what hangs on it (a crystal) took numbers all PCs share.
//! MEASURED on kit 0510: docks10-rocks, step 1,558, a rock on player 1's PC alone, and 1,637 a rock with something on it;
//! test-scenes-0510, 2,070 and 2,071, what hangs on two rocks. In these tests every step begins a hundred numbers of its own,
//! so nothing followed. In a game everything made later has another number on each PC. A rock a miner's script asks for has
//! own numbers (test-goon-0510, near10-long): there the script says whose work it is.
//! So here it goes by where the rock is to lie, whatever X4 is at, as with what falls out of a thing (`fallen`): in a sector
//! with an owner all of it has numbers of this PC's own. What X4 rolls for it comes from a word of its own, for the regions of
//! a cluster go on rolling behind it for sectors all PCs work out.
//!
//! THE STORE (`Store`). A rock that leaves its field does not end. X4 lays it into one store for the whole game and takes it out
//! again, with its old number, for the next field that wants the same kind; only when there is none it makes one. So a rock that
//! one PC alone had laid there, or taken out, made the next one new on one PC and old on the other, in a sector all of them work
//! out: one shared number more on one of them (READING; the two rocks of test-scenes-0510 came out of there). What lies there is
//! the same on every PC only as long as nobody does anything alone. So while sectors have owners none is taken out: every rock
//! is made. What is laid there stays until X4 empties the store, at the end of its world.
//!
//! ONE ROCK HAS ONE NAME. X4 rolls what lies in a cell of a field out of the cell's own number: the same rocks on every PC. But
//! each PC makes one when its own view comes near, and by the rule `near` it sees the other players a few steps later than they
//! see themselves. The name went by the step, so one rock had two. MEASURED in docks09-land2: from step 2,700 on one PC made nine
//! rocks and the other eight, mostly the same kinds in the same order, four of them one or two steps apart, and in the eight
//! looks of that hand-over some twenty things stood on one PC alone, whatever else was equal: such a sector always opens as
//! unlike. (That they were the same rocks is INFERENCE: X4 says the kind, not the place.) So a rock's name comes from the region,
//! which of its fields, and what X4 rolled for it (`Rolled`), and so do the dice for what hangs on it. `sown_ro_named` counts them.
//! - A rock that leaves the view goes back into its cell as it lies then, turned since: X4 will make it out of that. So this PC
//!   notes which one it was (`goes_back`, `sown_ro_back`).
//! - One that is there already is not made a second time (`sown_ro_there`). It was, where a record had brought it first
//!   (`region_things`) and this PC's own cell had it still.
//! - For `SETTLES` steps behind an opening rocks have numbers of each PC's own there (`sown_ro_fresh`), for one PC may have made
//!   some that the other makes only now. All PCs do so in the same steps.
//! `sown_ro_unnamed` must stay 0: rocks that did not get their name.
//! A field can say of its rocks that they are not to be turned at all (0xee7290 rolls the three axes only where the field has
//! them switched on, READING). Then all its rocks would have one name, and only the first of them would be made. So such a
//! one has none (`sown_ro_straight`), and goes by the step. X4's own fields of containers are so (MEASURED: near33-save,
//! where `sown_ro_straight` rose in the two steps that made one).
//!
//! In `PERF_NEAR`: `sown_ro_own`, rocks made in a sector with an owner, and `sown_ro_put`, those of them that would have had
//! shared numbers, are each PC's own; above 0 the last one was needed and stands. `sown_ro_common` and `sown_ro_sum`, of the
//! rocks in sectors all PCs work out, are the same on every PC, or a rock was made on one alone. `sown_ro_anew`: rocks made
//! while something lay in the store, and `sown_ro_kept`, the most that lay there, are each PC's own. `sown_ro_aside` must stay
//! 0: rocks made on a thread beside the step's, with shared numbers.
//! WHAT HANGS ON A ROCK. X4 rolls for a crystal when it makes the rock. On many rocks it looks for the place with a ray, so the
//! rock must have a body, and it has one only where this PC looks on. Without one X4 tries again each second as long as somebody
//! looks on, and else never (READING, 0x6e64b0). MEASURED in docks09-land2: in step 2,798 one PC hung six at once, five of them
//! on rocks the other PC had, too, and there they never came. So whether there is one, and which, comes from the rock's name, and
//! each PC notes the rock: it gets its crystal when it has a body (`sown_ro_hung`; `sown_ro_owed`: noted now). A rock that has
//! one at once is noted as well, for its crystal would take a number all PCs share, and the others would not take it.
//! `sown_ro_unhung` must stay 0: no room for the note.
//! The notes are looked at behind a step, on the frame thread (`go`). Until kit 0514 that was at the step's begin, which runs on
//! X4's main thread, and there nothing has numbers of a PC's own (`local::here`). MEASURED (kit 0514, docks14-walk): in 1,500 one
//! PC alone hung two crystals, with two numbers all PCs share, and from there on every number was another one. `sown_ro_shared`
//! must stay 0: crystals hung with such numbers.
//! A ROCK THAT A RECORD BRINGS (`region_things`) has its crystal soon, too: its owner has one on it, and the next look at the sector
//! counts it. MEASURED (row 147, s4-0557b-13-walk, 18653): player 2's PC made a rock some steps before 7,060 and hung its crystal in
//! 7,060, in the next step of the twentieth; the look between found it on one PC alone, and the sector opened as unlike in 7,072 with
//! nothing else apart. So behind such a record the rocks are looked at in every step for a second (`hurries`), but only where a sector
//! has an owner: in the others all PCs hang theirs in one step. `sown_ro_hurried`, each PC's own, counts the crystals of those steps.
//! A ROCK THAT LOST ITS CRYSTAL, for nobody was near it any longer, gets none from X4 again. Another PC that makes the rock later has
//! one. So behind an opening every PC looks at the rocks there that have none (`opens_without`): see `last_word`.
//! X4 FINDS NO PLACE ON A ROCK A SHIP HAS TAKEN ABOARD. The body it looks for with its ray is the ship's then. MEASURED (row 437,
//! tele-0586, 18653): the owner made a small rock of ice for a miner in 2,106 and looked at it behind 2,120, and no crystal came; the
//! other PC made the rock from the record and hung its crystal in 2,125, and the miner had one thing more there from then on, till
//! the sector opened loud in 4,672. (That the miner had the rock by then is INFERENCE.) X4 itself tries again a second later, with
//! the word of that moment, on each PC for itself. So the place is looked for here (`SEEKS`), and where there is none, nothing is
//! hung and the rock stays noted. A rock that is aboard has no crystal, on any PC: `crystals` says so for whoever works its sector
//! out. `sown_ro_no_place`, each PC's own: looks that found none. `sown_ro_hung` counted the asking before, and counts crystals now.
//! What somebody has mined, and what X4 changes behind that: see `crystals`.
//! A ROCK THAT IS USED UP COMES OUT OF NO FIELD while a player is in its sector: see there. `sown_ro_used_up`, each PC's own: so
//! often X4 wanted one here; above 0 this was needed and stands. A miner of this PC's own sector gets what X4 has for it.
//! Not covered: rocks that came with the save, which keep the name they have there. How far a rock has turned: see `spun`. One PC
//! forgets which rock went back when more than `ROOM` did. A PC that joins does not know which ones went back on the others.
//! THE PLACES A MINER SHOOTS AT (`MiningNode`). While a player sits at a helm X4 gives a rock near them six to nine of these, and takes
//! them again when nobody is near (0x36e990, READING). Where they are comes from the rock's name code (`spelled`), but how much of
//! the rock each of them holds, and so how many there are, from the word X4 rolls with at that moment, and each PC comes near in a
//! step of its own. MEASURED (sr23-rocks, 0523): 16 of the 72 rocks both PCs gave some had one more on one of them; the 39 that got theirs
//! in the same steps had as many. At the second meeting three of these odd ones stood on one PC alone in each of the eight looks,
//! so the sector opened as unlike, and the people in it had stood without orders for 1,195 steps. So a rock's word for them comes
//! from its key (`nodes`, `sown_ro_nodes`). `sown_ro_nodes_x4s` must stay 0: rocks without a key, or on another thread, which X4
//! gave them as it does. A rock that was mined under its owner holds less there: see `rock_ore`.
//! WHERE THEY ARE. X4 looks for the spots with a word made of the letters of the rock's name code ("ABC-123", 0x6cd820, READING), and
//! such a code comes from a counter. So a rock each PC made out of its own field had another one on each, and its places other
//! spots, in the solid shape too. MEASURED (rocks38-orered, 0538): of the 20 rocks that got theirs in one step on both PCs behind an
//! opening 18 had them elsewhere; the two others had been told by a record, which gives a code made of the key. (That a ship which
//! flew there turned away otherwise 230 steps later, and the game parted, comes from this: INFERENCE.) So a rock gets a code made
//! of its name when it is made, and while X4 lays the places out it reads one made of the rock's key: one of the save has another
//! code where a PC had to make it once more. `sown_ro_coded` counts both, each PC's own; `sown_ro_codeless` must stay 0.
//! WHO HAS SOME IS EACH PC'S OWN AFFAIR as long as the sector has an owner: a PC gives them to the rocks near its own player, and
//! where a sector stands still nobody takes them again. MEASURED (rocks31-meet, 0531): player 2 came in, his PC gave two rocks in
//! 2,723 and 2,976 the thirteen places the owner's PC had let go in 1,847 and 2,977, each of five looks found some of them on one PC
//! alone, and the sector opened as unlike with nothing else apart. And a rock that had its old ones still has the new ones under
//! other names. So no look counts them (`is_shot_at`), and in the step of an opening every PC ends those it has there
//! (`ends_shot_at`, `sown_ro_shot_at`, each PC's own number). X4 is through with that a step or two later, and until then no rock
//! there gets new ones (`HOLDS`). Behind that all PCs know the same players near, and X4 gives them in one step everywhere.
//! WHAT THE GAME BEGAN WITH LIES IN THE STORE, TOO. A battlefield's wrecks have numbers all PCs share. When the view of one PC lets
//! go of them they go back into their cells and lie in its store, while the others still have them in the world. MEASURED
//! (meet42-wrecks, 0542): 49 of them. Player 2's PC made others in their places when he came near, each of its turns said that 49
//! lie nowhere, and of the 33 things the owner told it made four, for the others were there, in its store. The sector opened
//! without them. So such a thing comes out of the store again as itself: its cell knows its number, too (`goes_back`), and X4
//! finds nothing there but the one that is `WANTED`, for a cell in view as for a record of its owner (`region_things`).
//! `sown_ro_out` counts them, each PC's own: above 0 this was needed and stands. `sown_ro_not_out` must stay 0: X4 did not find
//! the one that was wanted.
//! `sown_ro_forgot`, goal 0: a name that had to give way to another one in `WENT_BACK`; its rock comes with a new one.
use core::iter;
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, mining_node, ship};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::ahead::now as time_now;
use super::events::count;
use super::fallen::{self, How};
use super::{
    Decides, ahead, broken_off, built, crystals, decides, last_word, launched, leave, local, numbers,
    offered, region_things, rock_ore, spun, trade, turns,
};
use crate::determinism::attention::region_camera::back_in;
use crate::determinism::creation::world_created;

/// X4 makes a rock, or a wreck, of a field: the field, where the answer goes, what is known of it, the zone, and what it may lie
/// in the way of.
type MakesFn = extern "C" fn(Address, Address, Address, Address, u64) -> Address;
/// X4 has a rock out of the store, or makes one: the field, where the answer goes, which kind.
type TakesFn = extern "C" fn(Address, Address, Address) -> Address;
/// X4 rolls for a crystal on the rock it has just made: its list of crystals, and the rock.
type HangsFn = extern "C" fn(Address, Address);
/// X4 hangs one: on which rock, which one, two words of its kind's, a number of its kind's, and the place. NULL: it is to look for
/// one. The number is a wide one, in xmm3 (READING: 0x6e64b0 keeps it as it comes and writes eight bytes of it into the crystal,
/// and its three callers load eight).
type PlacesFn = extern "C" fn(Address, Address, Address, f64, Address);
/// X4 gives a rock the places a miner shoots at.
type NodesFn = extern "C" fn(Address);
/// U::Component's own end of an object: the object, why, who did it, when.
type KillFn = extern "C" fn(Address, u32, Address, f64);
/// X4 looks for a crystal's place on the body of a rock: which one, the place, and 0. 0: there is none.
type SeeksFn = extern "C" fn(Address, *mut Place, u64) -> u8;
/// A place on a rock, as X4 has it: where, and three rows of how it is turned.
#[repr(C, align(16))]
struct Place([[f32; 4]; 4]);
impl Place {
    /// What X4 begins with: in the middle, not turned.
    const STRAIGHT: Self = Self([[0.0; 4], [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);
}
/// X4 throws one ray at a rock and tries again a second later. Here so many go one after the other, all with the word of the
/// rock's name: the same ones on every PC.
const RAYS: usize = 8;
/// The rock has a body: the rock, once more, and 0.
type HasBodyFn = extern "C" fn(Address, Address, u64) -> u8;
/// Where `HasBodyFn` stands in the table of a kind.
const HAS_BODY: usize = 0x1b80;

/// Where `MakesFn` stands (9.00),
const MAKES: u32 = 0xed_ee30;
/// `mov rax, rsp; mov [rax+8], rbx`: what it begins with.
const MAKES_HEAD: [u8; 7] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08];
/// Where `TakesFn` stands,
const TAKES: u32 = 0xed_faf0;
/// `mov [rsp+0x10], rbx`: what it begins with.
const TAKES_HEAD: [u8; 5] = [0x48, 0x89, 0x5c, 0x24, 0x10];
/// Where `HangsFn` stands,
const HANGS: u32 = 0x90_80b0;
/// `push rbx; push r15; sub rsp, 0x48`: what it begins with.
const HANGS_HEAD: [u8; 8] = [0x40, 0x53, 0x41, 0x57, 0x48, 0x83, 0xec, 0x48];
/// Where `PlacesFn` stands,
const PLACES: u32 = 0x6e_64b0;
/// `mov r11, rsp; mov [r11+8], rbx`: what it begins with.
const PLACES_HEAD: [u8; 7] = [0x4c, 0x8b, 0xdc, 0x49, 0x89, 0x5b, 0x08];
/// Where `SeeksFn` stands.
const SEEKS: u32 = 0x6e_6780;
/// Where `NodesFn` stands,
const NODES: u32 = 0x36_e990;
/// `mov rax, rsp; mov [rax+8], rcx`: what it begins with.
const NODES_HEAD: [u8; 7] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x48, 0x08];
/// Our places in X4.
static FACTS: [facts::Site; 5] = [
    facts::Site::new(MAKES, &MAKES_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(TAKES, &TAKES_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(HANGS, &HANGS_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(PLACES, &PLACES_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(NODES, &NODES_HEAD, None, 0, SiteKind::Entry, 0),
];
/// See `FACTS`.
static SITES: [Site; 5] = [const { Site::new() }; 5];
/// The page with the ways to ours, `EACH` for one, and `BACK` behind its begin X4's own function.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// See `PAGE`.
const EACH: u32 = 128;
/// See `PAGE`.
const BACK: u32 = 64;
/// X4's own functions.
static X4S_MAKES: Cell<Option<MakesFn>> = Cell::new(None);
/// See `X4S_MAKES`.
static X4S_TAKES: Cell<Option<TakesFn>> = Cell::new(None);
/// See `X4S_MAKES`.
static X4S_HANGS: Cell<Option<HangsFn>> = Cell::new(None);
/// See `X4S_MAKES`.
static X4S_PLACES: Cell<Option<PlacesFn>> = Cell::new(None);
/// See `X4S_MAKES`.
static X4S_NODES: Cell<Option<NodesFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The places are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// X4's emptying of the store, which names it: here it reads the first of what lies there, and then the store's place.
const EMPTIES: u32 = 0xed_dd00;
/// `mov rbx, [rip + ..]`, and how far behind the begin.
const READS_FIRST: (usize, [u8; 3]) = (0x18, [0x48, 0x8b, 0x1d]);
/// `lea rdi, [rip + ..]`, and how far behind the begin.
const NAMES_STORE: (usize, [u8; 3]) = (0x1f, [0x48, 0x8d, 0x3d]);
/// So long is each of the two.
const LENGTH: usize = 7;

/// In the store, an ordered tree whose own place is its end: the root,
const ROOT: usize = 0x08;
/// the first of all, the store's own place when there is none,
const FIRST: usize = 0x20;
/// and how many.
const HOW_MANY: usize = 0x28;
/// In what names one that lies there: what is above it, what comes before it below it, and what behind it,
const ABOVE: usize = 0;
/// see `ABOVE`,
const BEFORE: usize = 0x08;
/// see `ABOVE`,
const BEHIND: usize = 0x10;
/// its kind, by which the store is ordered,
const KIND: usize = 0x20;
/// and the thing.
const THING: usize = 0x28;
/// The class of what X4 gives out of the store.
const GIVEN: i32 = 0x49;
/// The runtime ID of the one that is to come out of the store. 0: X4 finds nothing there.
static WANTED: Cell<u64> = Cell::new(0);
/// Things that came out of it as themselves,
static OUT: AtomicU64 = AtomicU64::new(0);
/// and those that were wanted and did not. MUST STAY 0.
static NOT_OUT: AtomicU64 = AtomicU64::new(0);
/// Rocks whose name was forgotten for another one's: `TRIES` places were taken. The goal is 0.
static FORGOTTEN: AtomicU64 = AtomicU64::new(0);
/// Where the store is.
static STORE: Cell<Option<Store>> = Cell::new(None);

/// The random word's domain, "X4LSTREW".
const DOMAIN: u64 = 0x5834_4c53_5452_4557;
/// That of the names, "X4LSTREN".
const NAMES: u64 = 0x5834_4c53_5452_454e;

/// In what a cell says of a rock, in words: how it lies, three rows of three numbers,
const ROWS: [usize; 3] = [4, 8, 12];
/// how it turns, three numbers,
const TURNS: usize = 20;
/// and its size.
const SIZE: usize = 31;
/// Its words.
const WORDS: usize = 32;

/// Rocks that went back into their cells and are remembered, at most.
const ROOM: usize = 1 << 13;
/// Places in `WENT_BACK` where one can stand.
const TRIES: usize = 8;
/// Those rocks: the name of what the cell says of one now, and the name it had. 0: a free place.
static WENT_BACK: [Cell<(u64, u64)>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];

/// That of the crystals, "X4LSTREC".
const CRYSTALS: u64 = 0x5834_4c53_5452_4543;
/// That of the places a miner shoots at, "X4LSTRED".
const SHOT_AT: u64 = 0x5834_4c53_5452_4544;
/// The name of the rock X4 is at (`as_rock`). 0: none, or one without a name of this kind.
static AT_ROCK: Cell<u64> = Cell::new(0);
/// X4's list of crystals.
static LIST: Cell<Address> = Cell::new(Address::NULL);
/// Rocks that are to get a crystal and have no body yet: the runtime ID and the name.
static OWED: [Cell<(u64, u64)>; 256] = [const { Cell::new((0, 0)) }; 256];
/// How many of them there are.
static OWED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// They are looked at every so many steps: a second, as X4 does.
const LOOKS_EVERY: u64 = 20;
/// Before this step they are looked at in every one where a sector has an owner: a record has brought a rock.
static HURRIES: AtomicU64 = AtomicU64::new(0);
/// Crystals hung in a step between two looks: each PC's own.
static HURRIED: AtomicU64 = AtomicU64::new(0);

/// Behind an opening rocks have each PC's own numbers for so many steps.
const SETTLES: u64 = 200;
/// And none gets places a miner shoots at in the step of an opening and so many behind it: the old ones are gone by then.
/// MEASURED: X4 has taken those of a rock off it in the next step, and out of its lists in the one behind.
const HOLDS: u64 = 3;
/// Why X4 ends such a place when nobody is near any longer (0x36d5e0).
const NOBODY_NEAR: u32 = 0xd;
/// The sectors that opened last, each with the step from which on its rocks have shared numbers again.
static OPENED: [Cell<(u64, u64)>; 16] = [const { Cell::new((0, 0)) }; 16];

/// Rocks made in a sector with an owner,
static OWN: AtomicU64 = AtomicU64::new(0);
/// and those of them that would have had shared numbers: each PC's own.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Rocks made in a sector everybody works out: the same on every PC,
static COMMON: AtomicU64 = AtomicU64::new(0);
/// and one number of when and where.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Rocks made on a thread beside the step's.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Rocks made while something lay in the store,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// and the most that lay there.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Rocks that got their name from their place,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// or did not, though they have one. MUST STAY 0.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Rocks without one, for all of their field lie alike: each PC's own.
static STRAIGHT: AtomicU64 = AtomicU64::new(0);
/// Rocks not made, for they are there.
static THERE: AtomicU64 = AtomicU64::new(0);
/// Rocks that went back into their cells turned, and are remembered.
static BACK_AGAIN: AtomicU64 = AtomicU64::new(0);
/// Rocks made soon behind an opening, with this PC's own numbers.
static FRESH: AtomicU64 = AtomicU64::new(0);

/// Crystals hung on a rock that had no body when it was made.
static HUNG: AtomicU64 = AtomicU64::new(0);
/// `sown_ro_used_up`,
static USED_UP: AtomicU64 = AtomicU64::new(0);
/// and `sown_ro_no_place`.
static NO_PLACE: AtomicU64 = AtomicU64::new(0);
/// While X4 hangs a noted crystal: whether it has a place, true until it was looked for. None: it hangs none now.
static HAS_PLACE: Cell<Option<bool>> = Cell::new(None);
/// Those of them with numbers all PCs share. MUST STAY 0.
static SHARED: AtomicU64 = AtomicU64::new(0);
/// Those there was no room to note. MUST STAY 0.
static UNHUNG: AtomicU64 = AtomicU64::new(0);
/// Rocks that got the places a miner shoots at by the word of their key,
static WITH_NODES: AtomicU64 = AtomicU64::new(0);
/// and those that got them as X4 rolls. MUST STAY 0.
static NODES_X4S: AtomicU64 = AtomicU64::new(0);
/// `sown_ro_coded`
static CODED: AtomicU64 = AtomicU64::new(0);
/// and `sown_ro_codeless`.
static CODELESS: AtomicU64 = AtomicU64::new(0);
/// Places a miner shoots at that ended at an opening: each PC's own.
static SHOT_AT_ENDED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&HUNG, &SHARED, &UNHUNG, &STRAIGHT, &WITH_NODES, &NODES_X4S, &CODED, &CODELESS, &SHOT_AT_ENDED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    [&HURRIES, &HURRIED, &NO_PLACE, &USED_UP, &HUNG_LATE].into_iter().for_each(|own| own.store(0, Relaxed));
    [&OWED_COUNT, &WITHOUT_COUNT].into_iter().for_each(|own| own.store(0, Relaxed));
    LIST.set(Address::NULL);
    let counts =
        [&OWN, &PUT, &COMMON, &SUM, &ASIDE, &ANEW, &KEPT, &NAMED, &UNNAMED, &THERE, &BACK_AGAIN, &FRESH];
    counts.into_iter().chain([&OUT, &NOT_OUT, &FORGOTTEN]).for_each(|own| own.store(0, Relaxed));
    WANTED.set(0);
    WENT_BACK.iter().chain(&OPENED).for_each(|own| own.set((0, 0)));
}

/// What X4 rolled for a rock, as its cell says it: how it lies, which way it turns, and its size. NOT where it lies, for that
/// is said from the cell's zone, which each PC may have found for itself, nor since when; nor how fast it turns to the last
/// bit, for processors differ there.
pub(super) struct Rolled([u32; WORDS]);

impl Rolled {
    /// Of the record at `known`.
    pub(super) fn at(known: Address) -> Self {
        Self(known.load_plain::<[u32; WORDS]>())
    }

    /// X4 rolled no way for it to lie: so do all others of its field, and that names none of them.
    pub(super) fn is_straight(&self) -> bool {
        let Self(words) = self;
        let is = |at: usize, wanted: f32| (f32::from_bits(words[at]) - wanted).abs() < 1e-4;
        ROWS.iter()
            .enumerate()
            .all(|(nth, from)| (0..3).all(|own| is(from + own, f32::from(u8::from(own == nth)))))
    }

    /// The name of the rock that this makes out of the field `nth` of the region with the key `region`.
    pub(super) fn name(&self, region: u64, nth: u32) -> u64 {
        let Self(words) = self;
        let row = |from: usize| {
            words[from..from + 3].iter().fold(0, |sum: u64, &own| lockstep::mix(sum ^ u64::from(own)))
        };
        let [first, second, third] = ROWS.map(row);
        let turns = words[TURNS..TURNS + 3].iter().fold(0, |all: u64, &own| all << 1 | u64::from(own >> 31));
        let lies = lockstep::seed(NAMES, first, second, third, turns, words[SIZE].into());
        world_created::by_place(lockstep::seed(NAMES, region, nth.into(), lies, 0, 0))
    }
}

/// The name of the rock that X4 makes out of what is `known` of it in `field`. None: its region has none, or nothing tells it
/// from the others.
fn name_of(field: Address, known: Address) -> Option<u64> {
    let (region, nth) = region_things::which(field)?;
    let rolled = Rolled::at(known);
    if rolled.is_straight() {
        count(&STRAIGHT);
        return None;
    }
    Some(rolled.name(region, nth))
}

/// The places in `WENT_BACK` for `now`.
fn places(now: u64) -> impl Iterator<Item = &'static Cell<(u64, u64)>> {
    let first = lockstep::mix(now) as usize;
    (0..TRIES).map(move |more| &WENT_BACK[(first + more) % ROOM])
}

/// The rock with the name `was` has the name `now` by what its cell says of it from now on.
pub(super) fn notes(now: u64, was: u64) {
    let free =
        || places(now).find(|own| own.get().0 == now).or_else(|| places(now).find(|own| own.get().0 == 0));
    let to = free().or_else(|| {
        count(&FORGOTTEN); // the first of them
        places(now).next()
    });
    if let Some(own) = to {
        own.set((now, was));
    }
}

/// The name of the rock whose cell says `now`; it is made, and no longer remembered.
pub(super) fn was(now: u64) -> u64 {
    let Some(own) = places(now).find(|own| own.get().0 == now) else { return now };
    let (_, was) = own.get();
    own.set((0, 0));
    was
}

/// X4 has put the live `object` of `field` back into the cell of `store` that holds `pos` in the level `chunk`.
pub(crate) fn came_back(store: Address, field: Address, object: Address, chunk: i32, pos: [f32; 3]) {
    if !is_ours() || !gate::on_frame_thread() {
        return;
    }
    if let Some(known) = back_in(store, field, chunk, pos) {
        goes_back(field, object, known);
    }
}

/// The same: the cell says `known` of it from now on.
fn goes_back(field: Address, object: Address, known: Address) {
    // What was made under an owner has a number of its PC's, unless it goes by its place.
    let is_shared = |name: u64| world_created::is_by_place(name) || name & world_created::CREATED_BIT == 0;
    let name = leave::key_by_all(runtime_of(object)).filter(|&name| is_shared(name));
    if let Some((name, time)) = name.filter(|&name| !region_things::has_told(name)).zip(ahead::now()) {
        spun::returns(name, known, time);
    }
    let now = name_of(field, known).filter(|&now| name.is_some_and(|name| now != name));
    if let Some((now, name)) = now.zip(name) {
        notes(now, name);
        count(&BACK_AGAIN);
    }
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The live `thing` lies somewhere.
pub(super) fn lies(thing: Address) -> bool {
    !thing.offset(component::PARENT.offset).load_plain::<Address>().is_null()
}

/// The live thing with the key `key`, a number all PCs share, lies in X4's store, and in no world.
pub(super) fn kept(key: u64) -> Option<Address> {
    let store = STORE.get().filter(|_| !world_created::is_by_place(key))?;
    leave::here(key).filter(|&thing| !lies(thing) && store.has(thing))
}

/// The live `thing` is in X4's store, whatever its key.
pub(super) fn is_kept(thing: Address) -> bool {
    STORE.get().is_some_and(|store| store.has(thing))
}

/// `run` has X4 make `thing` by what its cell says of it: it comes out of the store. None: X4 finds nothing there.
pub(super) fn brings_out<R: Default>(thing: Option<Address>, run: impl FnOnce() -> R) -> R {
    WANTED.set(thing.map_or(0, runtime_of));
    guard::finally(run, || WANTED.set(0))
}

/// X4 has made `made` where `wanted` was to come out of the store. False: it is another one.
pub(super) fn is_out(wanted: Address, made: Address) -> bool {
    let is_it = wanted.value() == made.value();
    count(if is_it { &OUT } else { &NOT_OUT });
    is_it
}

/// The rock with the name `name` is in the world. One X4 only keeps for later loses its name, but for a number all PCs share.
pub(super) fn is_there(name: u64) -> bool {
    if !world_created::is_by_place(name) {
        return leave::here(name).is_some_and(lies);
    }
    let runtime = world_created::runtime_of(name);
    if runtime == 0 {
        return false;
    }
    let rock = registry::find(runtime).map(Address::of);
    let is_there = rock.is_some_and(lies);
    if !is_there {
        world_created::lets_go(runtime);
        // What hung on it has its name from it, and the next one with that name comes with its own.
        rock.into_iter().flat_map(built::children).for_each(|own| world_created::lets_go(runtime_of(own)));
    }
    is_there
}

/// `run` is about the rock with the name `name`, or, with 0, about one without such a name.
pub(super) fn as_rock<R: Default>(name: u64, run: impl FnOnce() -> R) -> R {
    let before = AT_ROCK.get();
    AT_ROCK.set(name);
    guard::finally(run, || AT_ROCK.set(before))
}

/// The random word for the crystal on the rock with the name `name`.
fn crystals_word(name: u64) -> u64 {
    lockstep::seed(CRYSTALS, 0, name, 0, 0, 0)
}

/// X4 rolls for a crystal on `rock`: with the word of the rock's name, when it has one. A piece of a rock gets none (`broken_off`).
extern "C" fn hangs(list: Address, rock: Address) {
    let Some(x4s) = X4S_HANGS.get().filter(|_| !broken_off::is_piece()) else { return }; // it is there: see `makes`
    let name = if gate::on_frame_thread() { AT_ROCK.get() } else { 0 };
    if name == 0 {
        return x4s(list, rock);
    }
    LIST.set(list);
    crystals::as_rolled(|| launched::drawn(crystals_word(name), || x4s(list, rock)));
}

/// X4's list of crystals; NULL: it has not hung any yet.
pub(super) fn list() -> Address {
    LIST.get()
}

/// X4 hangs a crystal on `rock`. With no `place` it looks for one on the rock's body, which this PC may have alone: `rock` is
/// noted.
extern "C" fn hangs_at(rock: Address, which: Address, words: Address, more: f64, place: Address) {
    let Some(x4s) = X4S_PLACES.get() else { return }; // never: see `makes`
    let is_here = gate::on_frame_thread();
    let name = if is_here { AT_ROCK.get() } else { 0 };
    if !place.is_null() || name == 0 && !(is_here && HAS_PLACE.get().is_some()) {
        return x4s(rock, which, words, more, place);
    }
    if name != 0 {
        return owes((runtime_of(rock), name));
    }
    let mut found = Place::STRAIGHT;
    let seeks = image::address(SEEKS).as_c_fn::<SeeksFn>().expect("strewn: X4's own function");
    let has_place = (0..RAYS).any(|_| seeks(rock, &raw mut found, 0) != 0);
    HAS_PLACE.set(Some(has_place));
    if has_place {
        x4s(rock, which, words, more, Address::new((&raw const found).expose_provenance()));
    }
}

/// The random word for the places a miner shoots at on the rock with the key `key`, whenever and wherever they are made.
pub(super) fn nodes_word(key: u64) -> u64 {
    lockstep::seed(SHOT_AT, 0, key, 0, 0, 0)
}

/// The live `rock` has the name code made of `key` from now on, the same on every PC. The one it had; None: it has none.
pub(super) fn spelled(rock: Address, key: u64) -> Option<[u8; numbers::SPELLED]> {
    if !launched::has_code(rock) {
        count(&CODELESS);
        return None;
    }
    let at = rock.offset(ship::proposed::OBJECT_CODE);
    let before = at.load_plain::<[u8; numbers::SPELLED]>();
    at.store_plain(numbers::by_key(key));
    count(&CODED);
    Some(before)
}

/// X4 gives `rock` the places a miner shoots at.
extern "C" fn nodes(rock: Address) {
    let Some(x4s) = X4S_NODES.get() else { return }; // never: see `makes`
    if !is_ours() {
        return x4s(rock);
    }
    let key = if gate::on_frame_thread() { leave::key_by_all(runtime_of(rock)) } else { None };
    let Some(key) = key else {
        count(&NODES_X4S);
        return x4s(rock);
    };
    let sector = local::sector_key(rock.value());
    if holds(sector) || rock_ore::holds_back(decides(sector), || rock_ore::told(key).is_some()) {
        return; // X4 asks for them again with the rock's next step
    }
    count(&WITH_NODES);
    let before = spelled(rock, key);
    let back = || {
        if let Some(own) = before {
            rock.offset(ship::proposed::OBJECT_CODE).store_plain(own);
        }
    };
    guard::finally(|| launched::drawn(nodes_word(key), || x4s(rock)), back);
    rock_ore::marked(rock, key);
}

/// `object` is a place a miner shoots at.
pub(super) fn is_shot_at(object: Address) -> bool {
    object.read::<Address>() == Some(image::address(mining_node::global::VTABLE.rva))
}

/// Every PC, in the step a sector with the `objects` opens: the places a miner shoots at end there, as if nobody were near.
pub(super) fn ends_shot_at(objects: &[Cell<u64>]) {
    let Some(now) = time_now().filter(|_| is_ours()) else { return };
    let kill = component::function::KILL.as_c_fn::<KillFn>();
    let as_is = leave::is_as_is();
    leave::as_is(true); // no record tells it: every PC does it by itself
    let end = || {
        let all = objects.iter().filter_map(|own| registry::find(own.get()).map(Address::of));
        for own in all.filter(|&own| is_shot_at(own)) {
            local::by_some(|| kill(own, NOBODY_NEAR, Address::NULL, now));
            count(&SHOT_AT_ENDED);
        }
    };
    guard::finally(end, || leave::as_is(as_is));
}

/// The live `rock` has a body.
fn has_body(rock: Address) -> bool {
    let own = rock.load_plain::<Address>().offset(HAS_BODY).load_plain::<Address>();
    own.as_c_fn::<HasBodyFn>().expect("strewn: a function of a rock")(rock, rock, 0) != 0
}

/// `rock` is to get a crystal as soon as it has a body.
pub(super) fn owes(rock: (u64, u64)) {
    let count_now = OWED_COUNT.load(Relaxed);
    match OWED.get(count_now) {
        Some(free) => {
            free.set(rock);
            OWED_COUNT.store(count_now + 1, Relaxed);
        }
        None => count(&UNHUNG),
    }
}

/// The rocks of sectors that have opened in the last steps, which had no crystal here then: their runtime IDs and names.
static WITHOUT: [Cell<(u64, u64)>; 1024] = [const { Cell::new((0, 0)) }; 1024];
/// How many.
static WITHOUT_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Until this step they are looked at.
static WITHOUT_UNTIL: AtomicU64 = AtomicU64::new(0);
/// So many steps behind an opening a rock near a player has its body on every PC.
const WITHOUT_STEPS: u64 = 200;
/// Crystals hung on them.
static HUNG_LATE: AtomicU64 = AtomicU64::new(0);

/// Every PC, in step `tick`, in which a sector with the `objects` opens: a rock among them that goes by its place and has no crystal
/// here may have one on another PC (`last_word`). It gets what it is to have by its name as soon as it has a body.
pub(super) fn opens_without(tick: u64, objects: &[Cell<u64>]) {
    if !is_ours() || !last_word::is_on() {
        return;
    }
    for runtime in objects.iter().map(Cell::get) {
        let Some(rock) = registry::find(runtime).map(Address::of).filter(|&own| region_things::is_rock(own))
        else {
            continue;
        };
        let name = leave::key_by_all(runtime).filter(|&name| world_created::is_by_place(name));
        let Some(name) = name.filter(|&name| !crystals::is_gone(name)) else { continue };
        if !lies(rock) || crystals::is_aboard(rock) || crystals::on(rock).is_some() {
            continue;
        }
        let many = WITHOUT_COUNT.load(Relaxed);
        match WITHOUT.get(many) {
            Some(free) => {
                free.set((runtime, name));
                WITHOUT_COUNT.store(many + 1, Relaxed);
            }
            None => count(&UNHUNG),
        }
    }
    WITHOUT_UNTIL.store(tick + WITHOUT_STEPS, Relaxed);
}

/// Behind step `tick`: those of them that have a body by now get their crystals.
fn hangs_late(tick: u64) {
    let many = WITHOUT_COUNT.load(Relaxed);
    if many == 0 {
        return;
    }
    let before = HUNG.load(Relaxed);
    let is_over = tick > WITHOUT_UNTIL.load(Relaxed);
    let left = if is_over { 0 } else { still(&WITHOUT[..many], is_hung) };
    WITHOUT_COUNT.store(left, Relaxed);
    HUNG_LATE.fetch_add(HUNG.load(Relaxed) - before, Relaxed);
}

/// Of `all` those stay that `is_over` does not say are done with, in front: how many.
pub(super) fn still(all: &[Cell<(u64, u64)>], mut is_over: impl FnMut((u64, u64)) -> bool) -> usize {
    let mut left = 0;
    for own in all.iter().map(Cell::get) {
        if !is_over(own) {
            all[left].set(own);
            left += 1;
        }
    }
    left
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_sl_hung", HUNG_LATE.load(Relaxed));
}

/// Those that `is_over` says are done with are noted no longer.
pub(super) fn owed(mut is_over: impl FnMut((u64, u64)) -> bool) {
    let mut left = 0;
    for at in 0..OWED_COUNT.load(Relaxed) {
        let own = OWED[at].get();
        if !is_over(own) {
            OWED[left].set(own);
            left += 1;
        }
    }
    OWED_COUNT.store(left, Relaxed);
}

/// The rock has its crystal now, or is to have none, or is no longer there. False: it has no body yet or no place for one, or its
/// sector stands still.
fn is_hung((runtime, name): (u64, u64)) -> bool {
    let Some(rock) = registry::find(runtime).map(Address::of).filter(|&own| lies(own)) else { return true };
    if crystals::is_gone(name) {
        crystals::hung(rock, name); // somebody mined it: one that is here nevertheless ends
        return true;
    }
    let sector = local::sector_key(rock.value());
    if crystals::is_aboard(rock) {
        crystals::has_none(sector, name);
        return true;
    }
    if crystals::on(rock).is_some() {
        crystals::hung(rock, name); // X4 hung it with the rock, at a place of its kind: that needs no body
        crystals::watches((runtime, name));
        return true;
    }
    // Where players meet, a sector that is handed over flies on, and needs its crystals to be found alike.
    if turns::is_still(sector) && !turns::is_played(sector) || !has_body(rock) {
        return false;
    }
    let Some(x4s) = X4S_HANGS.get() else { return true };
    let list = LIST.get();
    // Each PC in its own step: with its own numbers, and nobody's scripts hear of it. It is not noted once more.
    let mut is_placed = true;
    launched::quietly(Address::NULL, || {
        SHARED.fetch_add((!local::is_own_now()).into(), Relaxed);
        let run = || as_rock(0, || launched::drawn(crystals_word(name), || x4s(list, rock)));
        HAS_PLACE.set(Some(true));
        guard::finally(
            || crystals::as_rolled(run),
            || {
                is_placed = HAS_PLACE.get() != Some(false);
                HAS_PLACE.set(None);
            },
        );
    });
    if !is_placed {
        count(&NO_PLACE);
        return false;
    }
    if crystals::on(rock).is_some() {
        count(&HUNG);
    }
    crystals::hung(rock, name);
    crystals::watches((runtime, name));
    true
}

/// The same in a step between two looks. False: its sector has no owner, and all PCs hang it in one step.
fn is_hung_soon((runtime, name): (u64, u64)) -> bool {
    let sector = registry::find(runtime).map_or(0, |rock| local::sector_key(Address::of(rock).value()));
    let before = HUNG.load(Relaxed);
    let is_over = decides(sector) != Decides::Everyone && is_hung((runtime, name));
    HURRIED.fetch_add(HUNG.load(Relaxed) - before, Relaxed);
    is_over
}

/// This PC has made a rock in step `tick` that a record brought: it gets its crystal as soon as it has a body.
pub(super) fn hurries(tick: u64) {
    HURRIES.store(tick + LOOKS_EVERY, Relaxed);
}

/// Which rocks without a crystal are looked at behind a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Looks {
    /// All of them.
    AtAll,
    /// Those in a sector with an owner: a record has brought one just now.
    AtOwned,
    /// None.
    AtNone,
}

/// See `Looks`: behind step `tick`, when a record has brought a rock and is to hurry `until` then.
pub(super) fn looks(tick: u64, until: u64) -> Looks {
    if tick.is_multiple_of(LOOKS_EVERY) {
        Looks::AtAll
    } else if tick < until {
        Looks::AtOwned
    } else {
        Looks::AtNone
    }
}

/// The random word of the rock with the name `name`, on every PC the same one, whoever makes it.
pub(super) fn word_of(name: u64) -> u64 {
    lockstep::seed(DOMAIN, 0, name, 0, 0, 0)
}

/// The step it is. A unit test has none.
fn now() -> u64 {
    if cfg!(test) { 0 } else { gate::tick() }
}

/// Every PC, in the step the sector with the key `sector` opens.
pub(super) fn opens(sector: u64) {
    let now = now();
    let free = OPENED.iter().find(|own| own.get().0 == sector || own.get().1 <= now);
    if let Some(own) = free.or_else(|| OPENED.iter().min_by_key(|own| own.get().1)) {
        own.set((sector, now + SETTLES));
    }
}

/// See `SETTLES`.
pub(super) fn has_just_opened(sector: u64) -> bool {
    OPENED.iter().any(|own| own.get().0 == sector && now() < own.get().1)
}

/// See `HOLDS`.
pub(super) fn holds(sector: u64) -> bool {
    OPENED.iter().any(|own| own.get().0 == sector && now() + SETTLES < own.get().1 + HOLDS)
}

/// X4's store of rocks, at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Store(pub(super) Address);

impl Store {
    /// Where X4 has it, by the two instructions that name it. None: they are not as known.
    fn find() -> Option<Self> {
        let code = image::address(EMPTIES);
        let named = |(at, begins): (usize, [u8; 3])| {
            let own = code.offset(at);
            let is_so = own.read::<[u8; 3]>() == Some(begins);
            let far = own.offset(begins.len()).read::<i32>().filter(|_| is_so)?;
            Some(own.offset(LENGTH).value().wrapping_add_signed(far as isize))
        };
        let (first, store) = named(READS_FIRST).zip(named(NAMES_STORE))?;
        (first == store + FIRST).then(|| Self(Address::new(store)))
    }

    /// How many lie there.
    pub(super) fn holds(self) -> u64 {
        self.0.offset(HOW_MANY).load_plain::<u64>()
    }

    /// The first there that is not of a kind before `kind`; the store's own place: none.
    fn first_of(self, kind: usize) -> Address {
        let word = |own: Address, at: usize| own.offset(at).load_plain::<Address>();
        let (mut at, mut first) = (word(self.0, ROOT), self.0);
        while !at.is_null() {
            let is_before = word(at, KIND).value() < kind;
            first = if is_before { first } else { at };
            at = word(at, if is_before { BEHIND } else { BEFORE });
        }
        first
    }

    /// The one behind `own`; the store's own place: none.
    fn next_to(own: Address) -> Address {
        let word = |own: Address, at: usize| own.offset(at).load_plain::<Address>();
        let mut below = word(own, BEHIND);
        if !below.is_null() {
            while !word(below, BEFORE).is_null() {
                below = word(below, BEFORE);
            }
            return below;
        }
        let (mut own, mut above) = (own, word(own, ABOVE));
        while word(above, BEFORE).value() != own.value() {
            (own, above) = (above, word(above, ABOVE));
        }
        above
    }

    /// What lies there of the kind `kind`, in X4's order: where the store says which thing it is.
    pub(super) fn of_kind(self, kind: usize) -> impl Iterator<Item = Address> {
        let is_one = move |own: &Address| {
            own.value() != self.0.value() && own.offset(KIND).load_plain::<usize>() == kind
        };
        let first = Some(self.first_of(kind)).filter(is_one);
        iter::successors(first, move |&own| Some(Self::next_to(own)).filter(is_one))
            .map(|own| own.offset(THING))
    }

    /// `thing` lies there.
    fn has(self, thing: Address) -> bool {
        let kind = thing.offset(component::MACRO).load_plain::<usize>();
        self.of_kind(kind).any(|own| own.load_plain::<Address>().value() == thing.value())
    }

    /// `thing` is the first there of the kind `kind` that X4 would give (`is_given`). False: it does not lie there so.
    pub(super) fn puts_first(self, thing: Address, kind: usize, is_given: impl Fn(Address) -> bool) -> bool {
        let is_it = |own: &Address| own.load_plain::<Address>().value() == thing.value();
        let first = self.of_kind(kind).find(|own| is_given(own.load_plain::<Address>()));
        let its_own = self.of_kind(kind).find(is_it).filter(|_| is_given(thing));
        if let Some((first, own)) = first.zip(its_own) {
            own.store_plain(first.load_plain::<Address>());
            first.store_plain(thing);
        }
        its_own.is_some()
    }

    /// The root, the first and how many are from now on these; those before.
    fn turn(self, to: [u64; 3]) -> [u64; 3] {
        let words = [ROOT, FIRST, HOW_MANY].map(|at| self.0.offset(at));
        let before = words.map(|word| word.load_plain::<u64>());
        words.into_iter().zip(to).for_each(|(word, own)| word.store_plain::<u64>(own));
        before
    }

    /// `run` finds nothing in the store; behind it everything lies there as before.
    pub(super) fn shut<R: Default>(self, run: impl FnOnce() -> R) -> R {
        let before = self.turn([0, self.0.value() as u64, 0]);
        guard::finally(run, || _ = self.turn(before))
    }
}

/// X4 is to work out what is asked for here in a game whose sectors have owners.
fn is_ours() -> bool {
    super::requested() && gate::boot_phase() == 3
}

/// X4 makes a rock, or a wreck, of `field` in `zone`.
extern "C" fn makes(field: Address, to: Address, known: Address, zone: Address, way: u64) -> Address {
    let Some(x4s) = X4S_MAKES.get() else { return to }; // never: it is there before our place is
    let run = || x4s(field, to, known, zone, way);
    if zone.is_null() || !is_ours() {
        return run();
    }
    if !gate::on_frame_thread() {
        count(&ASIDE);
        return run();
    }
    if local::is_written() {
        count(&OWN); // a record brings it (`region_things`): it has its name and its dice from there
        return run();
    }
    let now = name_of(field, known);
    let name = now.map(was);
    if name.is_some_and(is_there) {
        count(&THERE);
        if let Some((now, name)) = now.zip(name).filter(|(now, name)| now != name) {
            notes(now, name); // the cell says so still
        }
        to.store_plain(Address::NULL); // as when there is no room for it
        return to;
    }
    // A miner of this PC's own sector gets what X4 has for it: the others hear of that one.
    let is_miners = || {
        (trade::script().is_some() || offered::is_looking())
            && decides(local::sector_key(zone.value())) == Decides::Here
    };
    if name.is_some_and(crystals::is_used_up) && !is_miners() {
        count(&USED_UP);
        if let Some((now, name)) = now.zip(name).filter(|(now, name)| now != name) {
            notes(now, name); // as above
        }
        to.store_plain(Address::NULL);
        return to;
    }
    if name.is_some() && super::cells_anew::waits(zone) {
        to.store_plain(Address::NULL);
        return to;
    }
    // Its record is what X4 rolled, and not how a rock came back.
    let rolled = name.filter(|_| name == now);
    if let Some(time) = rolled.and_then(|_| ahead::now()) {
        spun::evens(known, time);
    }
    let said = rolled.map(|_| spun::words(known));
    let kept = name.and_then(kept);
    // What had a number all PCs share, and is gone for good, goes by its place now, as any other.
    let is_gone = kept.is_none() && name.is_some_and(|own| !world_created::is_by_place(own));
    let name = if is_gone { now } else { name };
    let run = || brings_out(kept, run);
    let sector = local::sector_key(zone.value());
    let named = || match name {
        Some(name) => launched::drawn(word_of(name), || _ = run()),
        None => _ = run(),
    };
    as_rock(name.unwrap_or(0), || {
        match fallen::how(true, true, decides(sector) != Decides::Everyone, local::is_own_now()) {
            How::Put => {
                count(&PUT);
                let nth = OWN.fetch_add(1, Relaxed);
                let word = || lockstep::seed(DOMAIN, gate::tick(), sector, nth, 0, 0);
                local::of_thing(zone.value(), || {
                    launched::drawn(name.map_or_else(word, word_of), || _ = run())
                });
            }
            How::Own => {
                count(&OWN);
                named();
            }
            _ if has_just_opened(sector) => {
                count(&FRESH);
                local::by_some(named);
            }
            _ => {
                count(&COMMON);
                let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sector, 0, 0, 0);
                SUM.store(sum, Relaxed);
                if rolled.is_some() {
                    spun::counts(known, sector);
                }
                named();
            }
        }
    });
    let thing = to.load_plain::<Address>();
    if !thing.is_null() && (trade::script().is_some() || offered::is_looking()) {
        region_things::looked_for(thing);
    }
    if let Some(kept) = kept.filter(|_| !thing.is_null()) {
        _ = is_out(kept, thing);
        return to; // it has its number
    }
    if let Some(name) = name.filter(|_| !thing.is_null()) {
        if world_created::name(runtime_of(thing), name) {
            count(&NAMED);
            if let Some(said) = said {
                spun::keeps(name, said, |own| leave::here(own).is_none());
            }
            let parent = thing.offset(component::PARENT.offset).load_plain::<Address>();
            let lies_in =
                Some(parent).filter(|own| !own.is_null()).map(runtime_of).and_then(leave::key_by_all);
            world_created::says(thing, name, lies_in.unwrap_or(0));
            _ = spelled(thing, name);
            rock_ore::made(thing, name);
            crystals::made(thing, name);
        } else {
            count(&UNNAMED);
        }
    }
    to // where X4 was to write its answer it says it, too
}

/// X4 wants a rock of the kind `kind` for `field`.
extern "C" fn takes(field: Address, to: Address, kind: Address) -> Address {
    let Some(x4s) = X4S_TAKES.get() else { return to }; // never: see `makes`
    let kind = broken_off::instead(kind);
    let run = || x4s(field, to, kind);
    let store = STORE.get().filter(|_| is_ours() && gate::on_frame_thread());
    let Some((store, many)) = store.map(|store| (store, store.holds())).filter(|&(_, many)| many != 0) else {
        return run();
    };
    KEPT.fetch_max(many, Relaxed);
    let is_given =
        |own: Address| !lies(own) && own.component().and_then(|own| own.is_class(GIVEN)) == Some(true);
    let wanted = Some(WANTED.get()).filter(|&own| own != 0).and_then(registry::find).map(Address::of);
    if wanted.is_some_and(|own| store.puts_first(own, kind.value(), is_given)) {
        return run();
    }
    count(&ANEW);
    store.shut(run)
}

/// Our ways there are written, and X4's places reach them.
fn aim() -> bool {
    let aim_entries = |page: CodePage<4096>| {
        SITES.iter().zip(&FACTS).zip(0..).all(|((site, fact), nth)| {
            site.aim_entry(fact, c"sector_owner_strewn", page.address_at(nth * EACH));
            site.aimed()
        })
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(&FACTS[0], aim_entries)) else { return false };
    PAGE.set(Some(page));
    let back = |rva: u32, head: &[u8]| image::address(rva).offset(head.len());
    let written = page.write(|to| {
        to.jump(0, Code::of(makes as MakesFn))
            && to.trampoline(BACK, &MAKES_HEAD, back(MAKES, &MAKES_HEAD))
            && to.jump(EACH, Code::of(takes as TakesFn))
            && to.trampoline(EACH + BACK, &TAKES_HEAD, back(TAKES, &TAKES_HEAD))
            && to.jump(2 * EACH, Code::of(hangs as HangsFn))
            && to.trampoline(2 * EACH + BACK, &HANGS_HEAD, back(HANGS, &HANGS_HEAD))
            && to.jump(3 * EACH, Code::of(hangs_at as PlacesFn))
            && to.trampoline(3 * EACH + BACK, &PLACES_HEAD, back(PLACES, &PLACES_HEAD))
            && to.jump(4 * EACH, Code::of(nodes as NodesFn))
            && to.trampoline(4 * EACH + BACK, &NODES_HEAD, back(NODES, &NODES_HEAD))
    });
    X4S_MAKES.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<MakesFn>()));
    X4S_TAKES.set(page.address_at(EACH + BACK).and_then(|own| own.as_c_fn::<TakesFn>()));
    X4S_HANGS.set(page.address_at(2 * EACH + BACK).and_then(|own| own.as_c_fn::<HangsFn>()));
    X4S_PLACES.set(page.address_at(3 * EACH + BACK).and_then(|own| own.as_c_fn::<PlacesFn>()));
    X4S_NODES.set(page.address_at(4 * EACH + BACK).and_then(|own| own.as_c_fn::<NodesFn>()));
    let are_known = X4S_MAKES.get().is_some()
        && X4S_TAKES.get().is_some()
        && X4S_HANGS.get().is_some()
        && X4S_PLACES.get().is_some()
        && X4S_NODES.get().is_some();
    written && are_known && aim_entries(page)
}

/// The places are ours: all, or none.
fn install() -> bool {
    STORE.set(
        [MAKES, TAKES, EMPTIES, HANGS, PLACES, SEEKS, NODES]
            .into_iter()
            .all(image::mapped)
            .then(Store::find)
            .flatten(),
    );
    if STORE.get().is_none() || !aim() {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_in = SITES.iter().all(|site| site.installed() || site.install());
    if !is_in {
        take_out();
    }
    frozen.thaw();
    is_in
}

/// X4's bytes back, while the other threads stand. False: somebody else's stand there.
fn take_out() -> bool {
    SITES.iter().filter(|site| site.installed()).fold(true, |ok, site| site.restore() && ok)
}

/// At the start of a step, on the frame thread: the places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// Behind step `tick`, on the frame thread: rocks that have a body by now get their crystals.
pub(super) fn go(tick: u64) {
    let looks = looks(tick, HURRIES.load(Relaxed));
    if looks != Looks::AtNone && is_ours() && !LIST.get().is_null() {
        owed(if looks == Looks::AtAll { is_hung } else { is_hung_soon });
        if looks == Looks::AtAll {
            hangs_late(tick);
        }
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_out = take_out();
    frozen.thaw();
    is_out
}

/// Rocks may take shared numbers on this PC alone, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_ro_straight", STRAIGHT.load(Relaxed));
    row.u64("sown_ro_shared", SHARED.load(Relaxed));
}

/// The part of the `PERF_LATEST` row: each PC's own.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ro_nodes", WITH_NODES.load(Relaxed));
    row.u64("sown_ro_nodes_x4s", NODES_X4S.load(Relaxed));
    row.u64("sown_ro_shot_at", SHOT_AT_ENDED.load(Relaxed));
    row.u64("sown_ro_coded", CODED.load(Relaxed));
    row.u64("sown_ro_codeless", CODELESS.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row: each PC's own.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ro_out", OUT.load(Relaxed));
    row.u64("sown_ro_not_out", NOT_OUT.load(Relaxed));
    row.u64("sown_ro_forgot", FORGOTTEN.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row: each PC's own.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ro_hurried", HURRIED.load(Relaxed));
}

/// The part of the `PERF_NOW` row: each PC's own.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ro_no_place", NO_PLACE.load(Relaxed)).u64("sown_ro_used_up", USED_UP.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ro_own", OWN.load(Relaxed));
    row.u64("sown_ro_put", PUT.load(Relaxed));
    row.u64("sown_ro_common", COMMON.load(Relaxed));
    row.hex_u64("sown_ro_sum", SUM.load(Relaxed));
    row.u64("sown_ro_aside", ASIDE.load(Relaxed));
    row.u64("sown_ro_anew", ANEW.load(Relaxed));
    row.u64("sown_ro_kept", KEPT.load(Relaxed));
    row.u64("sown_ro_named", NAMED.load(Relaxed));
    row.u64("sown_ro_unnamed", UNNAMED.load(Relaxed));
    row.u64("sown_ro_there", THERE.load(Relaxed));
    row.u64("sown_ro_back", BACK_AGAIN.load(Relaxed));
    row.u64("sown_ro_fresh", FRESH.load(Relaxed));
    row.u64("sown_ro_hung", HUNG.load(Relaxed));
    row.u64("sown_ro_owed", OWED_COUNT.load(Relaxed) as u64);
    row.u64("sown_ro_unhung", UNHUNG.load(Relaxed));
    region_things::near_fields(row);
}

/// What C tells (determinism/attention/region_camera): three numbers at `pos`.
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown rock_back(store: Address, field: Address, object: Address, pos: Address, chunk: i32) = {
        super::came_back(store, field, object, chunk, pos.load_plain::<[f32; 3]>());
    } }
}
