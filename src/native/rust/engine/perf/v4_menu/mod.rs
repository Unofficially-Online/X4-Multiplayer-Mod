//! X4's menus with the still parts left out (`X4MP_V4_MENU`, default `2`; `0` off).
//!
//! X4 makes a menu or the open map from a stock of some 170 rows with 13 cells each, all of them parts of one panel, and
//! walks the whole stock in every step: once for what is on and at which time (`Presentation::Update`'s walk), once for
//! the places of all nodes (the scene's). Most cells stand still, and most of the stock is not shown at all.
//! Here a component (a cell, a button, a symbol) falls asleep when nothing in it changed in a whole walk and nothing can
//! change by itself (`walk.rs`). A sleeper is left out of the first walk, and out of the second when nothing of it is
//! drawn. X4 writes down every element that changes and every new slide, and those lists wake the components around it:
//! before X4 clears them, before the walk, and before the scene takes the changes over. Time in X4's UI is worked out
//! from the panel's clock, never counted on, so a sleeper has missed nothing; its own element's time goes on. Whatever we should not have been told of
//! is seen within `asleep::ROUND` steps, and counted (`v4m_untold=`, wanted 0).
//!
//! `1`: our walk with nobody left out; what the sleepers claim is checked. `2`: they are left out. `X4MP_AB` with
//! `X4MP_AB_OF=v4_menu` runs X4's own walk by turns in the same game.
//! Only the panel of the menus. Presentation only: each client may do it or not. Threads: whoever runs the UI move.
mod asleep;
mod clock;
mod element;
#[cfg(test)]
mod tests;
mod walk;
mod x4_needs;

use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{anark_presentation, anark_presentation_player, anark_scene};
use x4::hook::Code;
use x4::patch::{self, Site, Stub};
use x4::{Address, Cell, Row, gate, image, pin_ok};

use super::{ab, switches};
use crate::presentation::ui::hud_boxes::c_api::{self, walk as scenes};
use clock::Part;
use element::Element;
use x4_needs::{
    CALL, CALL_BLOCK, COMPONENT_RECORD, COMPONENT_SLIDE, COMPONENT_TIME, END, NAMES, NODES, NODES_SLOT,
    PANEL_COMPONENTS, PANEL_LISTS, PART, PART_PANEL, PART_SET_FLAG, PUSH, RECORD_LENGTH, RECORD_OFFSET,
    RECORD_PLAY, ROOT, SCENE_CHANGED, SCENE_CHANGED_COUNT, SET_FLAG, TAKE, TAKE_SLOT, WALK, list,
};

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Our walk, nobody left out, the claims checked.
const CHECK: u32 = 1;
/// The sleepers are left out.
const ON: u32 = 2;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// X4's update of a panel: the panel, the time in milliseconds.
type Update = extern "C" fn(Opaque, u32);
/// X4's walk: the panel's scene part, the first element, the panel's time.
type Walk = extern "C" fn(Address, Address, i32);
/// X4's hand-over to the nodes: the scene.
type OfScene = extern "C" fn(Address);
/// X4's walk over the nodes: the scene, the node it begins at (the scene's +0x18; X4: 0x13aa592).
type NodeWalk = extern "C" fn(Address, Address);
/// X4's update of a panel.
const UPDATE: u32 = anark_presentation_player::proposed::function::UPDATE.rva;
/// Its place in the panel's table.
const UPDATE_SLOT: usize = anark_presentation_player::proposed::slot::UPDATE.offset();
/// The menus' panel, by its file's name.
const MENUS: &[u8] = b"widget_fullscreen.";
/// A menu is open when at least so many elements are on.
const OPEN: u32 = 1000;

/// 0 not tried, 1 X4's four calls are ours, 2 they are not.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The panels' table entry (found at a live panel: the build table does not map that table).
static UPDATE_ENTRY: AtomicUsize = AtomicUsize::new(0);
/// X4's call of the walk.
static SITE: Site = Site::new();
/// The bytes of its jump's page.
const PAGE: usize = 4096;
/// Its jump to ours (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The menus' panel, 0 not met yet.
static PANEL: AtomicUsize = AtomicUsize::new(0);
/// The menus' panel with its text's address (`word_of`): known again without reading its name.
static MENUS_WORD: AtomicUsize = AtomicUsize::new(0);
/// The updates of the menus' panel: the sleepers' clock. The lockstep's step stands still while a game waits and X4's
/// UI goes on.
static UPDATES: AtomicU64 = AtomicU64::new(0);
/// The names of an element's start and end.
static NAMED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// The panel's time in the last walk.
static LAST: AtomicU32 = AtomicU32::new(0);

/// What the walks met with a menu open: X4's walks and ours.
struct Counts {
    /// Walks.
    walks: [AtomicU64; 2],
    /// Elements that were on.
    on: [AtomicU64; 2],
    /// Elements our walk visited.
    visited: AtomicU64,
    /// Sleepers it left out.
    left: AtomicU64,
    /// Components that stayed awake, by the reason (`walk::Met::awake`).
    awake: [AtomicU64; 6],
    /// The play bits (`stands`) of all components whose time ran, one word.
    plays: AtomicU32,
    /// Sleepers that X4's lists woke.
    woken: AtomicU64,
    /// Sleepers in which something changed without a word.
    untold: AtomicU64,
}

/// They.
static COUNTS: Counts = Counts {
    walks: [const { AtomicU64::new(0) }; 2],
    on: [const { AtomicU64::new(0) }; 2],
    visited: AtomicU64::new(0),
    left: AtomicU64::new(0),
    awake: [const { AtomicU64::new(0) }; 6],
    plays: AtomicU32::new(0),
    woken: AtomicU64::new(0),
    untold: AtomicU64::new(0),
};

/// `X4MP_V4_MENU`'s value: one digit, 1 or 2; anything else is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => CHECK,
        (1, b'2') => ON,
        _ => 0,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let read = parse(switches::setting(c"X4MP_V4_MENU", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// The switch is on or checks.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Our half of a comparison (0 X4's walk, 1 ours).
fn half() -> usize {
    usize::from(ab::on(ab::Change::V4Menu))
}

/// Ours walks: in a session's UI move, and not in the comparison's off half.
fn ours() -> bool {
    STATE.load(Relaxed) == 1 && gate::active() && !gate::loading() && gate::on_frame_thread() && half() == 1
}

/// The address at `offset` of `object`.
fn at(object: Address, offset: usize) -> Address {
    object.offset(offset).load_plain::<Address>()
}

/// The first panel among X4's scenes that is `wanted`; None before X4's UI has one.
fn panel(wanted: impl Fn(Address) -> bool) -> Option<Address> {
    let full = |at: Address| c_api::sample_address(at).filter(|a| !a.is_null());
    let ui = Some(c_api::ui_object()).filter(|a| !a.is_null())?;
    let controller = full(ui.offset(scenes::CONTROLLER))?;
    let manager = full(full(controller.offset(scenes::GAMEFACE))?.offset(scenes::MANAGER))?;
    let count = c_api::sample_u64(manager.offset(scenes::COUNT))?.min(64) as usize;
    let first = full(manager.offset(scenes::SCENES))?;
    let panel_of = |n: usize| full(full(first.offset(8 * n))?.offset(scenes::OWNER));
    (0..count).filter_map(panel_of).find(|panel| wanted(*panel))
}

/// Panels that are not the menus', each with its text's address (a word of both), by the panel's address.
static OTHERS: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];

/// The panel is that of the menus.
fn is_menus(panel: Address) -> bool {
    let path = at(panel, anark_presentation::proposed::PATH);
    let word = word_of(panel.value(), path.value());
    if MENUS_WORD.load(Relaxed) == word {
        return true;
    }
    let other = &OTHERS[(panel.value() >> 6) % OTHERS.len()];
    if other.load(Relaxed) == word {
        return false;
    }
    let menus = named(path);
    if menus { &MENUS_WORD } else { other }.store(word, Relaxed);
    menus
}

/// A panel and its text in one word: a new panel at an old one's place has another text.
fn word_of(panel: usize, path: usize) -> usize {
    panel.rotate_left(32) ^ path
}

/// The text at `path` has the menus' name in it.
fn named(path: Address) -> bool {
    let mut last = [0_u8; MENUS.len()];
    // The name's bytes run through `last`: no text of X4's is longer than 200.
    for n in 0..200 {
        let Some(c) = path.offset(n).read::<u8>().filter(|c| *c != 0) else { return false };
        last.rotate_left(1);
        last[MENUS.len() - 1] = c.to_ascii_lowercase();
        if last == *MENUS {
            return true;
        }
    }
    false
}

/// Frame thread, a step begins: X4's four calls become ours once its UI has a panel.
pub(crate) fn step_begin() {
    if !requested() || STATE.load(Relaxed) != 0 {
        return;
    }
    let Some(any) = panel(|_| true) else { return };
    asleep::forget();
    PANEL.store(0, Relaxed);
    UPDATE_ENTRY.store(at(any, 0).offset(UPDATE_SLOT).value(), Relaxed);
    let armed = known(any) && take_over();
    if !armed {
        let _ = put_back();
    }
    STATE.store(if armed { 1 } else { 2 }, Relaxed);
}

/// X4's code is the one we read.
fn known(panel: Address) -> bool {
    let set_flag = at(panel.offset(PART), 0).offset(PART_SET_FLAG).load_plain::<Address>();
    [&WALK, &CALL_BLOCK, &END, &PUSH, &SET_FLAG, &TAKE].into_iter().all(pin_ok)
        && image::mapped(UPDATE)
        && image::mapped(NODES)
        && set_flag == SET_FLAG.entry()
        && read_names()
}

/// The names of start and end, from where X4's walk reads them.
fn read_names() -> bool {
    NAMES.iter().zip(&NAMED).all(|((offset, opcode), name)| {
        let code = WALK.entry().offset(*offset);
        let to = code.offset(2).load_plain::<i32>();
        let word = Address::new((code.value() + 6).wrapping_add_signed(to as isize));
        let read = if code.load_plain::<[u8; 2]>() == *opcode { word.read::<u32>() } else { None };
        name.store(read.unwrap_or(0), Relaxed);
        read.is_some_and(|read| read != 0)
    })
}

/// The three table entries: the place, X4's function, ours.
fn entries() -> [(Address, Address, Address); 3] {
    let scene = image::address(anark_scene::global::VTABLE.rva);
    [
        (
            Address::new(UPDATE_ENTRY.load(Relaxed)),
            image::address(UPDATE),
            Code::of::<Update>(panel_update).address(),
        ),
        (scene.offset(TAKE_SLOT), TAKE.entry(), Code::of::<OfScene>(take).address()),
        (scene.offset(NODES_SLOT), image::address(NODES), Code::of::<NodeWalk>(nodes).address()),
    ]
}

/// The entries and the call are ours; false: one was not X4's.
fn take_over() -> bool {
    entries()
        .into_iter()
        .all(|(entry, x4, ours)| entry.load_plain::<Address>() == x4 && patch::swap_entry(entry, x4, ours))
        && call()
}

/// X4's call of the walk goes to ours, through a jump near it.
fn call() -> bool {
    let code = Code::of::<Walk>(elements);
    SITE.aim_call(&CALL, c"v4_menu", None);
    let stub = STUB.get().or_else(|| Stub::near(&CALL, code, |start| SITE.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"v4_menu", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// X4's code as it was; false: something did not go back.
fn put_back() -> bool {
    let mut back = !SITE.installed() || SITE.restore();
    for (entry, x4, ours) in entries() {
        if !entry.is_null() && entry.load_plain::<Address>() == ours {
            back &= patch::swap_entry(entry, ours, x4);
        }
    }
    back
}

/// At the gate's stop: everybody awake, X4's code back.
pub(crate) fn restore() -> bool {
    if STATE.swap(0, Relaxed) == 0 {
        return true;
    }
    leave_panel(PANEL.swap(0, Relaxed));
    MENUS_WORD.store(0, Relaxed);
    put_back()
}

/// The panel at `old` (0 none) is not ours any more: everybody in it awake, their nodes shown again, if X4 still has it.
fn leave_panel(old: usize) {
    if asleep::sleepers() != 0
        && let Some(menus) = panel(|panel| panel.value() == old && is_menus(panel))
    {
        walk::wake_all(Element(at(menus, ROOT)), now());
    }
    asleep::forget();
}

/// The sleepers' clock.
fn now() -> u64 {
    UPDATES.load(Relaxed)
}

/// The panel's lists.
fn lists(panel: Address) -> Address {
    let ask = at(at(panel, 0), PANEL_LISTS).as_c_fn::<extern "C" fn(Address) -> Address>();
    ask.map_or(Address::NULL, |ask| ask(panel))
}

/// Whoever has a changed element or a new slide in one of `which` lists is awake.
fn hear(panel: Address, which: &[usize]) {
    if asleep::sleepers() == 0 {
        return;
    }
    let (lists, root) = (lists(panel), Element(at(panel, ROOT)));
    for one in which {
        let one = lists.offset(*one);
        wake(at(one, list::FIRST), one.offset(list::COUNT).load_plain::<usize>(), root);
    }
}

/// The components around the `count` elements from `first` on are awake.
fn wake(first: Address, count: usize, root: Element) {
    let woken: u32 = walk::listed(first, count).map(|element| asleep::wake_above(element, root, now())).sum();
    COUNTS.woken.fetch_add(u64::from(woken), Relaxed);
}

/// The lists that tell of a change.
const TOLD: [usize; 3] = [list::CHANGED, list::LEFT_SLIDE, list::NEW_SLIDE];

/// X4's `Presentation::Update`: what its lists say is heard before it clears them.
extern "C" fn panel_update(object: Opaque, time: u32) {
    let Some(x4) = image::address(UPDATE).as_c_fn::<Update>() else { return };
    let panel = Address::new(object.value());
    let menus = is_menus(panel);
    if !menus {
        return x4(object, time);
    }
    let old = PANEL.swap(panel.value(), Relaxed);
    if old != panel.value() {
        leave_panel(old);
    }
    UPDATES.fetch_add(1, Relaxed);
    clock::begins();
    hear(panel, &TOLD);
    x4(object, time);
    clock::ends(Part::Scripts, half());
}

/// X4's walk over a panel's elements, or ours.
extern "C" fn elements(part: Address, root: Address, now: i32) {
    let panel = at(part, PART_PANEL);
    let menus = panel.value() == PANEL.load(Relaxed);
    if menus {
        clock::ends(Part::Before, half());
    }
    if !menus || !ours() {
        if menus && asleep::sleepers() != 0 {
            walk::wake_all(Element(root), self::now());
        }
        WALK.as_c_fn::<Walk>()(part, root, now);
        if menus {
            met(0, lists(panel).offset(list::ON + list::COUNT).load_plain::<usize>() as u32);
        }
    } else {
        hear(panel, &TOLD);
        if now < LAST.load(Relaxed) as i32 {
            walk::wake_all(Element(root), self::now()); // the clock went back: whoever stood at its end does no more
        }
        let x4 = Calls::of(part, panel);
        let way = walk::Way { now, step: self::now(), leave: mode() == ON, hide: mode() == ON };
        let walked = walk::walk(&x4, Element(root), way);
        met(1, walked.on);
        if clock::open() {
            COUNTS.visited.fetch_add(u64::from(walked.visited), Relaxed);
            COUNTS.left.fetch_add(u64::from(walked.left), Relaxed);
            for (all, one) in COUNTS.awake.iter().zip(walked.awake) {
                all.fetch_add(u64::from(one), Relaxed);
            }
        }
        COUNTS.untold.fetch_add(u64::from(walked.untold), Relaxed);
    }
    if menus {
        LAST.store(now as u32, Relaxed);
        clock::ends(Part::Walk, half());
    }
}

/// A walk of X4's (0) or ours (1) found `on` elements on.
fn met(whose: usize, on: u32) {
    clock::set_open(on >= OPEN);
    if on >= OPEN {
        COUNTS.walks[whose].fetch_add(1, Relaxed);
        COUNTS.on[whose].fetch_add(u64::from(on), Relaxed);
    }
}

/// The scene is the menus'.
fn of_menus(scene: Address) -> bool {
    let panel = PANEL.load(Relaxed);
    panel != 0 && at(scene, anark_scene::PRESENTATION).value() == panel
}

/// X4's hand-over of the changed elements to the scene's nodes: whoever has one is awake first, its node with it.
extern "C" fn take(scene: Address) {
    let menus = of_menus(scene);
    if menus {
        clock::ends(Part::Moves, half());
        let panel = Address::new(PANEL.load(Relaxed));
        hear(panel, &[list::CHANGED]);
        if asleep::sleepers() != 0 {
            let count = scene.offset(SCENE_CHANGED_COUNT).load_plain::<usize>();
            wake(at(scene, SCENE_CHANGED), count, Element(at(panel, ROOT)));
        }
    }
    TAKE.as_c_fn::<OfScene>()(scene);
    if menus {
        clock::ends(Part::Take, half());
    }
}

/// X4's walk over the scene's nodes, with the clock.
extern "C" fn nodes(scene: Address, first: Address) {
    if let Some(x4) = image::address(NODES).as_c_fn::<NodeWalk>() {
        x4(scene, first);
    }
    if of_menus(scene) {
        clock::ends(Part::Nodes, half());
    }
}

/// A component's record.
type Record = extern "C" fn(Address, Address) -> Address;
/// A component goes to a slide, and may tell the slide it leaves.
type Slide = extern "C" fn(Address, Address, u32, u32);
/// A component's time at the panel's.
type Time = extern "C" fn(Address, Address, i32) -> i32;

/// X4's functions for one panel's walk.
struct Calls {
    /// The panel's scene part.
    part: Address,
    /// Its change of a flag.
    set_flag: extern "C" fn(Address, Address, u32, u32),
    /// The components' manager.
    components: Address,
    /// Its record of a component.
    record: Record,
    /// Its way back to a slide.
    slide: Slide,
    /// Its time of a component.
    time: Time,
    /// The panel's lists.
    lists: Address,
}

impl Calls {
    /// For the panel with that scene part.
    fn of(part: Address, panel: Address) -> Self {
        let slot = |object: Address, slot: usize| at(at(object, 0), slot);
        let ask = slot(panel, PANEL_COMPONENTS).as_c_fn::<extern "C" fn(Address) -> Address>();
        let components = ask.map_or(Address::NULL, |ask| ask(panel));
        Self {
            part,
            set_flag: SET_FLAG.as_c_fn(),
            components,
            record: slot(components, COMPONENT_RECORD).as_c_fn::<Record>().unwrap_or(no_record),
            slide: slot(components, COMPONENT_SLIDE).as_c_fn::<Slide>().unwrap_or(no_slide),
            time: slot(components, COMPONENT_TIME).as_c_fn::<Time>().unwrap_or(no_time),
            lists: lists(panel),
        }
    }

    /// The element at the end of a list.
    fn push(&self, which: usize, element: Element) {
        let one = self.lists.offset(which);
        let count = one.offset(list::COUNT).load_plain::<usize>();
        if count < one.offset(list::ROOM).load_plain::<usize>() {
            at(one, list::FIRST).offset(8 * count).store_plain(element.0);
            one.offset(list::COUNT).store_plain(count + 1);
        } else {
            let place = [element.0];
            PUSH.as_c_fn::<extern "C" fn(Address, *const Address)>()(one, place.as_ptr());
        }
    }
}

/// Without X4's function: no record.
extern "C" fn no_record(_: Address, _: Address) -> Address {
    Address::NULL
}
/// Without X4's function: nothing.
extern "C" fn no_slide(_: Address, _: Address, _: u32, _: u32) {}
/// Without X4's function: the panel's time.
extern "C" fn no_time(_: Address, _: Address, now: i32) -> i32 {
    now
}

impl walk::X4 for Calls {
    fn on(&self, element: Element) {
        (self.set_flag)(self.part, element.0, u32::from(element::flag::ON), 1);
    }
    fn off(&self, element: Element) {
        END.as_c_fn::<extern "C" fn(Address, Address)>()(self.part, element.0);
    }
    fn met(&self, element: Element) {
        self.push(list::ON, element);
    }
    fn came(&self, element: Element) {
        self.push(list::CAME, element);
    }
    fn first_slide(&self, component: Element) {
        (self.slide)(self.components, component.0, 1, 0);
    }
    fn time(&self, component: Element, now: i32) -> i32 {
        (self.time)(self.components, component.0, now)
    }
    fn stands(&self, component: Element, now: i32) -> bool {
        let record = (self.record)(self.components, component.0);
        if record.is_null() {
            return false;
        }
        let play = record.offset(RECORD_PLAY).load_plain::<u8>();
        let length = record.offset(RECORD_LENGTH).load_plain::<i32>();
        let still = stands(play, length, record.offset(RECORD_OFFSET).load_plain::<i32>(), now);
        if !still && COUNTS.plays.load(Relaxed) & u32::from(play) != u32::from(play) {
            COUNTS.plays.fetch_or(u32::from(play), Relaxed);
        }
        still
    }
    fn names(&self) -> [u32; 2] {
        [NAMED[0].load(Relaxed), NAMED[1].load(Relaxed)]
    }
}

/// A component that plays as `play` says, `length` milliseconds long, stands still for good after its last play (X4:
/// 0x1399550). There and back (4) does so too: X4 holds the time at the end its last play came to. Nearly every slide of
/// the menus has that bit.
fn stands(play: u8, length: i32, offset: i32, now: i32) -> bool {
    let plays = i32::from(play & 3);
    play & (8 | 0x20) == 0
        && plays != 0
        && length > 0
        && offset.wrapping_add(now) >= length.saturating_mul(plays)
}

/// The `PERF_ENGINE` row's fields, all for steps with a menu open; two numbers: in X4's half / in ours.
/// `v4m_state=` 1 ours, 2 refused; `v4m_walks=`, `v4m_on=` elements that were on per walk; `v4m_visited=` and `v4m_left=`
/// elements visited and sleepers left out per walk of ours; `v4m_awake=` components a walk that stayed awake: changed,
/// script, time, limits, no place, just woken; `v4m_plays=` the play bits of those whose time ran; `v4m_woken=`,
/// `v4m_untold=` in all; then `clock::fields`.
pub(crate) fn fields(row: &mut Row<'_>) {
    let walks = [0, 1].map(|n| COUNTS.walks[n].load(Relaxed));
    let mean = |all: &AtomicU64, walks: u64| all.load(Relaxed) / walks.max(1);
    row.u64("v4m", u64::from(mode())).u64("v4m_state", u64::from(STATE.load(Relaxed)));
    row.u64("v4m_walks", walks[0]).append_text("/").append_u64(walks[1]);
    row.u64("v4m_on", mean(&COUNTS.on[0], walks[0]))
        .append_text("/")
        .append_u64(mean(&COUNTS.on[1], walks[1]));
    row.u64("v4m_visited", mean(&COUNTS.visited, walks[1])).u64("v4m_left", mean(&COUNTS.left, walks[1]));
    row.u64("v4m_awake", mean(&COUNTS.awake[0], walks[1]));
    for one in &COUNTS.awake[1..] {
        row.append_text("/").append_u64(mean(one, walks[1]));
    }
    row.u64("v4m_plays", u64::from(COUNTS.plays.load(Relaxed)));
    row.u64("v4m_woken", COUNTS.woken.load(Relaxed)).u64("v4m_untold", COUNTS.untold.load(Relaxed));
    clock::fields(row, walks);
}
