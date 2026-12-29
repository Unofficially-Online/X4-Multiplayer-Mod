//! The commands of X4's radar thread, kept while the scripts run beside its pass (`radar`).
//!
//! The radar's pass puts its events into X4's one command queue. X4's PostEvent empties that queue at once, from inside
//! a script too, and an event so taken goes into its object's list by time, behind those of the same time that are
//! there. Beside a running script the place of a radar event would be a matter of timing. So the radar's go into a list
//! of our own from the start, and the frame thread puts them at the queue's end once the radar's pass is joined and the
//! scripts are over, in the order the one radar thread made them.
//!
//! X4's append(list) makes a node at the list's end and answers with its value, which the caller fills in; no caller
//! looks at the list again. Its entry is ours: the radar thread's calls for X4's queue get our list. Everybody else's go
//! straight on.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::event_system;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image, tls};

use crate::determinism::navigation::path_parallel::{List, Node, move_list, with_queue};
use crate::determinism::scripts::radar::gravidar_shadow;

/// `mov [rsp+8], rbx`: one instruction, so no thread can stand behind it inside our jump.
const HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x08];
/// X4's append(list), its entry.
static APPEND: facts::Site = facts::Site::new(0x0099_8430, HEAD, None, 0, SiteKind::Entry, 0);
/// X4's append: the new node's value.
type Append = extern "C" fn(usize) -> usize;
/// Our page: the jump to `append`, and X4's own append behind it.
type Page = CodePage<4096>;
/// The trampoline's place in it.
const BACK: u32 = 32;

/// X4's entry, patched.
static SITE: Site = Site::new();
/// The page (kept across sessions).
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// The trampoline's address.
static OWN: Cell<Address> = Cell::new(Address::NULL);
/// The radar's commands are kept.
static ON: AtomicBool = AtomicBool::new(false);
/// This session's commands kept, and those given back.
static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Our list and its sentinel. One writer at a time: the radar thread during its pass, the frame thread after the join.
struct Keeper {
    /// {sentinel, size}, as X4's.
    list: Cell<List>,
    /// The sentinel, never handed over.
    head: Cell<Node>,
    /// Commands in it.
    kept: AtomicU32,
}

/// The radar's.
static KEEPER: Keeper = Keeper::new();

impl Keeper {
    /// No list yet.
    const fn new() -> Self {
        Self {
            list: Cell::new(List { head: 0, size: 0 }),
            head: Cell::new(Node { next: 0, prev: 0, value: [0; 0x30] }),
            kept: AtomicU32::new(0),
        }
    }

    /// An empty list, before the first pass of a session.
    fn clear(&self) {
        let head = self.head.as_ptr() as usize;
        self.head.set(Node { next: head, prev: head, value: [0; 0x30] });
        self.list.set(List { head, size: 0 });
        self.kept.store(0, Relaxed);
    }

    /// The list for X4's append; it has one command more.
    fn take(&self) -> usize {
        self.kept.fetch_add(1, Relaxed);
        self.list.as_ptr() as usize
    }

    /// All of them at `queue`'s end, in the order they were made. How many.
    fn give_back(&self, queue: Address) -> u32 {
        let n = self.kept.swap(0, Relaxed);
        if n != 0 {
            move_list(Address::new(self.list.as_ptr() as usize), queue);
        }
        n
    }
}

/// This thread is X4's radar thread.
fn on_radar_thread() -> bool {
    let radar = gravidar_shadow::STATE.watch.gthread.get();
    !radar.is_null() && tls::x4_block() == radar
}

/// At X4's append: the radar's command goes into our list, any other where it belongs.
extern "C" fn append(list: usize) -> usize {
    let Some(own) = OWN.get().as_c_fn::<Append>() else { return 0 };
    let ours = ON.load(Relaxed)
        && list == image::address(event_system::global::COMMAND_QUEUE.rva).value()
        && on_radar_thread();
    if ours {
        COUNTS[0].fetch_add(1, Relaxed);
    }
    own(if ours { KEEPER.take() } else { list })
}

/// The frame thread, the radar's pass joined and no script running: its commands into X4's queue.
pub(super) fn give_back() {
    if ON.load(Relaxed) && KEEPER.kept.load(Relaxed) != 0 {
        with_queue(|queue| {
            COUNTS[1].fetch_add(u64::from(KEEPER.give_back(queue)), Relaxed);
        });
    }
}

/// X4's entry ours, before the first radar pass of a session (frame thread, no radar pass running). False: refused,
/// nothing changed.
pub(super) fn arm() -> bool {
    for count in &COUNTS {
        count.store(0, Relaxed);
    }
    if gravidar_shadow::STATE.watch.gthread.get().is_null() {
        return false; // nobody could tell the radar's commands from the others
    }
    KEEPER.clear();
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let taken = page.is_some() && swap(true);
    ON.store(taken, Relaxed);
    taken
}

/// The page with the jump to ours and X4's own append.
fn prepare() -> Option<Page> {
    if !image::mapped(APPEND.rva) {
        return None;
    }
    let page = Page::near(&APPEND, |page| {
        SITE.aim_entry(&APPEND, c"v4_radar", page.address_at(0));
        SITE.aimed()
    })?;
    let written = page.write(|writer| {
        writer.jump(0, Code::of(append as Append))
            && writer.trampoline(BACK, HEAD, image::address(APPEND.rva).offset(HEAD.len()))
    });
    OWN.set(page.address_at(BACK).unwrap_or(Address::NULL));
    (written && !OWN.get().is_null()).then_some(page)
}

/// The entry ours, or X4's again.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let done = if on { SITE.installed() || SITE.install() } else { !SITE.installed() || SITE.restore() };
    frozen.thaw();
    done
}

/// The entry is still ours.
pub(super) fn owned() -> bool {
    SITE.owned()
}

/// At the gate's stop, the radar's pass over: what is kept into X4's queue, X4's entry back. False: it is someone else's.
pub(super) fn restore() -> bool {
    give_back();
    ON.store(false, Relaxed);
    !SITE.installed() || swap(false)
}

/// The counts: the same number twice between two steps.
pub(super) fn fields(row: &mut Row<'_>) {
    for (key, count) in ["v4r_kept", "v4r_back"].into_iter().zip(&COUNTS) {
        row.u64(key, count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::boxed::Box;
    use std::vec::Vec;

    use super::*;

    /// A queue as X4 has it, with nodes that carry a number.
    struct Queue {
        /// {sentinel, size}.
        list: Box<Cell<List>>,
        /// The sentinel first.
        nodes: Vec<Box<Cell<Node>>>,
    }

    impl Queue {
        /// Empty.
        fn new() -> Self {
            let head = Box::new(Cell::new(Node { next: 0, prev: 0, value: [0; 0x30] }));
            let at = head.as_ptr() as usize;
            head.set(Node { next: at, prev: at, value: [0; 0x30] });
            Self { list: Box::new(Cell::new(List { head: at, size: 0 })), nodes: std::vec![head] }
        }

        /// Its address.
        fn at(&self) -> Address {
            Address::new(self.list.as_ptr() as usize)
        }

        /// X4's append to `list` of a node with the number `value` (the node lives here).
        fn append(&mut self, list: usize, value: u8) {
            let list = Address::new(list);
            let head = list.offset(core::mem::offset_of!(List, head)).load_plain::<Address>();
            let last = head.offset(core::mem::offset_of!(Node, prev)).load_plain::<Address>();
            let node =
                Box::new(Cell::new(Node { next: head.value(), prev: last.value(), value: [value; 0x30] }));
            let at = node.as_ptr() as usize;
            last.offset(core::mem::offset_of!(Node, next)).store_plain::<usize>(at);
            head.offset(core::mem::offset_of!(Node, prev)).store_plain::<usize>(at);
            self.nodes.push(node);
            let size = list.offset(core::mem::offset_of!(List, size));
            size.store_plain::<u64>(size.load_plain::<u64>() + 1);
        }

        /// The numbers in it, read forwards; backwards they must be the same.
        fn numbers(&self) -> Vec<u8> {
            let walk = |step: usize| {
                let head = Address::new(self.list.get().head);
                let mut node = head.offset(step).load_plain::<Address>();
                let mut found = Vec::new();
                while node != head {
                    found.push(node.offset(core::mem::offset_of!(Node, value)).load_plain::<u8>());
                    node = node.offset(step).load_plain::<Address>();
                }
                found
            };
            let forwards = walk(core::mem::offset_of!(Node, next));
            let mut backwards = walk(core::mem::offset_of!(Node, prev));
            backwards.reverse();
            assert_eq!(forwards, backwards);
            assert_eq!(forwards.len() as u64, self.list.get().size);
            forwards
        }

        /// X4's flush: everything in it is carried out.
        fn flush(&self) -> Vec<u8> {
            let found = self.numbers();
            let head = self.list.get().head;
            self.nodes[0].set(Node { next: head, prev: head, value: [0; 0x30] });
            self.list.set(List { head, size: 0 });
            found
        }
    }

    /// The radar's commands (from 100) among a script's (below), with a flush at every possible place: what the script
    /// posted is carried out in its order, and the radar's stand behind it in theirs.
    #[test]
    fn no_flush_sees_a_radar_command_whenever_it_comes() {
        for flush_at in 0..6 {
            let (mut queue, keeper) = (Queue::new(), Box::new(Keeper::new()));
            keeper.clear();
            let mut carried_out = Vec::new();
            for (i, value) in [1u8, 100, 2, 101, 102, 3].into_iter().enumerate() {
                if i == flush_at {
                    carried_out.extend(queue.flush());
                }
                let list = if value >= 100 { keeper.take() } else { queue.at().value() };
                queue.append(list, value);
            }
            assert_eq!(keeper.give_back(queue.at()), 3);
            carried_out.extend(queue.flush());
            assert_eq!(carried_out, [1, 2, 3, 100, 101, 102], "flush before command {flush_at}");
        }
    }

    /// The next pass starts with an empty keeper; a pass without commands leaves the queue as it is.
    #[test]
    fn a_keeper_serves_one_pass_after_the_other() {
        let (mut queue, keeper) = (Queue::new(), Box::new(Keeper::new()));
        keeper.clear();
        for pass in 0..3u8 {
            let own = queue.at().value();
            queue.append(own, pass);
            queue.append(keeper.take(), 100 + pass);
            queue.append(own, 10 + pass);
            assert_eq!(keeper.give_back(queue.at()), 1);
            assert_eq!(keeper.list.get().size, 0);
            assert_eq!(queue.numbers(), [pass, 10 + pass, 100 + pass]);
            assert_eq!(keeper.give_back(queue.at()), 0);
            assert_eq!(queue.flush().len(), 3);
        }
    }
}
