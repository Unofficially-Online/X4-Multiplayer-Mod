//! Our copy of X4's walk over a panel's elements (9.00 0x1399c40), with the sleepers left out.
//!
//! X4's order for every element, from the top down: its time; its start and end; on or off; when it is on, its place in
//! the list of those that are; when it came on, that list too, and a component goes back to its first slide; then what
//! is below, with a component's own time. An element that goes off takes all below with it.
//!
//! A component falls asleep at the end of a walk in which nothing in it changed and nothing can by itself: every
//! component in it stands at the end of its play, and nobody in it has a script or tells of its end.
use x4::Address;

use super::asleep;
use super::element::{Element, USUAL_END, flag};

/// Components one inside the other that get a place of their own; what is deeper counts for the one above.
const DEPTH: usize = 12;

/// What the walk asks of X4.
pub(super) trait X4 {
    /// The element is on (X4's change of the flag, which puts it in the list of the changed ones).
    fn on(&self, element: Element);
    /// The element and all below it are off.
    fn off(&self, element: Element);
    /// Into the list of those that are on.
    fn met(&self, element: Element);
    /// Into the list of those that came on.
    fn came(&self, element: Element);
    /// The component goes back to its first slide.
    fn first_slide(&self, component: Element);
    /// The component's time at the panel's time `now`.
    fn time(&self, component: Element, now: i32) -> i32;
    /// Its time stands still for good.
    fn stands(&self, component: Element, now: i32) -> bool;
    /// The names of an element's start and end among its values.
    fn names(&self) -> [u32; 2];
}

/// How the walk goes.
#[derive(Clone, Copy)]
pub(super) struct Way {
    /// The panel's time.
    pub now: i32,
    /// The step's number.
    pub step: u64,
    /// Sleepers are left out (else everything is walked, and what the sleepers claim is checked).
    pub leave: bool,
    /// The scene leaves out sleepers of which nothing is drawn.
    pub hide: bool,
}

/// What a walk met.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Met {
    /// Elements visited.
    pub visited: u32,
    /// Elements that are on, those of the sleepers with them.
    pub on: u32,
    /// Sleepers left out.
    pub left: u32,
    /// Components walked to their end that did not fall asleep, for the first reason of these: something changed; a
    /// script or a teller; a time that runs; a start or an end; no place; woken a moment ago.
    pub awake: [u32; 6],
    /// Sleepers in which something had changed without a word to us.
    pub untold: u32,
}

/// Why a component stays awake (the bits of `Inside::why`, in the order of `Met::awake`).
mod why {
    /// Something changed.
    pub const CHANGED: u32 = 1;
    /// A script, or one that tells.
    pub const SCRIPT: u32 = 2;
    /// A time runs.
    pub const TIME: u32 = 4;
    /// The component itself has a start or an end.
    pub const LIMITS: u32 = 8;
    /// No place.
    pub const PLACE: u32 = 16;
    /// Woken a moment ago.
    pub const WOKEN: u32 = 32;
    /// What keeps the components around it awake too.
    pub const OF_ALL: u32 = CHANGED | SCRIPT | TIME;
}

/// A component whose elements are being walked.
#[derive(Clone, Copy)]
struct Inside {
    /// It.
    component: Element,
    /// Why it stays awake.
    why: u32,
    /// Its elements that are on.
    on: u32,
    /// Something of it is drawn.
    drawn: bool,
    /// It slept: walked for the check.
    slept: bool,
    /// Sleepers in it are walked too.
    whole: bool,
}

/// No component.
const NOWHERE: Inside =
    Inside { component: Element::NONE, why: 0, on: 0, drawn: false, slept: false, whole: false };

/// The walk of one panel.
struct Walk<'a, E: X4> {
    /// X4.
    x4: &'a E,
    /// How.
    way: Way,
    /// The components the walk is in.
    inside: [Inside; DEPTH],
    /// Their number.
    depth: usize,
    /// What it met.
    met: Met,
}

/// Walk the elements from `root` on.
pub(super) fn walk<E: X4>(x4: &E, root: Element, way: Way) -> Met {
    let mut walk = Walk { x4, way, inside: [NOWHERE; DEPTH], depth: 0, met: Met::default() };
    walk.run(root);
    walk.met
}

impl<E: X4> Walk<'_, E> {
    /// All of it.
    fn run(&mut self, root: Element) {
        let (mut at, mut time) = (root, self.way.now);
        while !at.is_none() {
            if self.left_out(at, root, time) {
                // what is below it keeps its times: the component's own stands still
            } else {
                let on = self.visit(at, time);
                let below = at.below();
                if on && !below.is_none() {
                    if at.is(flag::COMPONENT) {
                        time = self.x4.time(at, self.way.now);
                    }
                    at = below;
                    continue;
                }
                self.leave(at);
            }
            loop {
                let beside = at.beside();
                if !beside.is_none() {
                    at = beside;
                    break;
                }
                at = at.above();
                if at.is_none() {
                    return;
                }
                time = at.time();
                self.leave(at);
            }
        }
    }

    /// A component begins: true when it sleeps on.
    fn left_out(&mut self, at: Element, root: Element, time: i32) -> bool {
        let flags = at.flags();
        if flags & flag::COMPONENT == 0 || at == root || self.depth == DEPTH {
            return false;
        }
        let whole = !self.way.leave || self.depth != 0 && self.inside[self.depth - 1].whole;
        let sleeper = asleep::sleeper(at, self.way.step);
        if let Some(sleeper) = sleeper.filter(|s| !whole && !s.due && !past(flags, time)) {
            // Its time is that of the one above: what moves the component itself goes by it.
            at.set_time(time);
            self.met.left += 1;
            self.met.on += sleeper.on;
            if let Some(above) = self.inside[..self.depth].last_mut() {
                above.on += sleeper.on;
                above.drawn |= sleeper.drawn;
            }
            return true;
        }
        let bounded = flags & flag::LIMITS != 0 && (flags & (flag::START | flag::NO_END) != flag::NO_END);
        self.inside[self.depth] = Inside {
            component: at,
            why: if bounded { why::LIMITS } else { 0 },
            slept: sleeper.is_some() && !past(flags, time),
            whole: whole || sleeper.is_some(),
            ..NOWHERE
        };
        self.depth += 1;
        false
    }

    /// X4's visit; true when the element is on.
    fn visit(&mut self, at: Element, time: i32) -> bool {
        self.met.visited += 1;
        let was = at.is(flag::ON);
        let on = self.goes_on(at, time);
        if on {
            if !was {
                self.x4.on(at);
            }
            self.x4.met(at);
            if !was {
                self.x4.came(at);
                if at.is(flag::COMPONENT) {
                    self.x4.first_slide(at);
                }
            }
            self.met.on += 1;
        } else if was {
            self.x4.off(at);
        }
        if self.depth != 0 {
            self.look(at, was, on);
        }
        on
    }

    /// The element is on at `time`: its times, then what its slide wants.
    fn goes_on(&self, at: Element, time: i32) -> bool {
        let mut flags = at.flags();
        if flags & flag::OVER != 0 {
            if time >= at.time() {
                at.set_time(time);
                return false;
            }
            flags &= !flag::OVER;
            at.set_flags(flags);
        }
        at.set_time(time);
        if flags & flag::LIMITS != 0 {
            let [start, end] = self.x4.names();
            if flags & flag::START != 0 && at.value(start).is_some_and(|start| time < start) {
                return false;
            }
            if (flags & flag::NO_END == 0 || time > USUAL_END) && at.value(end).is_some_and(|end| time > end)
            {
                at.set_flags(flags | flag::OVER);
                return false;
            }
        }
        flags & flag::WANTED != 0
    }

    /// What the visit says about the component around the element.
    fn look(&mut self, at: Element, was: bool, on: bool) {
        let flags = at.flags();
        let mut why = if was != on || flags & flag::CHANGED != 0 { why::CHANGED } else { 0 };
        let inside = &mut self.inside[self.depth - 1];
        if on {
            if flags & (flag::SCRIPT | flag::FIRST_CALL | flag::TELLS) != 0 {
                why |= why::SCRIPT;
            }
            // Without anything below X4 never asks for its time.
            let timed = flags & flag::COMPONENT != 0 && !at.below().is_none();
            if timed && !self.x4.stands(at, self.way.now) {
                why |= why::TIME;
            }
            inside.on += 1;
            inside.drawn |= at.drawn();
        }
        inside.why |= why;
    }

    /// The element and all below it are done: a component falls asleep, or says why not.
    fn leave(&mut self, at: Element) {
        if self.depth == 0 || self.inside[self.depth - 1].component != at {
            return;
        }
        self.depth -= 1;
        let mut done = self.inside[self.depth];
        // Off: X4 looks at this one element only, and so do we.
        let on = at.is(flag::ON);
        if done.why == 0 && on {
            if !asleep::rested(at, self.way.step) {
                done.why = why::WOKEN;
            } else if !asleep::sleep(at, done.on, done.drawn, self.way.hide) {
                done.why = why::PLACE;
            }
        }
        if done.why & !why::WOKEN != 0 || !on {
            self.met.untold += u32::from(done.slept && done.why & why::OF_ALL != 0);
            asleep::wake(at, self.way.step);
        }
        if done.why != 0 && on {
            self.met.awake[done.why.trailing_zeros() as usize] += 1;
        }
        if let Some(above) = self.inside[..self.depth].last_mut() {
            // Its start and end are in the time of the one above: they hold still when that one's time does.
            above.why |= done.why & why::OF_ALL;
            above.on += done.on;
            above.drawn |= done.drawn;
        }
    }
}

/// A component with the usual end is past it: X4 looks for its end then.
fn past(flags: u16, time: i32) -> bool {
    flags & flag::LIMITS != 0 && time > USUAL_END
}

/// Every component from `root` down is awake again, and its node with it.
pub(super) fn wake_all(root: Element, step: u64) {
    let mut at = root;
    while !at.is_none() {
        // A sleeper's own are awake first: one inside it may be hidden too.
        let below = at.below();
        if !below.is_none() {
            at = below;
            continue;
        }
        loop {
            if at != root && at.is(flag::COMPONENT) {
                asleep::wake(at, step);
            }
            let beside = at.beside();
            if at != root && !beside.is_none() {
                at = beside;
                break;
            }
            if at == root {
                return;
            }
            at = at.above();
            if at.is_none() {
                return;
            }
        }
    }
}

/// The elements of one of X4's lists.
pub(super) fn listed(first: Address, count: usize) -> impl Iterator<Item = Element> {
    // Against a list that is something else.
    let count = if first.is_null() || count > 200_000 { 0 } else { count };
    (0..count).map(move |n| Element(first.offset(8 * n).load_plain::<Address>())).filter(|e| !e.is_none())
}
