//! X4MP_OWN_SHAKE (default `1`): what hits players 2 to 8 shakes their own picture, as X4 does for player 1.
//!
//! X4 asks once an effect, in the step, how far it is from what the camera hangs on, and hangs its shakes on the
//! camera's chain. In a session that is player 1 on every PC. Here X4 makes them as ever, and behind that this
//! client's own player gets his own, by his own distance: links of X4's in a list of ours that no camera of X4's holds.
//! While he is on foot his picture is drawn with that list on the camera in place of player 1's chain, and the HUD's
//! place moves with it; in his seat see `seat`. The controller's rumble goes by his own distance too.
//!
//! Display only: the push of loose things in the zone stays X4's one, and every number thrown is of our own word.
//! HEAD_OWN row, on every PC: `own_shake=on/near/links/shown/most/aged/rumbles/why`: effects within this player's
//! reach, links made for him (player 1: X4 makes them, 0), pictures that moved, the farthest of them in micrometres a
//! metre ahead, links aged out, rumbles.
//! History: docs/native/history/pilot_walk_camera.md
pub(super) mod between;
mod list;
mod make;
mod parts;
pub(super) mod seat;
mod turn;
mod word;

use core::ffi::CStr;

use x4::guard::{self, Filter};
use x4::{Address, AtomicI64, CText, Cell, Flag, Ordering, Row, float, math, tls};

use crate::perf::switches;
use crate::players::camera::pilot_eye::c_api::time_now;
use list::LIST;
use parts::Parts;

pub(super) use list::{age, forget};
pub use parts::MAKER;
pub use word::kept;

/// The switch.
const SWITCH: &CStr = c"X4MP_OWN_SHAKE";

/// A place and three rows, four floats each, as X4 keeps a pose.
pub type Pose = [f32; 16];

/// X4's functions, None: this X4 is not the one studied, or the switch is off.
static PARTS: Cell<Option<Parts>> = Cell::new(None);
/// Why nobody is shaken; "-": all is well.
static WHY: Cell<CText> = Cell::new(CText::of(c"start"));
/// A fault ended it for this session.
static FAULTED: Flag = Flag::new(false);
/// Effects within this player's reach.
static NEAR: AtomicI64 = AtomicI64::new(0);
/// Links made for this player.
static LINKS: AtomicI64 = AtomicI64::new(0);
/// Pictures that moved.
static SHOWN: AtomicI64 = AtomicI64::new(0);
/// The farthest of them, in micrometres.
static MOST: AtomicI64 = AtomicI64::new(0);
/// Links aged out.
static AGED: AtomicI64 = AtomicI64::new(0);
/// Rumbles for this player's controller.
static RUMBLES: AtomicI64 = AtomicI64::new(0);

/// X4's functions looked up (with the hook at X4's call, `p2_sensory`).
pub fn arm() {
    let mut text = [0; 2];
    let is_off = switches::setting(SWITCH, &mut text) == 1 && text[0] == b'0';
    let found = if is_off { Err(c"switch") } else { Parts::find() };
    WHY.set(CText::of(found.err().unwrap_or(c"-")));
    PARTS.set(found.ok());
    seat::arm();
    between::arm();
    word::arm();
}

/// At the gate's stop: X4's own call back (player 1's PC).
pub fn restore() -> bool {
    seat::restore()
}

/// A new session: nothing hit anybody yet.
pub fn reset() {
    forget();
    FAULTED.set(false);
    for counter in [&NEAR, &LINKS, &SHOWN, &MOST, &AGED, &RUMBLES] {
        counter.store(0, Ordering::Relaxed);
    }
    seat::reset();
    between::reset();
    word::reset();
}

/// X4 has turned `effect` into player 1's shakes (in the step); now `own`'s, when it reaches him. `rumble` makes X4's
/// rumble past the hook that silences player 1's here.
pub fn effect(effect: Address, own: Address, slot: u32, rumble: make::Rumble) {
    let Some(parts) = PARTS.get() else { return };
    if own.is_null() || FAULTED.is_set() {
        return;
    }
    let word = tls::random_word();
    let made = guard::catch(Filter::AccessViolation, || make::shake(&parts, effect, own, slot, rumble));
    if let Some(word) = word {
        tls::set_random_word(word);
    }
    if made.is_err() {
        FAULTED.set(true);
        WHY.set(CText::of(c"fault"));
    }
}

/// How far a point a metre ahead of the eye is moved by `pose`, in micrometres.
fn movement(pose: &Pose) -> i64 {
    let [x, y, z] = [pose[0] + pose[12], pose[1] + pose[13], pose[2] + pose[14] - 1.0].map(f64::from);
    float::to_i64_c(math::sqrt(x * x + y * y + z * z) * 1e6)
}

/// A picture is drawn with `pose` on the camera.
fn note(pose: &Pose) {
    let moved = movement(pose);
    if moved > 0 {
        SHOWN.fetch_add(1, Ordering::Relaxed);
        MOST.fetch_max(moved, Ordering::Relaxed);
    }
}

/// The first link of this player's own list, null: nothing shakes him.
pub(super) fn head() -> Address {
    LIST.head()
}

/// The chain from `link` at this thread's time as X4 lays it on the eye, None without one.
pub(super) fn pose_from(link: Address) -> Option<Pose> {
    let mut now = 0.0;
    if link.is_null() || !time_now(&mut now) {
        return None;
    }
    let pose = list::pose(link, now)?;
    note(&pose);
    Some(pose)
}

/// The HEAD_OWN row's part.
pub fn status(row: &mut Row) {
    row.int("own_shake", i32::from(PARTS.get().is_some()));
    for counter in [&NEAR, &LINKS, &SHOWN, &MOST, &AGED, &RUMBLES] {
        row.append_text("/").append_i64(counter.load(Ordering::Relaxed));
    }
    row.append_text("/").append_ctext(WHY.get());
    seat::status(row);
    between::status(row);
    word::status(row);
}
