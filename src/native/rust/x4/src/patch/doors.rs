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

    /// Our jump lies somewhere in the `bytes` at `source`.
    fn overlaps(&self, source: Address, bytes: usize) -> bool {
        let at = image::address(self.at).value();
        at < source.value().saturating_add(bytes) && at + size_of::<Head>() > source.value()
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

    /// One of our jumps stands somewhere in the `bytes` at `source`: `doors` as they were taken.
    pub fn overlaps(&self, doors: impl FnOnce() -> [Door; N], source: Address, bytes: usize) -> bool {
        self.state() == 1 && doors().iter().any(|door| door.overlaps(source, bytes))
    }

    /// `copy` holds the bytes read at `source`: X4's own again where our jumps stand in it. For whoever asks whether a
    /// function of X4's is the one that was studied: a door in front of it does not make it another one.
    pub fn show_x4(&self, doors: impl FnOnce() -> [Door; N], source: Address, copy: &mut [u8]) {
        let Some(page) = self.page.get().filter(|_| self.state() == 1) else { return };
        for (i, door) in doors().iter().enumerate() {
            if let Some(ours) = door.jump(page, i) {
                show(image::address(door.at).value(), ours, door.original(), source.value(), copy);
            }
        }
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

/// `copy` holds the bytes read at `source`: where it holds `ours`, which stands at `at`, `x4` stands afterwards. What is
/// neither stays: somebody else's.
fn show(at: usize, ours: Head, x4: Head, source: usize, copy: &mut [u8]) {
    let len = copy.len();
    let places = move || {
        (0..size_of::<Head>()).filter_map(move |i| {
            let to = (at + i).checked_sub(source).filter(|&to| to < len)?;
            Some((i, to))
        })
    };
    if places().all(|(i, to)| copy[to] == ours[i]) {
        places().for_each(|(i, to)| copy[to] = x4[i]);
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

#[cfg(test)]
mod tests {
    use super::{Head, show};

    const AT: usize = 0x1000;
    const OURS: Head = [0xe9, 1, 2, 3, 4];
    const X4: Head = [0x48, 0x89, 0x5c, 0x24, 0x08];

    /// What a reader of `N` bytes at `source` sees, with `there` at `AT` and 0xcc around it.
    fn seen<const N: usize>(there: Head, source: usize) -> [u8; N] {
        let mut copy = core::array::from_fn(|i| {
            (source + i).checked_sub(AT).and_then(|at| there.get(at)).copied().unwrap_or(0xcc)
        });
        show(AT, OURS, X4, source, &mut copy);
        copy
    }

    #[test]
    fn a_door_reads_as_x4s_own_bytes() {
        assert_eq!(seen::<7>(OURS, AT), [0x48, 0x89, 0x5c, 0x24, 0x08, 0xcc, 0xcc]);
        assert_eq!(seen::<7>(OURS, AT - 1), [0xcc, 0x48, 0x89, 0x5c, 0x24, 0x08, 0xcc]);
    }

    /// A reader that begins or ends in the middle of the jump.
    #[test]
    fn a_part_of_it_too() {
        assert_eq!(seen::<4>(OURS, AT + 3), [0x24, 0x08, 0xcc, 0xcc]);
        assert_eq!(seen::<3>(OURS, AT - 1), [0xcc, 0x48, 0x89]);
        assert_eq!(seen::<1>(OURS, AT + 2), [0x5c]);
    }

    #[test]
    fn what_is_neither_stays() {
        let other = [0xe9, 1, 2, 3, 5];
        assert_eq!(seen::<5>(other, AT), other);
        assert_eq!(seen::<5>(X4, AT), X4);
        assert_eq!(seen::<4>(OURS, AT + 5), [0xcc; 4]);
        assert_eq!(seen::<4>(OURS, AT - 4), [0xcc; 4]);
        assert_eq!(seen::<0>(OURS, AT), [0u8; 0]);
    }
}
