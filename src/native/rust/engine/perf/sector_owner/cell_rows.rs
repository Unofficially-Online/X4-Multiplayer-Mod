//! EACH ROW OF ROCKS IN A CELL HAS DICE OF ITS OWN, whatever else X4 puts into the cell in the same call.
//! X4 fills a cell with the fields that are near enough, and all of them go on with one chain of random numbers, which begins
//! with the cell. How near a field must be says a table with a row for each size of rocks. The three smallest rows (from 25 m,
//! from 10 m, below) lie in cells of one size and come at 12, 6 and 4 km. READING (0xee7290): who flies there slowly has three
//! calls, and each begins the chain; who comes by a jump, or has the cell filled anew, has one call, and the second row goes on
//! where the first one ended. So the small rocks and the dust of a cell lay elsewhere, by how somebody had come: another place
//! on each PC (`cells_anew`, row 194), and another place in front of the player when a cell was filled a second time.
//!
//! Now each row begins the chain, and goes on with its own: the result of the slow flight, always. X4 draws how many rocks a
//! field may have with one number, and goes one number on for each, whether there is room for it or not (READING, 0xee8443
//! and 0xee9188). So a cell that is filled anew gets the same rocks and the same dust in the same places, but for what a ship or
//! another rock is in the way of. The first row of a call has the chain it had. A session without owners is as before.
//!
//! X4 asks for the place of a field's region before it draws the first number for the field (0xee809c), and that call leads
//! here. Its second argument says where the call's frame is, and in the frame are the row and the chain. In `PERF_FRESH`, each
//! PC's own: `sown_ce_fields`, fields filled, and `sown_ce_set`, how often a row had its own number and not the chain's: above
//! 0 where this does something. MUST STAY 0: `sown_ce_full`, a row more in one call than there is room for.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::events::count;

/// X4's function for the place of an object in space: the object, the place, whether another thread's copy counts.
type PlaceFn = extern "C" fn(Address, Address, usize) -> usize;
/// Where that stands.
const PLACE: u32 = 0x49_0040;
/// Its call for the region of a field X4 is about to fill a cell with.
const AT: u32 = 0xee_809c;
/// See `AT`.
static CALL: facts::Site = facts::Site::new(AT, &[], None, PLACE, SiteKind::Call, 0);

/// Before the call by so much X4 writes the row into the frame,
const WRITES_ROW: usize = 0x20;
/// with this instruction (0xee807c, at -0x48).
const ROW_CODE: [u8; 5] = [0xf3, 0x0f, 0x11, 0x45, 0xb8];
/// And so much before it says where the place goes to,
const NAMES_PLACE: usize = 0xb;
/// with this one (0xee8091, at 0x170).
const PLACE_CODE: [u8; 7] = [0x48, 0x8d, 0x95, 0x70, 0x01, 0x00, 0x00];
/// From the place back to the row,
const TO_ROW: usize = 0x170 + 0x48;
/// and to the chain (at 0x78).
const TO_CHAIN: usize = 0x170 - 0x78;

/// Rows in one call, at most: X4's table has six.
const MOST: usize = 8;

/// The rows X4 has come to in the call running now.
#[derive(Clone, Copy)]
pub(super) struct Rows {
    /// Where the chain began,
    begin: u64,
    /// the rows, each with where its own chain is,
    all: [(u32, u64); MOST],
    /// so many of them,
    many: usize,
    /// and the one X4 is at.
    now: usize,
}

impl Rows {
    /// None yet.
    pub(super) const NONE: Self = Self { begin: 0, all: [(0, 0); MOST], many: 0, now: 0 };

    /// X4 comes to a field of the row `row`, and its chain is at `chain`: where that field's is. None: there is no room for the
    /// row.
    pub(super) fn comes(&mut self, row: u32, chain: u64) -> Option<u64> {
        if self.many == 0 {
            self.begin = chain;
        } else {
            self.all[self.now].1 = chain;
        }
        let known = self.all[..self.many].iter().position(|own| own.0 == row);
        self.now = known.or_else(|| {
            *self.all.get_mut(self.many)? = (row, self.begin);
            self.many += 1;
            Some(self.many - 1)
        })?;
        Some(self.all[self.now].1)
    }
}

/// Of X4's region thread alone.
static ROWS: Cell<Rows> = Cell::new(Rows::NONE);
/// See the module's head for these.
static FIELDS: AtomicU64 = AtomicU64::new(0);
/// See `FIELDS`.
static SET: AtomicU64 = AtomicU64::new(0);
/// See `FIELDS`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// X4 is about to fill a cell, on its region thread.
pub(crate) fn begins() {
    ROWS.set(Rows::NONE);
}

/// See `PlaceFn`. X4 writes the place itself.
extern "C" fn places(region: Address, to: Address, copy: usize) -> usize {
    let frame = |back: usize| Address::new(to.value() - back);
    let (row, at) = (frame(TO_ROW).load_plain::<u32>(), frame(TO_CHAIN));
    let (chain, mut rows) = (at.load_plain::<u64>(), ROWS.get());
    match rows.comes(row, chain) {
        Some(own) if own != chain => {
            at.store_plain(own);
            count(&SET);
        }
        Some(_) => {}
        None => count(&FULL),
    }
    ROWS.set(rows);
    count(&FIELDS);
    image::address(PLACE).as_c_fn::<PlaceFn>().map_or(0, |x4s| x4s(region, to, copy))
}

/// The owner of the call.
const NAME: &CStr = c"sector_owner_cell_rows";
/// X4's call,
static SITE: Site = Site::new();
/// and the way to `places`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The call is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// X4's code before the call is as known: the row and the chain are where they are read.
fn is_as_known() -> bool {
    let call = image::address(AT).value();
    let is = |back: usize, code: &[u8]| {
        code.iter().zip(call - back..).all(|(&own, at)| Address::new(at).read::<u8>() == Some(own))
    };
    is(WRITES_ROW, &ROW_CODE) && is(NAMES_PLACE, &PLACE_CODE)
}

/// The call is ours, or as it was.
fn install() -> bool {
    if !image::mapped(PLACE) || !image::mapped(AT) || !is_as_known() {
        return false;
    }
    SITE.aim_call(&CALL, NAME, None);
    let reaches = |code: Code| SITE.reaches(code);
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALL, Code::of(places as PlaceFn), reaches)) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, NAME, Some(stub.code()));
    SITE.install()
}

/// At the start of a step, on the frame thread, while X4's region thread waits: the call is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || SITE.restore()
}

/// This PC would have other small rocks in its cells than the others.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&FIELDS, &SET, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_ce_fields", FIELDS.load(Relaxed));
    row.u64("sown_ce_set", SET.load(Relaxed));
    row.u64("sown_ce_full", FULL.load(Relaxed));
}

/// What C tells (determinism/attention/region_camera).
mod to_c {
    x4::c_api_function! { [] x4sown cell_rows_begin() = super::begins() }
}

#[cfg(test)]
mod tests {
    use super::{MOST, Rows};

    /// The rows from 25 m, from 10 m and below, by the square of how far away they are shown.
    const SMALL: [u32; 3] = [0x4d09_5440, 0x4c09_5440, 0x4b74_2400];

    /// X4 draws `many` numbers for a field.
    fn drawn(chain: u64, many: u64) -> u64 {
        (0..many)
            .fold(chain, |own, _| own.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f))
    }

    /// Who comes by a jump has all rows in one call, and each field gets the number it has when the rows come in calls of their
    /// own.
    #[test]
    fn each_row_has_the_numbers_of_a_call_of_its_own() {
        let mut rows = Rows::NONE;
        assert_eq!(rows.comes(SMALL[0], 7), Some(7));
        assert_eq!(rows.comes(SMALL[1], drawn(7, 30)), Some(7));
        assert_eq!(rows.comes(SMALL[2], drawn(7, 12)), Some(7));
        // A second region has fields of the same rows: they go on, as in a call of one row with both regions.
        assert_eq!(rows.comes(SMALL[0], drawn(7, 5)), Some(drawn(7, 30)));
        assert_eq!(rows.comes(SMALL[0], drawn(7, 44)), Some(drawn(7, 44)));
        assert_eq!(rows.comes(SMALL[2], drawn(7, 50)), Some(drawn(7, 5)));
        assert_eq!(rows.comes(SMALL[1], drawn(7, 9)), Some(drawn(7, 12)));
    }

    /// A row there is no room for goes on with X4's chain.
    #[test]
    fn a_row_too_many_is_told() {
        let mut rows = Rows::NONE;
        assert!((0..MOST as u32).all(|row| rows.comes(row, 3) == Some(3)));
        assert_eq!(rows.comes(99, 5), None);
        assert_eq!(rows.comes(1, 6), Some(3));
    }
}
