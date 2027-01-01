//! HOW BIG A THING IS, FOR THE GUNS, is the same on every PC behind an opening (row 551).
//! A gun that aims at something big shoots as soon as it aims within that one's size (READING, 0x816d20, 0x8169b0). The size is a
//! box in the holder of the shape of its first body, and X4 works it out as the shape is made and as a part is added or taken out
//! (0xc2f90, from 0xc0010, 0xc0240 and 0xc2660), never as the parts turn: it is the box of the guns as they stood then. In a
//! sector with an owner each PC adds and takes out parts at other moments (how near somebody is, what was told), and at other
//! moments its guns stand elsewhere. `poses` puts all parts of a body alike behind an opening and lets the box be.
//! MEASURED (yardmaimed-0595w14-1, both logs, parted at 7,514): a gun looked along its line of fire at a destroyer and shot in
//! 7,513 on PC 1 and 41 steps later on PC 2, and of 32 words of what it aimed with none was unlike before; four yards parted so,
//! by another gun each time. That this box was unlike there is INFERENCE: the three words about it counted bytes X4 never writes,
//! too, and were unlike for nearly every ship from the first step on.
//! So where every PC has the parts of a body posed in the same step, in a place that is everybody's, X4 works its box out once more.
//!
//! In `PERF_NEXT`. The same on every PC: `sown_wx_all`, boxes of things all PCs know, and `sown_wx_sum`, one number of whose,
//! when and how big. Each PC's own: `sown_wx_else`, boxes that were another before: above 0 this was needed.
//! `X4MP_POSE_BOXES=0`: all is counted and nothing worked out, for a counter-proof: the sum is unlike where a box was. The same
//! on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::shape_holder;
use x4::{Address, Row, gate, lockstep, net};

use super::events::count;
use super::poses;

/// X4's own: the box of the shape in this holder.
type AnewFn = extern "C" fn(Address);
/// What X4 has for a box: half the size, the middle and half the diagonal.
pub(crate) type Raw = [u64; 6];

/// The switch.
const SWITCH: &CStr = c"X4MP_POSE_BOXES";
/// A float X4 writes, and behind it one it does not.
const ONE: u64 = u32::MAX as u64;
/// What the number is made of, "X4LBOXES".
const DOMAIN: u64 = 0x5834_4c42_4f58_4553;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static ALL: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ELSE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&ALL, &SUM, &ELSE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wx_all", ALL.load(Relaxed)).hex64("sown_wx_sum", SUM.load(Relaxed));
    row.u64("sown_wx_else", ELSE.load(Relaxed));
}

/// What X4 writes of a box, without the bytes between.
pub(crate) fn written([half, half_z, middle, middle_z, far, _]: Raw) -> [u64; 5] {
    [half, half_z & ONE, middle, middle_z & ONE, far & ONE]
}

/// The box in the live `holder`.
pub(crate) fn of(holder: Address) -> [u64; 5] {
    written(holder.offset(shape_holder::proposed::BOX).load_plain::<Raw>())
}

/// Every PC in the same step, behind the refresh of the shape in the live `holder`: a body of the thing with this `key`.
pub(super) fn settle(holder: Address, key: u64) {
    let anew = || shape_holder::proposed::function::BOX_ANEW.as_c_fn::<AnewFn>()(holder);
    if let Some(number) = worked_out(holder, [gate::tick(), key], IS_ON.load(Relaxed).then_some(anew)) {
        count(&ALL);
        SUM.fetch_add(number, Relaxed);
    }
}

/// `settle`, in step `tick` and with X4's function. The box behind it as a number; None: not all PCs know the thing.
pub(super) fn worked_out(holder: Address, [tick, key]: [u64; 2], anew: Option<impl FnOnce()>) -> Option<u64> {
    let had = of(holder);
    if let Some(anew) = anew {
        anew();
    }
    let now = of(holder);
    ELSE.fetch_add(u64::from(had != now), Relaxed);
    let whole = now.iter().fold(DOMAIN, |all, &own| lockstep::mix(all ^ own));
    (key != poses::NAMELESS).then(|| lockstep::seed(DOMAIN, tick, key, whole, 0, 0))
}
