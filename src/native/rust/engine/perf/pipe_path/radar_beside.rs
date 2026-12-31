//! X4MP_PATH_EARLY=3: the radar's search goes on beside X4's menus, too, and is home before the picture (`early`).
//! What it reads there is what it reads with 1 and 2, but for one thing: an object's place. X4's scan asks its
//! GetWorldTransform for it (four calls: a contact's entry, the parts of a station near a beacon, the reach of a
//! sector's map), which goes up the view bank written last; in the menus our display layers put drawn places into that
//! bank (`drawn`). Thousands of questions a step: X4's pointers are not lent back for them, or the menus would show an
//! undrawn ship now and then. With a drawn place on the way X4's own function is asked about stand-ins: links of ours
//! with X4's parents and X4's blocks, nothing else in them. So the answer is X4's, bit for bit, by X4's own code. Without
//! one X4 answers as always; when a display layer has changed a pointer meanwhile the answer is made again from stand-ins.
//! The search never holds the display layers up: their changes are counted (`drawn::settled`).
//! Two rare ones go the path helpers' way (`drawn::with_own_places`): a link without a block (X4 works the pose out), and
//! a frame that is not above the object.
//!
//! Only the four calls change, only with 3, and only while an early search is out; the answer elsewhere is X4's.
//! A guard: now and then a question without a drawn place is asked both ways and the answers are compared.
//!
//! Row (PATH_PARALLEL): pr_asks the search's questions beside the menus, pr_drawn those with a drawn place on the way,
//! pr_again those X4 had answered while a place was changed, pr_live / pr_far the two rare ones, pr_checked / pr_unlike
//! the guard's (unlike must be 0; pr_first the first such object's runtime ID).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, component_view_cache};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::{drawn, early};

/// X4's GetWorldTransform(object, out, frame, flag): 16 floats in and out.
type Ask = extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void;

/// Its place.
const ASK: u32 = 0x003d_de10;
/// The radar's four calls of it: a contact's entry; a station's parts near a beacon; the reach of a sector's map, twice.
static CALLS: [facts::Site; 4] = [
    facts::Site::new(0x010c_b052, &[], None, ASK, SiteKind::Call, 0),
    facts::Site::new(0x010b_50ca, &[], None, ASK, SiteKind::Call, 0),
    facts::Site::new(0x010b_b908, &[], None, ASK, SiteKind::Call, 0),
    facts::Site::new(0x010b_ba58, &[], None, ASK, SiteKind::Call, 0),
];
/// Bytes of the page with the jump.
const PAGE: usize = 4096;
/// Links from an object up to its frame, at most (a ship in a dock in a station: five).
const LINKS: usize = 12;
/// Banks of the view cache.
const BANKS: usize = 2;
/// Every how many questions without a drawn place the guard asks both ways.
const CHECK_EVERY: u64 = 61;
/// Floats of an answer.
const FLOATS: usize = 16;

/// The four calls while they are ours.
static SITES: [Site; 4] = [const { Site::new() }; 4];
/// The jump to `place` (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// Questions of the search beside the menus.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Of them: with a drawn place on the way, answered from stand-ins.
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// Of them: answered again, a place was changed meanwhile.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Of them: a link without a block; the frame not above the object.
static RARE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Asked both ways; of those, unlike; the first such object's runtime ID.
static CHECKED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// A link of ours in the place of one of X4's components: only the words X4's question reads.
#[repr(C, align(64))]
struct StandIn([u64; STAND_WORDS]);
/// Its words.
const STAND_WORDS: usize = (component::VIEW_CACHE + BANKS * component::VIEW_CACHE_STRIDE) / 8;

impl StandIn {
    /// Nothing in it: no parent, no block.
    const EMPTY: Self = Self([0; STAND_WORDS]);

    /// `parent` and `block` in both banks.
    fn set(&mut self, parent: u64, block: Address) {
        for bank in 0..BANKS {
            let cache = (component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE) / 8;
            self.0[cache] = parent;
            self.0[cache + component_view_cache::proposed::POSE_BLOCK / 8] = block.value() as u64;
        }
    }
}

/// How a question is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// By X4 as it stands: no drawn place on the way.
    Plain,
    /// By X4 from stand-ins.
    Stands,
    /// A link without a block.
    Live = 2,
    /// The frame is not above the object.
    Far = 3,
}

/// The links from an object up to its frame: X4's own blocks and how many.
struct Links {
    /// X4's own block of each.
    blocks: [Address; LINKS],
    /// How many below the frame.
    count: usize,
    /// How to ask.
    way: Way,
}

/// The links of `object` below `frame` (NULL: all of them) in the view bank `bank`; `own` gives X4's block behind a drawn one.
fn links(bank: usize, object: Address, frame: Address, own: impl Fn(Address) -> Option<Address>) -> Links {
    let mut found = Links { blocks: [Address::NULL; LINKS], count: 0, way: Way::Plain };
    let mut link = object;
    let mut live = false;
    while link != frame {
        if link.is_null() || found.count == LINKS {
            found.way = Way::Far;
            return found;
        }
        let cache = link.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
        let block = cache.offset(component_view_cache::proposed::POSE_BLOCK).load_plain::<Address>();
        let behind = if block.is_null() { None } else { own(block) };
        live |= block.is_null();
        if behind.is_some() {
            found.way = Way::Stands;
        }
        found.blocks[found.count] = behind.unwrap_or(block);
        found.count += 1;
        link = cache.load_plain::<Address>();
    }
    if live {
        found.way = Way::Live;
    }
    found
}

/// X4's `ask` about stand-ins with the blocks of `links`, `framed`: up to a frame; `out` as X4's caller gave it.
fn from_stand_ins(links: &Links, framed: bool, out: *mut f32, flag: u64, ask: Ask) {
    let mut stands = [const { StandIn::EMPTY }; LINKS + 1];
    let at = |n: usize, stands: &[StandIn; LINKS + 1]| &raw const stands[n] as u64;
    for n in 0..links.count {
        let parent = if framed || n + 1 < links.count { at(n + 1, &stands) } else { 0 };
        stands[n].set(parent, links.blocks[n]);
    }
    let first = (&raw mut stands[0]).cast();
    let frame = if framed { (&raw mut stands[links.count]).cast() } else { core::ptr::null_mut() };
    let _ = ask(first, out, frame, flag);
}

/// The 16 floats at `out`, bit for bit.
fn bits(out: *mut f32) -> [u32; FLOATS] {
    Address::new(out as usize).load_plain::<[u32; FLOATS]>()
}

/// One question of the search beside the menus: X4's answer from X4's own places.
fn answer(object: *mut c_void, out: *mut f32, frame: *mut c_void, flag: u64, ask: Ask) -> *mut c_void {
    let [from, to] = [object, frame].map(|end| Address::new(end as usize));
    let asked = ASKS.fetch_add(1, Relaxed);
    let bank = image::load_value::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX) as usize & 1;
    let (links, changes) = drawn::settled(|own| links(bank, from, to, own));
    let framed = !to.is_null();
    match links.way {
        Way::Plain => {
            let mut given = bits(out);
            let answer = ask(object, out, frame, flag);
            let again = !drawn::stands_since(changes);
            if again || (asked.is_multiple_of(CHECK_EVERY) && links.count != 0) {
                from_stand_ins(&links, framed, given.as_mut_ptr().cast(), flag, ask);
                if again {
                    AGAIN.fetch_add(1, Relaxed);
                    Address::new(out as usize).store_plain::<[u32; FLOATS]>(given);
                } else {
                    compared(from, bits(out) == given);
                }
            }
            answer
        }
        Way::Stands => {
            DRAWN.fetch_add(1, Relaxed);
            from_stand_ins(&links, framed, out, flag, ask);
            out.cast()
        }
        rare => {
            RARE[rare as usize - Way::Live as usize].fetch_add(1, Relaxed);
            drawn::with_own_places([from, to], || ask(object, out, frame, flag))
        }
    }
}

/// One comparison of the guard.
fn compared(object: Address, same: bool) {
    CHECKED[0].fetch_add(1, Relaxed);
    if !same && CHECKED[1].fetch_add(1, Relaxed) == 0 {
        CHECKED[2].store(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), Relaxed);
    }
}

/// In X4's place, the radar's question for a place.
extern "C" fn place(object: *mut c_void, out: *mut f32, frame: *mut c_void, flag: u64) -> *mut c_void {
    let Some(ask) = image::address(ASK).as_c_fn::<Ask>() else { return core::ptr::null_mut() };
    if early::radar_beside() { answer(object, out, frame, flag, ask) } else { ask(object, out, frame, flag) }
}

/// At the arm of 3: the four calls ours. False: refused, X4's again.
pub(super) fn arm() -> bool {
    for counter in [&ASKS, &DRAWN, &AGAIN].into_iter().chain(&RARE).chain(&CHECKED) {
        counter.store(0, Relaxed);
    }
    let taken = CALLS.iter().zip(&SITES).all(|(fact, site)| take(fact, site));
    if !taken {
        let _ = restore();
    }
    taken
}

/// One call to our jump.
fn take(fact: &'static facts::Site, site: &'static Site) -> bool {
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"pipe_path", None);
    let stub = STUB.get().or_else(|| Stub::near(fact, Code::of(place as Ask), |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    site.aim_call(fact, c"pipe_path", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls back. False: someone else changed one.
pub(super) fn restore() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// Not installed, or still ours (the tick check).
pub(super) fn owned() -> bool {
    SITES.iter().all(|site| !site.installed() || site.owned())
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    for (key, value) in [
        ("pr_asks", &ASKS),
        ("pr_drawn", &DRAWN),
        ("pr_again", &AGAIN),
        ("pr_live", &RARE[0]),
        ("pr_far", &RARE[1]),
        ("pr_checked", &CHECKED[0]),
        ("pr_unlike", &CHECKED[1]),
        ("pr_first", &CHECKED[2]),
    ] {
        row.u64(key, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block that adds `n`, as X4's blocks move by their own: one float is enough here.
    fn block(n: f32) -> [f32; FLOATS] {
        [n; FLOATS]
    }

    /// X4's question as its own function goes: from the object up to the frame by the parents in bank 1, every block's
    /// first float read; `out` times two plus it at each link, so that the order counts.
    extern "C" fn walk(object: *mut c_void, out: *mut f32, frame: *mut c_void, _flag: u64) -> *mut c_void {
        let [mut link, frame] = [object, frame].map(|end| Address::new(end as usize));
        let out_at = Address::new(out as usize);
        while link != frame {
            let cache = link.offset(component::VIEW_CACHE + component::VIEW_CACHE_STRIDE);
            let block = cache.offset(component_view_cache::proposed::POSE_BLOCK).load_plain::<Address>();
            out_at.store_plain::<f32>(out_at.load_plain::<f32>() * 2.0 + block.load_plain::<f32>());
            link = cache.load_plain::<Address>();
        }
        out.cast()
    }

    /// Three links, the ship's block a drawn one: the stand-ins answer what X4 would from its own blocks, the rows stay
    /// as they are, and without a drawn place X4 is asked as it stands.
    #[test]
    fn a_drawn_ship_is_asked_from_stand_ins() {
        let [ship, zone, drawn] = [3.0, 5.0, 900.0].map(block);
        let at = |block: &[f32; FLOATS]| Address::new(block.as_ptr() as usize);
        let mut chain = [const { StandIn::EMPTY }; 3];
        let ends = [0, 1, 2].map(|n| &raw const chain[n] as u64);
        chain[0].set(ends[1], at(&ship));
        chain[1].set(ends[2], at(&zone));
        let [from, _, frame] = ends.map(|end| Address::new(end as usize));
        let own = |block: Address| (block == at(&drawn)).then(|| at(&ship));
        let ask = |from: Address| {
            let mut out = block(1.0);
            walk(from.as_c().cast(), out.as_mut_ptr(), frame.as_c().cast(), 0);
            out[0]
        };
        let right = ask(from);
        assert_eq!((links(1, from, frame, own).way, right), (Way::Plain, 15.0));
        chain[0].set(ends[1], at(&drawn));
        let found = links(1, from, frame, own);
        assert_eq!((found.way, found.count, ask(from) == right), (Way::Stands, 2, false));
        let mut out = block(1.0);
        from_stand_ins(&found, true, out.as_mut_ptr(), 0, walk);
        assert_eq!(out[0], right);
        assert_eq!(chain[0].0[component::VIEW_CACHE / 8 + 5], at(&drawn).value() as u64);
        // Without a frame the way goes on until there is no parent.
        let all = links(1, from, Address::NULL, own);
        assert_eq!((all.count, all.way), (3, Way::Live));
        chain[1].set(0, at(&zone));
        let all = links(1, from, Address::NULL, own);
        let mut out = block(1.0);
        from_stand_ins(&all, false, out.as_mut_ptr(), 0, walk);
        assert_eq!((all.count, all.way, out[0]), (2, Way::Stands, right));
    }

    /// A link without a block is X4's to work out, also under a drawn one; a frame that is not above the object, too.
    #[test]
    fn the_rare_ones_are_told() {
        let ship = block(3.0);
        let at = Address::new(ship.as_ptr() as usize);
        let mut chain = [const { StandIn::EMPTY }; 3];
        let ends = [0, 1, 2].map(|n| &raw const chain[n] as u64);
        chain[0].set(ends[1], at);
        chain[1].set(ends[2], Address::NULL);
        let [from, zone, frame] = ends.map(|end| Address::new(end as usize));
        assert_eq!(links(0, from, frame, |_| Some(at)).way, Way::Live);
        assert_eq!(links(0, from, zone, |_| None).way, Way::Plain);
        assert_eq!(links(0, zone, from, |_| None).way, Way::Far);
        assert_eq!(
            (links(0, from, from, |_| None).way, links(0, from, from, |_| None).count),
            (Way::Plain, 0)
        );
    }

    /// The words are where X4 reads them: the parent, and the block five words on, in both banks.
    #[test]
    fn a_stand_in_has_x4s_words() {
        let mut one = StandIn::EMPTY;
        one.set(7, Address::new(9));
        let filled = one.0.iter().enumerate().filter(|(_, word)| **word != 0).map(|(n, word)| (n * 8, *word));
        assert!(filled.eq([(0xe0, 7), (0x108, 9), (0x160, 7), (0x188, 9)]));
    }
}
