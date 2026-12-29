//! Doors: functions of X4's that go through ours first. The first whole instructions of each give way to a jump to ours, all
//! or none, while the other threads stand still outside them; behind each door a trampoline goes on in X4's own code.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use super::{Anchor, CodePage, Frozen, freeze, jump_bytes, rel32, swap_block};
use crate::facts::CFn;
use crate::hook::Code;
use crate::thread::{self, CONTROL};
use crate::{Address, Cell, image};

/// Room for one door on the page.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;
/// Tries to stop the other threads with none of them inside a head, a millisecond apart.
const ATTEMPTS: u32 = 50;
/// Our jump, and what it takes the place of.
type Head = [u8; 5];
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;

/// One door.
#[derive(Clone, Copy)]
pub struct Door {
    /// Where X4's function begins (or a place in it with stack and arguments as at its entry).
    pub at: u32,
    /// X4's first whole instructions there, 5 to 16 bytes, none with a reference in it.
    pub head: &'static [u8],
    /// Ours, of X4's prototype.
    pub ours: Code,
}

/// `N` doors that are taken and given back together.
pub struct Doors<const N: usize> {
    /// The page, made once a process.
    page: Cell<Option<Page>>,
    /// 0 not tried, 1 ours, 2 refused.
    state: AtomicU32,
}

impl Door {
    /// X4's five bytes.
    fn original(&self) -> Head {
        core::array::from_fn(|at| self.head[at])
    }

    /// The jump to place `i` of `page`.
    fn jump(&self, page: Page, i: usize) -> Option<Head> {
        let rel = rel32(image::address(self.at), page.address_at(i as u32 * STRIDE)?);
        i32::try_from(rel).ok()?;
        Some(jump_bytes(rel))
    }

    /// `rip` stands behind the first instruction of X4's head: resumed there after the swap, it would run the middle of our
    /// jump.
    fn holds(&self, rip: u64) -> bool {
        let at = image::address(self.at).value() as u64;
        rip > at && rip < at + self.head.len() as u64
    }
}

impl<const N: usize> Doors<N> {
    /// None taken: a static's initial value.
    pub const fn untaken() -> Self {
        const { assert!(N as u32 * STRIDE <= 4096) };
        Self { page: Cell::new(None), state: AtomicU32::new(0) }
    }

    /// Frame thread: all `doors` ours (tried once until they are given back). `anchor`: what the page lies near.
    pub fn take(&self, anchor: impl Anchor, doors: impl FnOnce() -> [Door; N]) -> bool {
        if self.state() == 0 {
            let doors = doors();
            let page = self.page.get().or_else(|| prepare(anchor, &doors));
            self.page.set(page);
            let all = page.is_some_and(|page| swap(page, &doors, true));
            if let (false, Some(page)) = (all, page) {
                swap(page, &doors, false); // those that were taken
            }
            self.state.store(if all { 1 } else { 2 }, Relaxed);
        }
        self.state() == 1
    }

    /// X4's heads back; false when one was not as we left it.
    pub fn give_back(&self, doors: impl FnOnce() -> [Door; N]) -> bool {
        self.state.swap(0, Relaxed) != 1 || self.page.get().is_some_and(|page| swap(page, &doors(), false))
    }

    /// 0 not tried, 1 ours, 2 refused.
    pub fn state(&self) -> u32 {
        self.state.load(Relaxed)
    }

    /// X4's own code behind door `i`.
    pub fn x4<F: CFn>(&self, i: usize) -> Option<F> {
        self.page.get()?.address_at(i as u32 * STRIDE + BACK)?.as_c_fn::<F>()
    }
}

/// The page with a jump to ours and a trampoline for each door.
fn prepare<const N: usize>(anchor: impl Anchor, doors: &[Door; N]) -> Option<Page> {
    let fits = |door: &Door| {
        (5..=16).contains(&door.head.len()) && image::mapped(door.at) && image::bytes_are(door.at, door.head)
    };
    if !doors.iter().all(fits) {
        return None;
    }
    let page = Page::near(anchor, |page| (0..).zip(doors).all(|(i, door)| door.jump(page, i).is_some()))?;
    let written = page.write(|writer| {
        (0..).zip(doors).all(|(i, door)| {
            let start = i * STRIDE;
            writer.jump(start, door.ours)
                && writer.trampoline(start + BACK, door.head, image::address(door.at).offset(door.head.len()))
        })
    });
    written.then_some(page)
}

/// Every other thread stopped and none of them inside a head; None after `ATTEMPTS` tries (all go on).
fn freeze_clear<const N: usize>(doors: &[Door; N]) -> Option<Frozen> {
    for _ in 0..ATTEMPTS {
        let frozen = freeze()?;
        let is_clear = |rip| !doors.iter().any(|door| door.holds(rip));
        if frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| is_clear(c.rip()))) {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// Swap the heads, X4's for ours or back; false: at least one was neither, the others are done.
fn swap<const N: usize>(page: Page, doors: &[Door; N], on: bool) -> bool {
    let Some(frozen) = freeze_clear(doors) else { return false };
    let base = Address::new(image::base() as usize);
    let ok = doors.iter().enumerate().fold(true, |ok, (i, door)| {
        door.jump(page, i).is_some_and(|ours| {
            let x4 = door.original();
            let (from, to) = if on { (&x4, &ours) } else { (&ours, &x4) };
            swap_block(base, door.at, from, to)
        }) && ok
    });
    frozen.thaw();
    ok
}
