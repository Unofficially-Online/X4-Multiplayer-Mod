//! The size of a station's build plot, as this player's menus show it and as the player asks for it.
//!
//! X4's menus change a plot's size by additions: a slider's new value less the size the menu read last, and it reads
//! again as soon as the slider is let go. In X4 alone the plot has its new size by then. In a session the call runs some
//! steps later: the menu read the old size, the slider jumped back, and the same growth, drawn once more, was added once
//! more. X4's function only adds (0x7fe600). Its limit of 20 km an axis stands in the menus alone, and a menu that reads
//! a longer axis draws nothing at all ("Start value is bigger than max select value").
//! So a size goes out as what it shall be, both halves of an axis from one menu's own numbers. The menus are told this
//! player's own size until it has landed (`gate.ui_build_plot`), and at the apply no axis grows past X4's limit.
//! A plot that is too long already (a save of before) is shown cut to the limit, never below what the station needs, so
//! that the menu opens; the next size this player draws puts it right on every PC.
//! One thread: the UI's, whose probe frame also applies.
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};

use x4::float::to_i64_c;
use x4::math::floor;
use x4::{Cell, Row};

/// The six halves of a plot in metres: towards +x, +y, +z, then -x, -y, -z (as X4's two Coord3D stand in the call).
pub type Halves = [f32; 6];
/// The axes; an axis' other half stands so many places on.
const AXES: usize = 3;
/// The kilometres X4's menus let both halves of an axis have together.
const MOST: f64 = 20.0;
/// The same in metres.
const MOST_METRES: f32 = 20_000.0;
/// In a record: nobody asked about this half (no plot is as long).
const UNASKED: f32 = 1.0e9;
/// Plots known at a time.
const PLACES: usize = 8;
/// A size on its way for more steps than this was lost; a word so old holds only while the plot stands as it did.
const KEEP: u64 = 600;

/// A plot in this player's menus.
#[derive(Clone, Copy)]
struct Plot {
    /// Its station, 0 a free place.
    station: u64,
    /// What the menus show.
    shown: Halves,
    /// How it stood at that word.
    stood: Halves,
    /// What the station's modules need.
    least: Halves,
    /// The axes shown shorter than they are.
    cut: [bool; AXES],
    /// Own sizes on their way.
    out: u32,
    /// The step of the last word about it.
    step: u64,
}

impl Plot {
    /// The plot of `station`, nothing known of it.
    const fn new(station: u64, step: u64) -> Plot {
        Plot { station, shown: [0.0; 6], stood: [0.0; 6], least: [0.0; 6], cut: [false; AXES], out: 0, step }
    }
}

/// What a menu is shown of a plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// As it stands.
    Stands = 0,
    /// This player's own size, still on its way.
    Own = 1,
    /// An axis cut to what the sliders can show.
    Cut = 2,
}

/// The plots this player's menus have read.
#[derive(Clone, Copy)]
pub struct Book {
    /// They.
    plots: [Plot; PLACES],
}

impl Book {
    /// None.
    pub const EMPTY: Book = Book {
        plots: [Plot {
            station: 0,
            shown: [0.0; 6],
            stood: [0.0; 6],
            least: [0.0; 6],
            cut: [false; AXES],
            out: 0,
            step: 0,
        }; PLACES],
    };

    /// What the menus know of the plot of `station`, which stands at `stands`; None when that is too old.
    fn known(&self, station: u64, stands: &Halves, step: u64) -> Option<&Plot> {
        self.plots.iter().find(|plot| {
            plot.station == station
                && plot.step <= step
                && (step - plot.step <= KEEP || (plot.out == 0 && plot.stood == *stands))
        })
    }

    /// The place of `station`'s plot: its own, a free one, or that of the oldest word.
    fn place(&mut self, station: u64) -> &mut Plot {
        let own = self.plots.iter().position(|plot| plot.station == station);
        let oldest = (0..PLACES).min_by_key(|&n| self.plots[n].step).unwrap_or(0);
        &mut self.plots[own.unwrap_or(oldest)]
    }

    /// A menu reads the plot, which stands at `stands` and whose station needs `least`: what it shows (its own size on
    /// its way, else what stands, cut to what the sliders can show), and which axes are cut.
    pub fn show(&mut self, station: u64, stands: &Halves, least: &Halves, step: u64) -> (Shown, Halves) {
        let own = self.known(station, stands, step).copied().filter(|plot| plot.out != 0);
        let mut plot = own.unwrap_or(Plot { shown: *stands, stood: *stands, ..Plot::new(station, step) });
        (plot.shown, plot.cut) = cut(&plot.shown, least);
        plot.least = *least;
        *self.place(station) = plot;
        let shown = match own {
            _ if plot.cut != [false; AXES] => Shown::Cut,
            Some(_) => Shown::Own,
            None => Shown::Stands,
        };
        (shown, plot.shown)
    }

    /// A menu asks for `change`: the halves the plot shall reach (`UNASKED`: left as they are), counted from what the
    /// menus show; from `stands` for a plot no menu has read. An axis the menus show cut is put right with it.
    pub fn wish(&self, station: u64, change: &Halves, stands: &Halves, step: u64) -> Halves {
        let plot = self.known(station, stands, step);
        let from = plot.map_or(stands, |plot| &plot.shown);
        let mut want = [UNASKED; 6];
        for axis in 0..AXES {
            let other = axis + AXES;
            let cut = plot.filter(|plot| plot.cut[axis]);
            if change[axis] != 0.0 || change[other] != 0.0 || cut.is_some() {
                let least = cut.map_or([f32::MIN; 2], |plot| [plot.least[axis], plot.least[other]]);
                want[axis] = (from[axis] + change[axis]).max(least[0]);
                want[other] = (from[other] + change[other]).max(least[1]);
            }
        }
        want
    }

    /// That wish is on its way: true when it was counted from an own size still on its way.
    pub fn sent(&mut self, station: u64, want: &Halves, stands: &Halves, step: u64) -> bool {
        let new = Plot { shown: *stands, stood: *stands, ..Plot::new(station, step) };
        let mut plot = self.known(station, stands, step).copied().unwrap_or(new);
        for (shown, want) in plot.shown.iter_mut().zip(want).filter(|(_, want)| asked(**want)) {
            *shown = *want;
        }
        plot.out += 1;
        plot.step = step;
        *self.place(station) = plot;
        plot.out > 1
    }

    /// One of this player's sizes is at its step.
    pub fn landed(&mut self, station: u64, step: u64) {
        if let Some(plot) = self.plots.iter_mut().find(|plot| plot.station == station) {
            plot.out = plot.out.saturating_sub(1);
            plot.step = step;
        }
    }
}

/// Somebody asked about this half.
fn asked(half: f32) -> bool {
    half.is_finite() && half < UNASKED / 2.0
}

/// X4's sliders can show an axis with these halves (its menus' own numbers: whole kilometres, the first half rounded
/// up, the other down; a half over 20 km allows the other one as much).
fn fits(plus: f32, minus: f32) -> bool {
    let most = |other: f64| if other > MOST { other } else { MOST - other };
    let (plus, minus) = (-floor(f64::from(-plus) / 1000.0), floor(f64::from(minus) / 1000.0));
    plus <= most(minus) && minus <= most(plus)
}

/// The halves the sliders are to show for a plot of `halves` whose station needs `least`, and the axes that had to be cut:
/// the longer half gives way, both do when both are over 10 km, none below what the station needs. A station that needs
/// more than X4's 20 km itself is shown shorter all the same: its menu must open.
fn cut(halves: &Halves, least: &Halves) -> (Halves, [bool; AXES]) {
    let (mut shown, mut cut) = (*halves, [false; AXES]);
    for axis in 0..AXES {
        let other = axis + AXES;
        let (plus, minus) = (halves[axis], halves[other]);
        if fits(plus, minus) {
            continue;
        }
        let middle = MOST_METRES / 2.0;
        let low = if minus <= middle { minus } else { (MOST_METRES - plus).max(middle) };
        let low = low.min(MOST_METRES - least[axis]).max(least[other]).clamp(0.0, MOST_METRES);
        (shown[axis], shown[other], cut[axis]) = (MOST_METRES - low, low, true);
    }
    (shown, cut)
}

/// What X4 has to add for `want` where the plot stands at `stands`, and whether an axis was held at X4's limit: a half
/// that would grow past it grows less; none gets shorter by that than it stands.
fn change(want: &Halves, stands: &Halves) -> (Halves, bool) {
    let (mut change, mut held) = ([0.0; 6], false);
    for axis in 0..AXES {
        let other = axis + AXES;
        if !asked(want[axis]) || !asked(want[other]) {
            continue;
        }
        let mut half = [want[axis], want[other]];
        for n in 0..2 {
            let stood = stands[[axis, other][n]];
            if !fits(half[0], half[1]) && half[n] > stood {
                half[n] = (MOST_METRES - half[1 - n]).max(stood);
                held = true;
            }
        }
        change[axis] = half[0] - stands[axis];
        change[other] = half[1] - stands[other];
    }
    (change, held)
}

/// This player's plots.
static BOOK: Cell<Book> = Cell::new(Book::EMPTY);
/// Sizes this player asked for; those counted from an own size on its way; axes held at X4's limit (every PC the same).
static COUNTS: [AtomicI64; 3] = [const { AtomicI64::new(0) }; 3];
/// Reads by a menu that showed a plot cut; sizes sent that put a cut axis right.
static CUTS: [AtomicI64; 2] = [const { AtomicI64::new(0) }; 2];
/// The halves of the plot resized last, as X4 was told (every PC the same).
static LAST: Cell<Halves> = Cell::new([0.0; 6]);

/// `body` with this player's plots (the UI's thread alone).
fn with_book<R>(body: impl FnOnce(&mut Book) -> R) -> R {
    let mut book = BOOK.get();
    let answer = body(&mut book);
    BOOK.set(book);
    answer
}

/// A session arms: nothing is on its way.
pub fn forget() {
    BOOK.set(Book::EMPTY);
    LAST.set([0.0; 6]);
    for count in COUNTS.iter().chain(&CUTS) {
        count.store(0, SeqCst);
    }
}

/// The halves to reach for a menu's `change` of the plot of `station`, which stands at `stands`.
pub fn ask(station: u64, change: &Halves, stands: &Halves, step: u64) -> Halves {
    with_book(|book| book.wish(station, change, stands, step))
}

/// That wish is in the open batch.
pub fn sent(station: u64, want: &Halves, stands: &Halves, step: u64) {
    let ahead = with_book(|book| book.sent(station, want, stands, step));
    // an axis too long as it stands, and shorter now
    let rights = |n: usize| {
        asked(want[n])
            && !fits(stands[n], stands[n + AXES])
            && want[n] + want[n + AXES] < stands[n] + stands[n + AXES]
    };
    CUTS[1].fetch_add(i64::from((0..AXES).any(rights)), SeqCst);
    COUNTS[0].fetch_add(1, SeqCst);
    COUNTS[1].fetch_add(i64::from(ahead), SeqCst);
}

/// This player's own resize of `station` is at its step.
pub fn landed(station: u64, step: u64) {
    with_book(|book| book.landed(station, step));
}

/// At the apply, on every PC: what X4 has to add to a plot that stands at `stands` for the halves `want`. All zero: X4
/// is not to be called (each call lays the small traffic round the station anew).
pub fn reach(want: &Halves, stands: &Halves) -> Halves {
    let (change, held) = change(want, stands);
    COUNTS[2].fetch_add(i64::from(held), SeqCst);
    LAST.set(core::array::from_fn(|n| stands[n] + change[n]));
    change
}

/// A menu reads the plot of `station`, which stands at `stands` and whose station needs `least`: what it is to show.
pub fn show(station: u64, stands: &Halves, least: &Halves, step: u64) -> (Shown, Halves) {
    let (shown, halves) = with_book(|book| book.show(station, stands, least, step));
    CUTS[0].fetch_add(i64::from(shown == Shown::Cut), SeqCst);
    (shown, halves)
}

/// In UI_BUILD_STATUS: `plot=` sizes this player asked for / of them counted from an own size on its way / axes held at
/// X4's limit at the apply; `plot_cut=` reads by a menu that showed a plot cut to the limit / sizes sent that put such a
/// plot right; `plot_at=` the halves of the plot resized last, in metres.
pub fn fields(row: &mut Row<'_>) {
    row.key("plot");
    for (n, count) in COUNTS.iter().enumerate() {
        row.append_text(if n == 0 { "" } else { "/" }).append_i64(count.load(SeqCst));
    }
    row.i64("plot_cut", CUTS[0].load(SeqCst)).append_text("/").append_i64(CUTS[1].load(SeqCst));
    row.key("plot_at");
    for (n, half) in LAST.get().into_iter().enumerate() {
        row.append_text(if n == 0 { "" } else { "/" }).append_i64(to_i64_c(f64::from(half)));
    }
}

/// The C half's way in (ui_build/plot.h; the library takes C there).
mod to_c {
    use core::ffi::c_char;

    use x4::Row;
    use x4::c::{put, refer};

    use super::Halves;

    /// C's six floats (its own array: never NULL).
    fn halves<'a>(at: *const Halves) -> &'a Halves {
        refer(at).expect("plot_size: six halves")
    }

    x4::c_api_function! { [] x4plot forget() = super::forget() }
    x4::c_api_function! {
        [] x4plot ask(station: u64, change: *const Halves, stands: *const Halves, step: u64, want: *mut Halves) -> i32 = {
            put(want, super::ask(station, halves(change), halves(stands), step));
            1
        }
    }
    x4::c_api_function! {
        [] x4plot sent(station: u64, want: *const Halves, stands: *const Halves, step: u64) =
            super::sent(station, halves(want), halves(stands), step)
    }
    x4::c_api_function! { [] x4plot landed(station: u64, step: u64) = super::landed(station, step) }
    x4::c_api_function! {
        [] x4plot reach(want: *const Halves, stands: *const Halves, change: *mut Halves) -> i32 = {
            let add = super::reach(halves(want), halves(stands));
            put(change, add);
            i32::from(add != [0.0; 6])
        }
    }
    x4::c_api_function! {
        [] x4plot show(station: u64, stands: *const Halves, least: *const Halves, step: u64, shown: *mut Halves) -> i32 = {
            let (what, show) = super::show(station, halves(stands), halves(least), step);
            put(shown, show);
            what as i32
        }
    }
    x4::c_api_function! { [] x4plot text(out: *mut c_char, room: u32) -> i32 = {
        let mut row = Row::continue_c(out, room as usize);
        super::fields(&mut row);
        row.end()
    } }
}

#[cfg(test)]
mod tests {
    use super::Shown::{Cut, Own, Stands};
    use super::{Book, Halves, MOST_METRES, UNASKED, asked, change, cut, fits};

    /// A station without modules.
    const NONE: Halves = [0.0; 6];
    /// A plot of 4 km.
    const FOUR: Halves = [2000.0; 6];

    /// `metres` more towards +y.
    fn up(metres: f32) -> Halves {
        [0.0, metres, 0.0, 0.0, 0.0, 0.0]
    }

    /// X4's function: it adds.
    fn add(stands: &mut Halves, want: &Halves) -> bool {
        let (change, held) = change(want, stands);
        for (half, change) in stands.iter_mut().zip(change) {
            *half += change;
        }
        held
    }

    /// The player draws the height to 12 km and, though the menu shows it from then on, twice more: 12 km stand, not 32.
    #[test]
    fn a_size_drawn_again_before_it_landed_is_not_added_again() {
        let (mut book, mut plot, mut out) = (Book::EMPTY, FOUR, [[0.0; 6]; 3]);
        for (n, want) in out.iter_mut().enumerate() {
            let (what, shown) = book.show(7, &plot, &NONE, 100);
            assert_eq!((what, shown[1]), if n == 0 { (Stands, 2000.0) } else { (Own, 12_000.0) });
            *want = book.wish(7, &up(12_000.0 - shown[1]), &plot, 100);
            assert_eq!((asked(want[1]), book.sent(7, want, &plot, 100)), (n == 0, n > 0));
        }
        for want in &out {
            book.landed(7, 105);
            assert!(!add(&mut plot, want));
        }
        assert_eq!(plot, [2000.0, 12_000.0, 2000.0, 2000.0, 2000.0, 2000.0]);
        assert_eq!(book.show(7, &plot, &NONE, 110), (Stands, plot));
    }

    /// The same wish three times, by whatever way: one size.
    #[test]
    fn the_same_size_three_times_is_one_size() {
        let mut plot = FOUR;
        let want = Book::EMPTY.wish(7, &up(10_000.0), &FOUR, 1);
        for _ in 0..3 {
            assert!(!add(&mut plot, &want));
        }
        assert_eq!(plot[1], 12_000.0);
    }

    /// A drag is many calls: each counts from the one before, though none has landed.
    #[test]
    fn a_drag_counts_on_from_its_own_steps() {
        let (mut book, mut plot) = (Book::EMPTY, FOUR);
        let _ = book.show(7, &plot, &NONE, 1);
        let mut out = [[0.0; 6]; 4];
        for want in &mut out {
            *want = book.wish(7, &up(1000.0), &plot, 2);
            let _ = book.sent(7, want, &plot, 2);
        }
        for want in &out {
            assert!(!add(&mut plot, want));
        }
        assert_eq!(plot[1], 6000.0);
    }

    /// Two players of one company draw both halves of an axis at the same time: the axis is what one of them saw.
    #[test]
    fn two_players_do_not_pass_the_limit_together() {
        let (one, two) = (Book::EMPTY, Book::EMPTY);
        let mut plot = FOUR;
        let high = one.wish(7, &up(16_000.0), &plot, 1);
        let low = two.wish(7, &[0.0, 0.0, 0.0, 0.0, 16_000.0, 0.0], &plot, 1);
        assert!(!add(&mut plot, &high) && !add(&mut plot, &low));
        assert_eq!((plot[1], plot[4]), (2000.0, 18_000.0));
        assert!(fits(plot[1], plot[4]));
    }

    /// An axis is held at X4's 20 km; what stands is not cut, and getting smaller is always let through.
    #[test]
    fn the_limit_holds_growth_only() {
        let mut plot = FOUR;
        assert!(add(&mut plot, &[UNASKED, 15_000.0, UNASKED, UNASKED, 9000.0, UNASKED]));
        assert_eq!((plot[1], plot[4]), (11_000.0, 9000.0));
        let mut high = [2000.0, 32_000.0, 2000.0, 2000.0, 2000.0, 2000.0];
        assert!(!fits(high[1], high[4]));
        assert!(!add(&mut high, &[UNASKED, 25_000.0, UNASKED, UNASKED, 2000.0, UNASKED]));
        assert_eq!((high[1], high[4]), (25_000.0, 2000.0));
        assert!(add(&mut high, &[UNASKED, 25_000.0, UNASKED, UNASKED, 5000.0, UNASKED]));
        assert_eq!((high[1], high[4]), (25_000.0, 2000.0));
    }

    /// X4's own rule for its sliders.
    #[test]
    fn x4_shows_twenty_kilometres_an_axis() {
        assert!(fits(10_000.0, 10_000.0) && fits(18_000.0, 2000.0) && fits(MOST_METRES, 0.0));
        assert!(!fits(18_001.0, 2000.0) && !fits(12_000.0, 9000.0) && !fits(0.0, 21_000.0));
        assert!(fits(30_000.0, 30_000.0));
    }

    /// A size that never lands (its batch was lost) is let go of; another player's change shows as soon as none is out.
    #[test]
    fn a_lost_size_is_forgotten() {
        let mut book = Book::EMPTY;
        let _ = book.show(7, &FOUR, &NONE, 1000);
        let want = book.wish(7, &up(3000.0), &FOUR, 1000);
        let _ = book.sent(7, &want, &FOUR, 1000);
        assert_eq!(book.show(7, &FOUR, &NONE, 1600).1[1], 5000.0);
        assert_eq!(book.show(7, &FOUR, &NONE, 1601), (Stands, FOUR));
        let grown = [3000.0; 6];
        assert_eq!(book.show(7, &grown, &NONE, 1602), (Stands, grown));
        // a menu left open for long counts from what it shows, while the plot stands as it did
        assert_eq!(book.wish(7, &up(1000.0), &grown, 90_000)[1], 4000.0);
        assert_eq!(book.wish(7, &up(1000.0), &FOUR, 90_000)[1], 3000.0);
        // an earlier step: another session
        assert_eq!(book.show(7, &FOUR, &NONE, 5), (Stands, FOUR));
    }

    /// Many plots: the oldest word gives way.
    #[test]
    fn a_ninth_plot_takes_the_oldest_place() {
        let mut book = Book::EMPTY;
        for station in 1..=9 {
            let _ = book.show(station, &FOUR, &NONE, station);
        }
        let want = book.wish(9, &up(1000.0), &[0.0; 6], 10);
        assert_eq!(want[1], 3000.0);
        let want = book.wish(1, &up(1000.0), &[0.0; 6], 10);
        assert_eq!(want[1], 1000.0);
    }

    /// A plot of a save of before, 32 km up and 2 down, on a station that needs 3 km up: the menu opens with 18 and 2; a
    /// move of another slider puts the height right, on every PC, and leaves the third axis alone.
    #[test]
    fn a_plot_too_long_already_opens_and_is_put_right() {
        let mut book = Book::EMPTY;
        let mut plot = [2000.0, 32_000.0, 2000.0, 2000.0, 2000.0, 2000.0];
        let least = [1000.0, 3000.0, 1000.0, 1000.0, 1000.0, 1000.0];
        let (what, shown) = book.show(7, &plot, &least, 10);
        assert_eq!((what, shown), (Cut, [2000.0, 18_000.0, 2000.0, 2000.0, 2000.0, 2000.0]));
        // the page stays open for long; then the width is drawn one kilometre wider
        let want = book.wish(7, &[1000.0, 0.0, 0.0, 0.0, 0.0, 0.0], &plot, 50_000);
        assert_eq!(want, [3000.0, 18_000.0, UNASKED, 2000.0, 2000.0, UNASKED]);
        let _ = book.sent(7, &want, &plot, 50_000);
        assert_eq!(
            book.show(7, &plot, &least, 50_001),
            (Own, [3000.0, 18_000.0, 2000.0, 2000.0, 2000.0, 2000.0])
        );
        book.landed(7, 50_004);
        assert!(!add(&mut plot, &want));
        assert_eq!(
            book.show(7, &plot, &least, 50_010),
            (Stands, [3000.0, 18_000.0, 2000.0, 2000.0, 2000.0, 2000.0])
        );
    }

    /// The too long half itself drawn down: to where the player lets go.
    #[test]
    fn a_plot_too_long_is_drawn_down_from_what_is_shown() {
        let (mut book, mut plot) = (Book::EMPTY, [2000.0, 32_000.0, 2000.0, 2000.0, 2000.0, 2000.0]);
        let (_, shown) = book.show(7, &plot, &NONE, 10);
        let want = book.wish(7, &up(5000.0 - shown[1]), &plot, 10);
        assert!(!add(&mut plot, &want));
        assert_eq!(plot, [2000.0, 5000.0, 2000.0, 2000.0, 2000.0, 2000.0]);
    }

    /// Whatever stands and whatever the station needs, the sliders can show it, and no size goes out below the need.
    #[test]
    fn every_plot_can_be_shown_and_keeps_its_station() {
        for n in 0..41_u32 * 41 * 12 * 12 {
            let part = |by: u32, of: u32| f32::from((n / by % of) as u16);
            let (plus, minus) = (part(1, 41) * 1000.0, part(41, 41) * 1000.0);
            let least = [part(41 * 41, 12) * 1250.0, part(41 * 41 * 12, 12) * 1250.0];
            let least = [least[0].min(plus), least[1].min(minus)];
            let plot = [2000.0, plus, 2000.0, 2000.0, minus, 2000.0];
            let need = [0.0, least[0], 0.0, 0.0, least[1], 0.0];
            let (shown, is_cut) = cut(&plot, &need);
            assert!(fits(shown[1], shown[4]), "{plot:?} {need:?} {shown:?}");
            assert_eq!(is_cut, [false, !fits(plus, minus), false]);
            if least[0] + least[1] <= MOST_METRES {
                assert!(shown[1] >= least[0] && shown[4] >= least[1], "{plot:?} {need:?} {shown:?}");
            }
            let mut book = Book::EMPTY;
            let _ = book.show(7, &plot, &need, 1);
            let want = book.wish(7, &[1000.0, 0.0, 0.0, 0.0, 0.0, 0.0], &plot, 1);
            let mut after = plot;
            let _ = add(&mut after, &want);
            assert!(after[1] >= least[0] && after[4] >= least[1], "{plot:?} {need:?} {after:?}");
            assert!(
                after[1] <= plus.max(1.0) && after[4] <= minus.max(1.0).max(MOST_METRES - after[1]),
                "{plot:?} {after:?}"
            );
        }
    }
}
