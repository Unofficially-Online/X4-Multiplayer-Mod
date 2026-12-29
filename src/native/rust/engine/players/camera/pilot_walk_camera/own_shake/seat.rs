//! X4MP_SEAT_SHAKE (default `1`): a hit shakes the picture of a player in his seat too, as X4 alone does.
//!
//! X4 alone puts the shaken camera into player 1's place in the world, and the picture is drawn from there. In a
//! session his place is the seat itself (fpc_base): the world must be the same on every PC. The shake goes into the
//! picture alone here, into the table X4 fills once a step with how the camera stands to its player and to everything
//! around him (a view bank): each PC has its own, and nothing in the step reads it.
//!
//! Player 1's PC: the effects' links X4 hung on his camera; the others': this client's own list, which stands on the
//! camera in the presentation scope. The head's link stays out of it, as it is. Outside views have no shake in X4
//! either. The menus' camera takes the table's own movement off again (`moved`, called by fpc_base's link hooks), so
//! map and menus stand still.
//!
//! HEAD_OWN row, on every PC: `seat_shake=on/shown/most/left/odd/why`: pictures that moved, the farthest of them in
//! micrometres a metre ahead, the most of it the menus' camera kept (micrometres), tables that were not as studied
//! (left alone).
//! History: docs/native/history/pilot_walk_camera.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::{
    camera, camera_movement_controller as link, camera_view_bank as bank, camera_view_entry as entry,
    component, shaking_camera_movement_controller as shake, thread_state, universe,
    view_entry_vector as vector,
};
use x4::facts::Global;
use x4::guard::{self, Filter};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, AtomicI64, CText, Cell, Flag, Row, float, image, math, tls};

use super::super::c_api;
use super::super::pins_verify::TRANSLATION_VTABLE_RVA;
use super::super::state::{OWN_PUT, STATE};
use super::between::{self, MOMENTS};
use super::parts::named_by;
use super::{PARTS, Pose, list, movement};
use crate::perf::{camera_guard, switches};
use crate::players::camera::pilot_eye::c_api::time_now;
use crate::players::camera::pilot_eye::pose_compose::{compose, identity};

/// The switch.
const SWITCH: &CStr = c"X4MP_SEAT_SHAKE";
/// A loop guard, no limit: a long fight hangs shakes on a camera by the hundred.
const LINKS: usize = 1 << 16;
/// Rows a table can have: the camera's player and what he is in, up to the galaxy.
const ROWS: usize = 64;
/// The table's rows for the camera's player and for what he is in; row 0 is the world's.
const PLAYER: usize = 1;
/// See `PLAYER`.
const ROOM: usize = 2;
/// A camera has two tables.
const TABLES: u32 = 2;
/// The camera's inside view, seated or on foot.
const INSIDE: i32 = 0;
/// A smaller difference is no movement.
const SAME: f32 = 1e-6;
/// Two sums of the same links differ by less.
const ROUNDING: f32 = 1e-4;
/// In X4's place for the menus' camera, where it asks a link (fpc_base looks at these bytes).
const MENUS_LINK: u32 = 0x0097_866f;
/// From there to the instruction that writes the place without that link's pose, and its first bytes.
const MENUS_PLACE: (usize, [u8; 3]) = (0x62, [0x0f, 0x29, 0x05]);
/// Our jump's bytes.
const PAGE: usize = 4096;

/// `ARMED`: not tried in this session.
const UNTRIED: u32 = 0;
/// `ARMED`: X4's call is ours.
const OURS: u32 = 1;
/// `ARMED`: refused, or something was changed since.
const REFUSED: u32 = 2;

/// X4 fills a camera's table for the step: (camera).
type Refill = extern "C" fn(Address);

/// The switch is on and X4 is the one studied.
static ON: Flag = Flag::new(false);
/// Value 2, for a test: X4's own way is measured in place of ours.
static WATCHES: Flag = Flag::new(false);
/// Why nobody is shaken; "-": all is well.
static WHY: Cell<CText> = Cell::new(CText::of(c"start"));
/// Player 1's PC: X4's call of its refill (elsewhere it is pilot_present's).
static ARMED: AtomicU32 = AtomicU32::new(UNTRIED);
/// The call, patched.
static SITE: Site = Site::new();
/// Its jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// Pictures that moved.
static SHOWN: AtomicI64 = AtomicI64::new(0);
/// The farthest of them, in micrometres.
static MOST: AtomicI64 = AtomicI64::new(0);
/// X4's word with the place of the menus' camera, null: not found.
static MENUS: Cell<Address> = Cell::new(Address::NULL);
/// The table of the step before moved the picture.
static MOVES: Flag = Flag::new(false);
/// The most of it that the menus' camera kept, in micrometres.
static LEFT: AtomicI64 = AtomicI64::new(0);
/// Tables that were not as studied.
static ODD: AtomicI64 = AtomicI64::new(0);

/// With the shakes' own switch.
pub fn arm() {
    let mut text = [0; 2];
    let is_one = switches::setting(SWITCH, &mut text) == 1;
    let is_off = is_one && text[0] == b'0';
    WATCHES.set(is_one && text[0] == b'2');
    ON.set(!is_off && PARTS.get().is_some());
    let (at, code) = MENUS_PLACE;
    MENUS.set(named_by(image::address(MENUS_LINK).offset(at), &code).unwrap_or(Address::NULL));
    WHY.set(CText::of(match (is_off, ON.is_set()) {
        (true, _) => c"switch",
        (_, true) => c"-",
        _ => c"own_shake",
    }));
}

/// A new session.
pub fn reset() {
    MOVES.set(false);
    for counter in [&SHOWN, &MOST, &LEFT, &ODD] {
        counter.store(0, Relaxed);
    }
}

/// Every frame on player 1's PC (frame thread, no table is being filled): X4's call of its refill is ours, and still
/// ours later. Not before pilot_present's one look at X4's bytes there (`refill_was_seen`), whose answer others use.
pub fn arm_here() {
    match ARMED.load(Relaxed) {
        UNTRIED if ON.is_set() && c_api::refill_was_seen() != 0 => {
            let is_ours = take_call();
            ARMED.store(if is_ours { OURS } else { REFUSED }, Relaxed);
            if !is_ours {
                WHY.set(CText::of(c"site"));
            }
        }
        OURS if !SITE.owned() => {
            ARMED.store(REFUSED, Relaxed);
            WHY.set(CText::of(c"lost"));
        }
        _ => {}
    }
}

/// X4's call goes to `refill` through a jump of ours; or false, and nothing is changed.
fn take_call() -> bool {
    if SITE.installed() {
        return true;
    }
    let call = &universe::proposed::site::FRAME_UPDATE_REFILL_CALL;
    if !x4::pin_ok(&camera::proposed::function::REFILL_VIEW_BANKS) {
        return false;
    }
    SITE.aim_call(call, c"own_shake", None);
    let code = Code::of(refill as Refill);
    let stub = STUB.get().or_else(|| Stub::near(call, code, |start| SITE.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(call, c"own_shake", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// At the gate's stop.
pub fn restore() -> bool {
    ARMED.store(UNTRIED, Relaxed);
    !SITE.installed() || SITE.restore()
}

/// X4's refill, then player 1's shake (his PC).
extern "C" fn refill(camera: Address) {
    let original: Refill = camera::proposed::function::REFILL_VIEW_BANKS.as_c_fn();
    original(camera);
    refilled(camera);
}

/// In the presentation scope of players 2 to 8, behind X4's refill of `camera`: only their own list may shake it.
pub fn refilled_in_scope(camera: Address) {
    if STATE.open.is_set() && OWN_PUT.is_set() {
        refilled(camera);
    }
}

/// X4 has filled the table of `camera`: the shake goes under every row of it.
fn refilled(camera: Address) {
    if MOVES.is_set() {
        MOVES.set(false);
        LEFT.fetch_max(menus_moved(), Relaxed);
    }
    if PARTS.get().is_none() || !is_shown_from_seat(camera) {
        return;
    }
    let work: fn(Address) = match (WATCHES.is_set(), c_api::eye_still() != 0) {
        (true, _) => watch,
        (_, false) => on_foot,
        _ if ON.is_set() => lay,
        _ => return,
    };
    if guard::catch(Filter::AccessViolation, || work(camera)).is_err() {
        PARTS.set(None);
        ON.set(false);
        WHY.set(CText::of(c"fault"));
    }
}

/// How far the menus' camera stands from the eye of the player in his seat, in micrometres: nothing, when all of the
/// picture's movement was taken off.
fn menus_moved() -> i64 {
    let way = MENUS.get().read::<[f32; 3]>().unwrap_or_default().map(f64::from);
    float::to_i64_c(math::sqrt(way.iter().map(|x| x * x).sum()) * 1e6)
}

/// `camera` is this PC's player's, the picture is its, and the view is the inside one.
fn is_shown_from_seat(camera: Address) -> bool {
    let universe = image::load_global(&universe::global::INSTANCE);
    if universe.is_null() || camera.is_null() {
        return false;
    }
    let is_camera = |at: usize| universe.offset(at).read::<Address>() == Some(camera);
    is_camera(universe::proposed::PLAYER_CAMERA)
        && is_camera(universe::proposed::ACTIVE_CAMERA)
        && camera.offset(camera::MODE).read::<i32>() == Some(INSIDE)
}

/// Whether a seated player's own list may stand on `camera`: only where the shake reaches the picture, else the menus'
/// camera would take off what is not there.
pub(in super::super) fn may_stand(camera: Address) -> bool {
    ON.is_set() && is_shown_from_seat(camera)
}

/// The table of `camera` that this thread's X4 code uses: its number stands at `index`, for a thread with a view of its
/// own at `other`.
fn table(camera: Address, index: &Global, other: Address) -> Option<Address> {
    let has_view = tls::block_load::<u32>(thread_state::VIEW_SELECTOR)? != 0;
    let at = if has_view { other } else { image::address(index.rva) };
    let number = at.read::<u32>().filter(|&number| number < TABLES)?;
    Some(camera.offset(camera::VIEW_BANKS + number as usize * camera::proposed::VIEW_BANK_BYTES as usize))
}

/// The first of the table's rows and how many it has, None: not as studied.
fn rows(table: Address) -> Option<(Address, usize)> {
    let count = table.offset(bank::proposed::COUNT).read::<usize>()?;
    let capacity = table.offset(bank::proposed::CAPACITY).read::<usize>()?;
    let inline = table.offset(bank::proposed::ENTRIES);
    let first =
        if capacity == vector::proposed::INLINE_CAPACITY as usize { inline } else { inline.read()? };
    (ROOM < count && count <= ROWS && !first.is_null()).then_some((first, count))
}

/// The rows X4 has just filled for `camera`.
fn filled(camera: Address) -> Option<(Address, usize)> {
    let index = &component::global::VIEW_CACHE_WRITE_INDEX;
    let latest = image::address(index.rva).offset(size_of::<u32>());
    table(camera, index, latest).and_then(rows)
}

/// The key of row `number` from `first`.
fn key(first: Address, number: usize) -> Option<Address> {
    first.offset(number * vector::proposed::ENTRY_SIZE as usize).read()
}

/// Where the pose of row `number` from `first` stands.
fn place(first: Address, number: usize) -> Address {
    first.offset(number * vector::proposed::ENTRY_SIZE as usize + entry::proposed::TRANSLATION)
}

/// The movement of the shakes on `camera` under every row of the table X4 has just filled.
fn lay(camera: Address) {
    let Some((shaken, _)) = shaken(camera) else { return };
    let Some((first, count)) = filled(camera) else {
        ODD.fetch_add(1, Relaxed);
        return;
    };
    let player = camera.offset(camera::ANCHOR).read::<Address>();
    let room = player.and_then(|at| at.offset(component::PARENT.offset).read::<Address>());
    let at_rest = place(first, PLAYER).read::<Pose>().is_some_and(|eye| is_still(&eye));
    if player.is_none() || key(first, PLAYER) != player || key(first, ROOM) != room || !at_rest {
        ODD.fetch_add(1, Relaxed);
        return;
    }
    let Some(seat) = place(first, ROOM).read::<Pose>() else { return };
    let seen = shaken.map(|effects| seen_from(&behind(&effects, &seat), &seat));
    let moved = seen[0];
    for number in 0..count {
        let at = place(first, number);
        if let Some(stood) = at.read::<Pose>() {
            at.store_plain(under(&moved, &stood));
        }
    }
    note(&moved);
    MOVES.set(true);
    between::fill(identity(), seen);
}

/// He walks: X4 has the chain on his eye already, and the pictures between two steps need its effects alone.
fn on_foot(camera: Address) {
    let Some((shaken, whole)) = shaken(camera) else { return };
    let eye = filled(camera)
        .filter(|&(first, _)| key(first, PLAYER) == camera.offset(camera::ANCHOR).read())
        .and_then(|(first, _)| place(first, PLAYER).read::<Pose>());
    match eye {
        Some(eye) if is_same(&eye, &whole) => {
            let rest = without(&shaken[0], &eye);
            between::fill(rest, shaken.map(|effects| behind(&effects, &rest)));
        }
        _ => between::is_odd(),
    }
}

/// What the effects on `camera` do at the step's moments, and its whole chain now; None: there are none.
fn shaken(camera: Address) -> Option<([Pose; MOMENTS], Pose)> {
    let mut now = 0.0;
    if !time_now(&mut now) {
        return None;
    }
    let moments = between::moments(now);
    let first = camera.offset(camera::MOVEMENT_CONTROLLER);
    camera_guard::locked(|| {
        let first = first.read()?;
        let mut effects = [all_of(first, now)?; MOMENTS];
        for (later, at) in effects.iter_mut().zip(moments).skip(1) {
            *later = all_of(first, at)?;
        }
        Some((effects, list::pose(first, now)?))
    })
}

/// The picture moves by `moved`.
fn note(moved: &Pose) {
    let far = movement(moved);
    if far > 0 {
        SHOWN.fetch_add(1, Relaxed);
        MOST.fetch_max(far, Relaxed);
    }
}

/// How far X4 alone moves the eye of the player on `camera`, whose place it takes from there (fpc_base only observes):
/// his place in the room against the chain without its effects.
fn watch(camera: Address) {
    let mut now = 0.0;
    let first = camera.offset(camera::MOVEMENT_CONTROLLER);
    let rest = camera_guard::locked(|| {
        let mut link = first.read::<Address>()?;
        while effects().contains(&link.read::<Address>()?) {
            link = link.offset(link::proposed::NEXT).read()?;
        }
        time_now(&mut now).then(|| list::pose(link, now)).flatten()
    });
    let eye = filled(camera).and_then(|(first, _)| place(first, ROOM).read::<Pose>());
    if let (Some(rest), Some(eye)) = (rest, eye) {
        let moved = seen_from(&eye, &rest);
        note(&moved);
        MOVES.set(!is_still(&moved)); // `left` then says what X4 alone leaves on the menus' camera
    }
}

/// The classes of X4's links that an effect makes: the shake and the hit jolt.
fn effects() -> [Address; 2] {
    [shake::global::VTABLE.rva, TRANSLATION_VTABLE_RVA].map(image::address)
}

/// What the effects' links from `first` on do together, as X4 sums a chain up; None: there are none.
fn all_of(first: Address, now: f64) -> Option<Pose> {
    let effects = effects();
    let mut all = None;
    let mut link = first;
    for _ in 0..LINKS {
        if link.is_null() {
            break;
        }
        let table = link.read::<Address>()?;
        if effects.contains(&table) {
            let own = list::own_pose(link, table, now)?;
            all = Some(all.map_or(own, |front| behind(&front, &own)));
        }
        link = link.offset(link::proposed::NEXT).read()?;
    }
    all
}

/// A link `own` (or the seat, the deepest) behind those that make `front`: X4 adds the ways up, in the room's directions,
/// and turns by the deepest first.
fn behind(front: &Pose, own: &Pose) -> Pose {
    let mut both = compose(own, front);
    for (sum, (a, b)) in both.iter_mut().zip(front.iter().zip(own)).take(3) {
        *sum = a + b;
    }
    both
}

/// The links behind those that make `front`, of which both together make `both` (`behind`).
fn without(front: &Pose, both: &Pose) -> Pose {
    let mut own = identity();
    for axis in 0..3 {
        own[axis] = both[axis] - front[axis];
        for row in 1..4 {
            own[4 * row + axis] = (0..3).map(|k| both[4 * row + k] * front[4 * (axis + 1) + k]).sum();
        }
    }
    own
}

/// The pose `eye` seen from `seat`, both in one room.
fn seen_from(eye: &Pose, seat: &Pose) -> Pose {
    let mut way = *eye;
    for (part, from) in way.iter_mut().zip(seat).take(3) {
        *part -= from;
    }
    let mut seen = identity();
    for axis in 0..3 {
        for row in 0..4 {
            seen[4 * row + axis] = (0..3).map(|k| way[4 * row + k] * seat[4 * (axis + 1) + k]).sum();
        }
    }
    seen
}

/// A row `stood` with the eye moved by `moved`; the fourth words stay X4's.
fn under(moved: &Pose, stood: &Pose) -> Pose {
    let mut row = compose(moved, stood);
    for (word, was) in row.iter_mut().zip(stood).skip(3).step_by(4) {
        *word = *was;
    }
    row
}

/// Whether `pose` moves nothing.
fn is_still(pose: &Pose) -> bool {
    differ(pose, &identity()) < SAME
}

/// Whether X4 made both of the same links: all but rounding.
fn is_same(a: &Pose, b: &Pose) -> bool {
    differ(a, b) < ROUNDING
}

/// The largest difference between two poses; the fourth words are none of them.
fn differ(a: &Pose, b: &Pose) -> f32 {
    a.iter()
        .zip(b)
        .enumerate()
        .filter(|(i, _)| i % 4 != 3)
        .fold(0.0, |most, (_, (a, b))| (a - b).abs().max(most))
}

/// For the menus' camera, which takes the pose of every link of its camera's chain off the eye's place: what `link`
/// shall answer when it is the first one, so that exactly the movement in the table they read is taken off. None: the
/// link is not the first, or the table has no movement (nothing is taken off then, by any link).
pub(in super::super) fn moved(link: Address) -> Option<Pose> {
    if !ON.is_set() {
        return None;
    }
    let universe = image::load_global(&universe::global::INSTANCE);
    let camera = universe.offset(universe::proposed::PLAYER_CAMERA).read::<Address>()?;
    if camera.offset(camera::MOVEMENT_CONTROLLER).read::<Address>()? != link {
        return None;
    }
    let latest = image::address(component::global::VIEW_CACHE_LATEST_INDEX.rva);
    let (first, _) = rows(table(camera, &component::global::VIEW_CACHE_INDEX, latest)?)?;
    if key(first, PLAYER) != camera.offset(camera::ANCHOR).read() {
        return None;
    }
    place(first, PLAYER).read::<Pose>().filter(|eye| !is_still(eye))
}

/// The HEAD_OWN row's part.
pub fn status(row: &mut Row) {
    row.int("seat_shake", i32::from(ON.is_set()));
    for counter in [&SHOWN, &MOST, &LEFT, &ODD] {
        row.append_text("/").append_i64(counter.load(Relaxed));
    }
    row.append_text("/").append_ctext(WHY.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter turn about the third axis, somewhere in the room.
    const SEAT: Pose = [5.0, -2.0, 7.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    /// A half turn about the first axis and a way.
    const FRONT: Pose = [0.1, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0];
    /// A quarter turn about the second axis and a way.
    const DEEP: Pose = [0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0];

    /// Whether two poses are one.
    fn same(a: &Pose, b: &Pose) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    /// X4's own way: the seat first, then each link from the deepest on, its way added, its turn on the rows' right.
    fn chain(links: &[&Pose]) -> Pose {
        links.iter().fold(SEAT, |eye, link| {
            let mut next = compose(&eye, link);
            for i in 0..3 {
                next[i] = eye[i] + link[i];
            }
            next
        })
    }

    /// The seat's place with the movement under it is where X4's chain puts the eye.
    #[test]
    fn the_table_gets_what_the_chain_does() {
        let shaken = behind(&FRONT, &DEEP);
        let row = under(&seen_from(&behind(&shaken, &SEAT), &SEAT), &SEAT);
        assert!(same(&row, &chain(&[&DEEP, &FRONT])));
        assert!(!same(&row, &SEAT));
    }

    /// What stands behind the effects is found again.
    #[test]
    fn the_rest_is_what_the_effects_stand_on() {
        assert!(same(&without(&FRONT, &behind(&FRONT, &DEEP)), &DEEP));
        assert!(is_same(&DEEP, &DEEP) && !is_same(&DEEP, &FRONT));
    }

    /// No turn and no way move no row, and the fourth words stay.
    #[test]
    fn a_still_chain_moves_nothing() {
        let mut stood = SEAT;
        stood[7] = 3.0;
        let moved = seen_from(&behind(&identity(), &SEAT), &SEAT);
        assert!(is_still(&moved) && !is_still(&FRONT));
        assert_eq!(under(&moved, &stood), stood);
    }
}
