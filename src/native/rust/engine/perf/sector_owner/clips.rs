//! THE PEOPLE NEAR A PLAYER BEGIN THEIR RESTING CLIP ANEW, on every PC in the same step, when their sector is everybody's
//! again. In a sector one PC works out for all, X4 gives somebody a body where a player is near, and what the body does then
//! is each PC's own: which of the clips it rests in, how far that is, when the next one is due. Where the others come, too,
//! their X4 makes these bodies later. Nobody hears of that until a script every PC runs sends such a person off: X4 lets the
//! clip end first, and then they walk off, on one PC sooner than on the other.
//! MEASURED (near10-meet): the sector opened at 2,205 with fourteen such people, each with a body on both PCs and in another
//! clip or at another point of it. In 2,208 a script sent them off, and at 2,277 the worlds parted.
//!
//! So before the list of these people goes (`persons::ends`), each who has a body for all and does not walk gets what X4
//! gives somebody a player comes near to: a body where there is none, the times its next move goes by, and the resting clip of
//! the place it is at, which begins at once. Each has a random word of their own, made of the step and their key.
//! What it costs: whoever is near a player when another one comes begins their clip once more, one time.
//! `sown_cp` counts them, `_walks` those told to walk, who are left alone, and `_sum` is made of both: the same on every PC.
//! Each PC's own: `_bare`, those without a body here, `_apart`, those who stand elsewhere or in another thing here than they
//! were told, `_gone_on`, those who walk here though they were told to stand (they go on, and begin their clip when they stand on
//! every PC: `underway`), and `_failed`, those without such a clip: the goal of that one is 0.
//! Who walks at that moment, and who is on a ship that crosses, begins it when their way has ended (`arrives`, `underway`).
//!
//! AND THEY STAND WHERE THEY WERE TOLD TO, to the last bit, on every PC: the body turns and shifts who stands, too, by each PC's own
//! clock. MEASURED (docks12-floor1, 0512; -pilot1, -guest2 and test-meets-0512 the same): the ship a player was aboard was otherwise in
//! seven of eight looks at a sector two players met in, in nothing but where its things stand. Each put made that alike until the
//! next look, and in none of these games was another ship so. INFERENCE: these people; in -pilot1 the row of a put names one who
//! walked. So a look leaves out where they stand (own_snap/sums.h, `own_snap_people_out`, `sown_su_people`), and here every PC puts
//! all who were told of, with a body for all or none, where they were told last: a centimetre off at most on their teller's PC.
//! `sown_cp_laid` counts them; above 0 it says that this stands. Whoever is elsewhere here is put there (`unseen::stands`).
//! `_unlaid` are those who could not be: whom something moves, whom a script has just sent
//! off, or who was told to be in what is no room. The goal is 0. `_leaning` are those laid who do not stand upright: only the way
//! they look is told, so the rest of how they are turned is each PC's own. The goal is few. All three are each PC's own. (Found by
//! share-audit, 27 Dec, READING.)
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::npc;
use x4::{Address, Row, gate, image, lockstep, mem, registry};

use super::events::count;
use super::persons::{self, BODY, Person};
use super::{built, leave, near_row, unseen};

/// X4 makes a person's body, if it has none, or notes when it is due to move next.
type OfPersonFn = extern "C" fn(Address);
/// X4's answer about a kind of person, or about the place a person is at.
type AskFn = extern "C" fn(Address) -> Address;
/// X4 begins with a clip: the body, what kind of clip, the words of the place, whether the one before may end first, whether
/// none that fits is no fault, all clips of such a person, whether there is a way over to it. The lowest byte: it does.
type ClipFn = extern "C" fn(Address, *const Kind, Address, u8, u8, Address, u8) -> u64;

/// Where these stand (9.00): the body,
const MAKES: u32 = npc::proposed::function::START_ANIMATION.rva;
/// the times,
const STAMPS: u32 = npc::proposed::function::STAMP_ANIMATION_TIMES.rva;
/// the end of the body with all it does, as X4 has it when nobody is near any more,
const TAKES: u32 = 0x37_9af0;
/// what X4 knows of such people,
const KNOWS: u32 = 0x7a_8920;
/// the words of the place,
const WORDS: u32 = 0x55_b7e0;
/// the clip,
const BEGINS: u32 = 0x37_de70;
/// and what moves a person along a way, if they are on one: X4 only looks.
const ON_A_WAY: u32 = 0x5a_3d50;
/// The end begins as the body does, so 32 bytes of it are asked for, none of which names a place.
const TAKES_WITH: &CStr = c"510dff35ac6bd1adc304c8f162e1757c32a445d3168ca8252d7013580c3d67a1";
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 6] = [
    (MAKES, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (STAMPS, c"666d7483c0c4645a9bd6d97e8d5fa21d8296ea0c8acec59e7aa14472c149c4be"),
    (KNOWS, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
    (WORDS, c"f3c0fcb4302cc98ef2ee3fa564fb51da3f2c382daa33bee7ab3378958ab035cf"),
    (BEGINS, c"595e9bd21e54b23aca6a90703cc70b370d3714d2dd0287c409aa4a03d4c22105"),
    (ON_A_WAY, c"57cfe8231f99a06fe75ee0b5ef6363f312766f429b74bc2a395299d690433480"),
];

/// In a person: what kind of person it is,
const PERSON_KIND: usize = 0x60;
/// and marks, one of which says that the place has no say in the clip.
const MARKS: usize = 0x3d0;
/// See `MARKS`.
const WITHOUT_PLACE: u8 = 0x40;
/// In what moves a person along a way: the runtime ID of what its end is in; 0: there is no way any longer. X4 begins with it
/// (0x571450) and takes it away with the end (0x572640), also when it finds no way or nobody is near any more. The rest may stay.
const GOAL: usize = 0xf0;
/// Where in there it ends, and how one is turned then: the place first.
const GOAL_AT: usize = 0x100;
/// In what X4 knows of such people: all their clips.
const CLIPS: usize = 0x6e0;

/// A kind of clip, as X4 names it.
#[repr(C)]
pub(super) struct Kind {
    /// The name as a number,
    pub(super) number: u64,
    /// the name,
    pub(super) name: [u8; 16],
    /// how long it is,
    pub(super) length: u64,
    /// and for how many letters there is room.
    pub(super) room: u64,
}

/// Whoever stands or sits and does nothing.
pub(super) static RESTS: Kind =
    Kind { number: 0x320c_53dc_6fb7_60ff, name: *b"idle\0\0\0\0\0\0\0\0\0\0\0\0", length: 4, room: 15 };

/// The random word's part that says what it is for, "X4LCLIPS".
const DOMAIN: u64 = 0x5834_4c43_4c49_5053;

/// People who began anew: the same on every PC,
static ALL: AtomicU64 = AtomicU64::new(0);
/// those told to walk: the same,
static WALKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of both: the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those who had no body here,
static BARE: AtomicU64 = AtomicU64::new(0);
/// stood elsewhere here,
static APART: AtomicU64 = AtomicU64::new(0);
/// walked here,
static GONE_ON: AtomicU64 = AtomicU64::new(0);
/// or have no such clip.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// Those put where they were told to stand,
static LAID: AtomicU64 = AtomicU64::new(0);
/// those of them who lean,
static LEANING: AtomicU64 = AtomicU64::new(0);
/// and those who were not put there: see the head.
static UNLAID: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &WALKS, &SUM, &BARE, &APART, &GONE_ON, &FAILED, &LAID, &LEANING, &UNLAID]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The live `person` has no body any longer. X4 makes a new one when somebody comes near.
pub(super) fn ends(person: Address) {
    function::<OfPersonFn>(TAKES)(person.offset(npc::BODY));
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    let is_end =
        image::mapped(TAKES) && mem::hash_ok_at(image::address(TAKES).as_c().cast_const(), 32, TAKES_WITH);
    is_end
        && CALLED.iter().all(|&(rva, digest)| {
            image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
        })
}

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("clips: one of X4's functions")
}

/// X4 has the live `person` on a way here: from the moment a script sends them off until they are at its end. X4 tells the scripts
/// of that with its next events.
pub(super) fn has_way(person: Address) -> bool {
    let moves = function::<AskFn>(ON_A_WAY)(person);
    !moves.is_null() && moves.offset(GOAL).load_plain::<u64>() != 0
}

/// What the way of the live `person` ends in, its runtime ID, and where in there; None: they are on none.
pub(super) fn goal_of(person: Address) -> Option<(u64, [f32; 3])> {
    has_way(person).then(|| {
        let moves = function::<AskFn>(ON_A_WAY)(person);
        (moves.offset(GOAL).load_plain::<u64>(), moves.offset(GOAL_AT).load_plain::<[f32; 3]>())
    })
}

/// The live `person` rests anew, as if a player had just come near. Whether X4 has a clip for it.
fn rests(person: Address) -> bool {
    function::<OfPersonFn>(MAKES)(person);
    function::<OfPersonFn>(STAMPS)(person);
    let has_place = person.offset(MARKS).load_plain::<u8>() & WITHOUT_PLACE == 0;
    let words = if has_place { function::<AskFn>(WORDS)(person) } else { Address::NULL };
    let known = function::<AskFn>(KNOWS)(person.offset(PERSON_KIND).load_plain::<Address>());
    let body = person.offset(npc::BODY);
    function::<ClipFn>(BEGINS)(body, &raw const RESTS, words, 0, 0, known.offset(CLIPS), 1) & 0xff != 0
}

/// Every PC in the same step, before `persons::ends`: the sector `sector` is everybody's again.
pub(super) fn opens(sector: u64) {
    for (runtime, told) in persons::told_in(sector) {
        lays(runtime, told);
    }
    for (runtime, told) in persons::with_bodies(sector) {
        let key = leave::key_by_all(runtime).unwrap_or(0);
        let how = lockstep::mix(key ^ u64::from(told.walks()));
        SUM.fetch_add(lockstep::mix(how ^ gate::tick()), Relaxed);
        count(if told.walks() { &WALKS } else { &ALL });
        begins(runtime, key, told);
    }
}

/// Every PC in the same step: the way of the person `runtime`, who was `told` so last, has ended, and from now on each PC asks its
/// own (`underway`).
pub(super) fn arrives(runtime: u64, told: Person) {
    let key = leave::key_by_all(runtime).unwrap_or(0);
    SUM.fetch_add(lockstep::mix(lockstep::mix(key) ^ gate::tick()), Relaxed);
    count(&ALL);
    lays(runtime, told);
    if told.state & BODY != 0 {
        begins(runtime, key, told); // who came to the end out of sight has none
    }
}

/// The person `runtime` with this ID here.
fn person_of(runtime: u64) -> Option<Address> {
    registry::find(runtime).map(Address::of).filter(|&own| persons::is_person(own))
}

/// Every PC in the same step: the person `runtime` stands where they were `told` to. Who was told to walk does so when their way has
/// ended (`arrives`).
pub(super) fn lays(runtime: u64, told: Person) {
    let Some(person) = person_of(runtime).filter(|_| !told.walks()) else { return };
    // What was told may be older than their next way: then they are at the end of that here.
    let laid = if unseen::is_just_off(runtime) { None } else { unseen::stands(person, told) };
    near_row::laid(person, laid.is_some());
    match laid {
        Some(leans) => {
            count(&LAID);
            LEANING.fetch_add(leans.into(), Relaxed);
        }
        None => count(&UNLAID),
    }
}

/// The person `runtime` with the key `key`, who was `told` so, rests anew, unless they walk here or for all.
fn begins(runtime: u64, key: u64, told: Person) {
    let Some(person) = person_of(runtime) else { return };
    let here = persons::stands_now(person, told);
    for (is, counter) in [(here.is_bare, &BARE), (here.is_apart, &APART)] {
        counter.fetch_add(is.into(), Relaxed);
    }
    if here.walks && !told.walks() {
        count(&GONE_ON);
    }
    if here.walks || told.walks() {
        return;
    }
    if built::with_word(key, DOMAIN, || rests(person).into()) == 0 {
        count(&FAILED);
    }
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cp", ALL.load(Relaxed));
    row.u64("sown_cp_walks", WALKS.load(Relaxed));
    row.hex64("sown_cp_sum", SUM.load(Relaxed));
    row.u64("sown_cp_bare", BARE.load(Relaxed));
    row.u64("sown_cp_apart", APART.load(Relaxed));
    row.u64("sown_cp_gone_on", GONE_ON.load(Relaxed));
    row.u64("sown_cp_failed", FAILED.load(Relaxed));
    row.u64("sown_cp_laid", LAID.load(Relaxed));
    row.u64("sown_cp_leaning", LEANING.load(Relaxed));
    row.u64("sown_cp_unlaid", UNLAID.load(Relaxed));
}
