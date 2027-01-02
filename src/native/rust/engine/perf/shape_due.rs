//! A body's shape is looked at only when its time has come (`X4MP_SHAPE_DUE=2`, default `0`; `1` counts and compares;
//! `0/2`: client 1's, client 2's: a test's, every client gives the same answers).
//!
//! X4's physics step (0xba600) asks every body of a scene, twice a step, whether its compound shape must follow its
//! parts (0xbff80), also the bodies that never move. The answer is "no" until the body's own due time (holder +0x28)
//! has come. On the way to that "no" lie our detour of the entry (30 slots), X4's centre of mass, the object's key in
//! our 2 MiB table and X4's walk to the player's own object. Here the call in the step asks the due time first.
//!
//! The answer stays X4's, bit for bit. A body goes the whole way when the time has come, when our table has not
//! aligned its holder yet (its first question, and the first one after a join or a load forgot the table), when the
//! battle fixture or a dock keys it, when a lift carries it, when it is, holds or stands on the player's own object or
//! what another player on foot is aboard of (`shape_aboard`), and when a step is not an ordinary one.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, physics_body_record as record_at, shape_holder, thread_state, universe};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, tls};

use super::{ab, shape_aboard, v3_register};
use crate::determinism::physics::shape as body;

/// X4's update of one body's shape.
const UPDATE: u32 = 0xb_ff80;
/// The physics step's call of it.
static CALL: Fact = Fact::new(0xb_a83d, &[], None, UPDATE, SiteKind::Call, 0);
/// The update: the body's record, "whatever the time".
type Update = extern "C" fn(usize, u8);
/// An object's two body records.
const RECORDS: usize = 0x260;

/// Counts and compares: every body goes X4's way.
const COMPARE: u32 = 1;
/// The bodies whose time has not come are passed over.
const PASS: u32 = 2;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// X4's call is ours.
const ARMED: u32 = 1;
/// It is not: X4 does what it does.
const REFUSED: u32 = 2;
/// The call.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// Our patch of it.
static SITE: Site = Site::new();
/// Its jump to `asked` (kept across sessions).
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);

/// The most objects of the fixture (30 slots, 2 docks).
const KEYED: usize = 32;
/// The most parents looked at.
const DEPTH: usize = 24;

/// The step all bodies of one scene are asked in: the gate's step, the thread's game time (its bits), the player's own
/// object. MoveWorker only, like all that follows from it.
static WHEN: Cell<(u64, u64, usize)> = Cell::new((0, 0, 0));
/// Bodies may be passed over in it.
static OPEN: Cell<bool> = Cell::new(false);
/// The object that carries the player's own, and its parents: X4's walk.
static OWN: Cell<[usize; DEPTH]> = Cell::new([0; DEPTH]);
/// Their number, 0 none.
static OWN_COUNT: Cell<usize> = Cell::new(0);
/// The fixture's objects.
static FIXTURE: Cell<[usize; KEYED]> = Cell::new([0; KEYED]);
/// Their number.
static FIXTURE_COUNT: Cell<usize> = Cell::new(0);

/// Rows of two entries, a power of two: one row is one cache line.
const ROWS: usize = 4096;
/// The holders our table has aligned: record, holder, runtime ID, `tag`. MoveWorker only.
static ALIGNED: [[AtomicU64; 8]; ROWS] = [const { [const { AtomicU64::new(0) }; 8] }; ROWS];
/// Counts up when the table was forgotten: older entries are nothing.
static ROUND: AtomicU64 = AtomicU64::new(1);

/// Questions.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Passed over (compare: would have been).
static PASSED: AtomicU64 = AtomicU64::new(0);
/// Compare: X4 refreshed one that would have been passed over (must stay 0).
static WRONG: AtomicU64 = AtomicU64::new(0);

/// The switch, this client's part of it, read once: `COMPARE`, `PASS`, anything else is off.
fn mode() -> u32 {
    v3_register::read(c"X4MP_SHAPE_DUE", &MODE)
}

/// The part is asked for.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Frame thread, a step begins: X4's call is ours from the first one on.
pub(crate) fn step_begin() {
    if requested() && STATE.load(Relaxed) == UNTRIED {
        STATE.store(if take_over() { ARMED } else { REFUSED }, Relaxed);
    }
}

/// X4's call goes to `asked`; false: it was not X4's.
fn take_over() -> bool {
    if !image::mapped(CALL.rva) || !image::mapped(UPDATE) {
        return false;
    }
    SITE.aim_call(&CALL, c"shape_due", None);
    let near = || Stub::near(&CALL, Code::of::<Update>(asked), |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"shape_due", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// At the gate's stop: X4's call back, what is known forgotten; false when the call is not ours any more.
pub(crate) fn restore() -> bool {
    STATE.store(UNTRIED, Relaxed);
    ROUND.fetch_add(1, Relaxed);
    WHEN.set((0, 0, 0));
    OPEN.set(false);
    !SITE.installed() || SITE.restore()
}

/// X4's own update.
fn update(record: usize, force: u8) {
    if let Some(run) = image::address(UPDATE).as_c_fn::<Update>() {
        run(record, force);
    }
}

/// `at`'s parent.
fn parent(at: usize) -> usize {
    Address::new(at).offset(component::PARENT.offset).load_plain()
}

/// The object that carries `player` and all its parents, as X4 finds them, and their number; None: too deep to say.
fn own_objects(player: usize) -> Option<([usize; DEPTH], usize)> {
    let mut out = [0; DEPTH];
    if player == 0 {
        return Some((out, 0));
    }
    let mut at = parent(player);
    let mut steps = 0;
    while at != 0 && !Address::new(at).component()?.is_class(class_id::proposed::OBJECT.cast_signed())? {
        at = parent(at);
        steps += 1;
        if steps == DEPTH {
            return None;
        }
    }
    for (count, entry) in out.iter_mut().enumerate() {
        if at == 0 {
            return Some((out, count));
        }
        *entry = at;
        at = parent(at);
    }
    None
}

/// The player's own object, the word X4 reads.
fn player() -> usize {
    let world = image::load_global(&universe::global::INSTANCE);
    if world.is_null() { 0 } else { world.offset(universe::PLAYER.offset).load_plain() }
}

/// The first body of a scene's step: what holds for all of them.
fn prepare(player: usize) {
    if body::table_is_new() {
        ROUND.fetch_add(1, Relaxed);
    }
    let ordinary = gate::active()
        && gate::boot_phase() == 3
        && !gate::loading()
        && gate::on_frame_thread()
        && body::aligns()
        && ab::on(ab::Change::ShapeDue);
    let own = if ordinary { own_objects(player) } else { None };
    OPEN.set(own.is_some());
    if let Some((objects, count)) = own {
        OWN.set(objects);
        OWN_COUNT.set(count);
        let mut keyed = [0; KEYED];
        FIXTURE_COUNT.set(body::keyed_objects(&mut keyed));
        FIXTURE.set(keyed);
    }
}

/// `owner` is, holds or stands on the first of `count` own objects: X4 refreshes it in every step.
fn is_own(own: impl Fn(usize) -> usize, count: usize, owner: usize) -> bool {
    if count == 0 {
        return false;
    }
    if (0..count).any(|i| own(i) == owner) {
        return true;
    }
    let first = own(0);
    let mut at = parent(owner);
    for _ in 0..DEPTH {
        if at == 0 {
            return false;
        }
        if at == first {
            return true;
        }
        at = parent(at);
    }
    true
}

/// Which of its owner's two records this is, 2 neither: part of the key our table aligned it with.
fn place_of(owner: usize, record: usize) -> u64 {
    let [main, second]: [usize; 2] = Address::new(owner).offset(RECORDS).load_plain();
    if record == main {
        0
    } else if record == second {
        1
    } else {
        2
    }
}

/// The entry's last word.
fn tag(place: u64) -> u64 {
    (ROUND.load(Relaxed) << 2) | place
}

/// The row of a record.
fn row_of(record: usize) -> &'static [AtomicU64; 8] {
    &ALIGNED[((record >> 4) ^ (record >> 16)) & (ROWS - 1)]
}

/// The table has aligned this holder, under this very key.
fn is_aligned(entry: [u64; 4]) -> bool {
    let row = row_of(entry[0] as usize);
    [0, 4].into_iter().any(|at| (0..4).all(|word| row[at + word].load(Relaxed) == entry[word]))
}

/// It has now: beside the other body of the row, else in place of the one that is older or named by the record.
fn note(entry: [u64; 4]) {
    let row = row_of(entry[0] as usize);
    let round = entry[3] >> 2;
    let at = if row[0].load(Relaxed) == entry[0] {
        0
    } else if row[4].load(Relaxed) == entry[0] {
        4
    } else if row[3].load(Relaxed) >> 2 != round {
        0
    } else if row[7].load(Relaxed) >> 2 != round {
        4
    } else {
        ((entry[0] >> 6) & 1) as usize * 4
    };
    for (word, value) in entry.into_iter().enumerate() {
        row[at + word].store(value, Relaxed);
    }
}

/// In the place of the physics step's call.
extern "C" fn asked(record: usize, force: u8) {
    let at = Address::new(record);
    let holder: usize = at.offset(record_at::proposed::SHAPE_HOLDER).load_plain();
    if holder == 0 {
        return; // X4's own first question
    }
    let time = tls::block_load::<f64>(thread_state::GAME_TIME).unwrap_or(0.0);
    let when = (gate::tick(), time.to_bits(), player());
    if WHEN.get() != when {
        prepare(when.2);
        WHEN.set(when);
    }
    if !OPEN.get() || force != 0 {
        return update(record, force);
    }
    let owner: usize = at.offset(record_at::proposed::OWNER.offset).load_plain();
    if owner == 0 {
        return update(record, force); // a body of nobody's: X4 has a way for it
    }
    ASKED.fetch_add(1, Relaxed);
    let runtime: u64 = Address::new(owner).offset(component::RUNTIME_ID.offset).load_plain();
    let entry = [record as u64, holder as u64, runtime, tag(place_of(owner, record))];
    let due_at = Address::new(holder).offset(shape_holder::proposed::DUE_TIME);
    let due: f64 = due_at.load_plain();
    let pass = due > time
        && is_aligned(entry)
        && !(0..FIXTURE_COUNT.get()).any(|i| FIXTURE.at(i) == owner)
        && !is_own(|i| OWN.at(i), OWN_COUNT.get(), owner)
        && !body::on_a_lift(Address::new(owner), runtime)
        && !shape_aboard::has(Address::new(owner));
    if pass {
        PASSED.fetch_add(1, Relaxed);
        if mode() == PASS {
            return;
        }
    }
    update(record, force);
    if !pass && body::aligned(runtime, Address::new(owner), Address::new(holder)) {
        note(entry);
    }
    if pass && due_at.load_plain::<f64>().to_bits() != due.to_bits() {
        WRONG.fetch_add(1, Relaxed);
    }
}

/// The `PERF_ENGINE` row's fields (cumulative).
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("shd", STATE.load(Relaxed));
    row.uint("shd_mode", mode());
    for (name, value) in
        [("shd_asked", &ASKED), ("shd_passed", &PASSED), ("shd_wrong", &WRONG), ("shd_round", &ROUND)]
    {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value for everybody, or one for each client.
    #[test]
    fn a_client_has_its_own_part_of_the_switch() {
        let read = |text: &[u8], slot| super::super::pipe_far::parse_to(text, slot, b'2');
        assert_eq!((read(b"1", 2), read(b"2", 1)), (COMPARE, PASS));
        assert_eq!((read(b"", 1), read(b"0", 1), read(b"3", 1), read(b"22", 1)), (0, 0, 0, 0));
        assert_eq!((read(b"0/2", 1), read(b"0/2", 2), read(b"0/2", 3)), (0, PASS, PASS));
    }

    /// An entry counts only whole and in its round; two records of one row keep their entries beside each other.
    #[test]
    fn an_entry_is_the_whole_key_in_its_round() {
        let first = [0x1230, 0x5000, 7, 5 << 2];
        let beside = [0x1230 + ((ROWS as u64) << 32), 0x6000, 8, (5 << 2) | 1];
        assert!(core::ptr::eq(row_of(first[0] as usize), row_of(beside[0] as usize)));
        assert!(!is_aligned(first));
        note(first);
        note(beside);
        assert!(is_aligned(first) && is_aligned(beside));
        for word in 0..4 {
            let mut other = first;
            other[word] ^= 1 << 40;
            assert!(!is_aligned(other), "word {word}");
        }
        // A new round: the old entry makes room.
        let again = [first[0], first[1], first[2], 6 << 2];
        assert!(!is_aligned(again));
        note(again);
        assert!(is_aligned(again) && !is_aligned(first));
    }

    /// The parents of the player's own object's carrier, the carrier itself and what stands on it are X4's.
    #[test]
    fn own_objects_go_the_whole_way() {
        // Four components by their parent word only: a part, the ship, its zone, another ship.
        let mut parts = [[0u8; 0x100]; 4];
        let at: [usize; 4] = core::array::from_fn(|i| parts[i].as_ptr() as usize);
        let [part, ship, zone, other] = at;
        for (child, up) in [(0, ship), (1, zone), (3, zone)] {
            let place = component::PARENT.offset;
            parts[child][place..place + 8].copy_from_slice(&up.to_le_bytes());
        }
        let own = [ship, zone];
        assert!(!is_own(|i| own[i], 0, part));
        for whole_way in [ship, zone, part] {
            assert!(is_own(|i| own[i], 2, whole_way));
        }
        assert!(!is_own(|i| own[i], 2, other));
    }

    /// Off, nothing is taken over and nothing asked.
    #[test]
    fn off_nothing_is_taken_over() {
        assert!(!requested());
        step_begin();
        assert_eq!((STATE.load(Relaxed), ASKED.load(Relaxed)), (UNTRIED, 0));
        assert!(restore());
    }
}
