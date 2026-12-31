//! Entries of X4's functions taken over together: each jumps through one page near X4's code to a function of ours,
//! and X4's own function goes on behind a copy of its first bytes. All of them or none.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, image};

/// A jump for each entry, then a trampoline for each.
type Page = CodePage<4096>;
/// From one to the next on the page.
const STRIDE: u32 = 64;
/// The most bytes of an entry that are moved; a jump takes `JUMP`.
const MOST: usize = 16;
/// Bytes of a jump.
const JUMP: usize = 5;

/// `N` entries, ready to go in; the page is never rewritten.
#[derive(Clone, Copy)]
pub(super) struct Entries<const N: usize> {
    /// The functions, 9.00.
    rvas: [u32; N],
    /// Whole instructions of each that are moved.
    stolen: [usize; N],
    /// Near X4's code.
    page: Page,
    /// X4's bytes.
    original: [[u8; MOST]; N],
    /// The jumps to the page.
    jumps: [[u8; MOST]; N],
}

/// The jump from `entry` to jump `i` of `page`, filled up with breakpoints.
fn jump_to(entry: Address, page: Page, i: usize) -> Option<[u8; MOST]> {
    let distance = patch::rel32(entry, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(distance).ok()?;
    let mut jump = [0xcc; MOST];
    jump[..JUMP].copy_from_slice(&patch::jump_bytes(distance));
    Some(jump)
}

impl<const N: usize> Entries<N> {
    /// The page for `codes` in the place of `rvas`, whose first `stolen` bytes can be moved (the caller has checked
    /// them). Nothing of X4 is written yet.
    pub(super) fn prepare(rvas: [u32; N], stolen: [usize; N], codes: [Code; N]) -> Option<Self> {
        if stolen.iter().any(|&bytes| !(JUMP..=MOST).contains(&bytes)) || 2 * N * STRIDE as usize > 4096 {
            return None;
        }
        let at = |i: usize| image::address(rvas[i]);
        let mut original = [[0; MOST]; N];
        for (i, bytes) in original.iter_mut().enumerate() {
            *bytes = at(i).read()?;
        }
        let page = Page::near(&POST_EVENT, |page| (0..N).all(|i| jump_to(at(i), page, i).is_some()))?;
        let written = page.write(|w| {
            w.fill_int3(0, 2 * N as u32 * STRIDE)
                && (0..N).all(|i| {
                    let (own, back) = (&original[i][..stolen[i]], at(i).offset(stolen[i]));
                    w.jump(i as u32 * STRIDE, codes[i]) && w.trampoline((N + i) as u32 * STRIDE, own, back)
                })
        });
        let mut jumps = [[0; MOST]; N];
        for (i, bytes) in jumps.iter_mut().enumerate() {
            *bytes = jump_to(at(i), page, i)?;
        }
        written.then_some(Self { rvas, stolen, page, original, jumps })
    }

    /// X4's own function behind entry `i`.
    pub(super) fn own(&self, i: usize) -> Option<Address> {
        self.page.address_at((N + i) as u32 * STRIDE)
    }

    /// The jumps in or out, X4's other threads held; `installed` has a bit for each that is in. True when all are as
    /// asked.
    pub(super) fn exchange(&self, installed: &AtomicU32, install: bool) -> bool {
        patch::freeze().is_some_and(|frozen| {
            let base = Address::new(image::base() as usize);
            for i in 0..N {
                let ours = installed.load(Relaxed) >> i & 1 != 0;
                let (own, jump) = (&self.original[i][..self.stolen[i]], &self.jumps[i][..self.stolen[i]]);
                let (old, new) = if install { (own, jump) } else { (jump, own) };
                if ours != install && patch::swap_block(base, self.rvas[i], old, new) {
                    installed.fetch_xor(1 << i, Relaxed);
                }
            }
            frozen.thaw();
            installed.load(Relaxed) == if install { (1 << N) - 1 } else { 0 }
        })
    }
}
