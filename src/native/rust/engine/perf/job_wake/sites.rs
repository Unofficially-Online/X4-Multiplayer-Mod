//! X4's five calls that make its job threads sleep, wake them and set their priority (9.00 addresses). Each is a call
//! through X4's import table; ours differ in its displacement alone (one 16-byte exchange), so X4's threads may stand
//! anywhere, also inside the call.
use core::ffi::CStr;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};

use x4::data::job_thread::function::RUN;
use x4::hook::Code;
use x4::patch::{self, OwnPage};
use x4::{Address, Cell, image, os};

/// The call's length, and where its displacement begins.
const CALL: usize = 6;
/// See `CALL`.
const DISPLACEMENT: usize = 2;
/// One of X4's calls.
struct Site {
    /// The call.
    rva: u32,
    /// X4's code before it: the arguments we rely on.
    before: &'static [u8],
    /// What it calls.
    name: &'static CStr,
    /// Which of ours takes its place.
    ours: usize,
}

/// JobThread::Run's wait first: a thread that comes to another of them sleeps at ours from then on. Then QueueJob,
/// ResumeJobs, X4's end (it lets every job thread go), and JobThread::Run's priority.
static SITES: [Site; 5] = [
    Site {
        rva: 0x014b_c0d0,
        before: &[0xba, 0xff, 0xff, 0xff, 0xff, 0x48, 0x8b, 0x89, 0x30, 0x05, 0x00, 0x00],
        name: c"WaitForSingleObject",
        ours: 0,
    },
    Site { rva: 0x014b_c4b3, before: &RELEASE_ONE, name: c"ReleaseSemaphore", ours: 1 },
    Site { rva: 0x014b_c90a, before: &RELEASE_ONE, name: c"ReleaseSemaphore", ours: 1 },
    Site {
        rva: 0x012a_dbf3,
        before: &[0x45, 0x33, 0xc0, 0xba, 0x00, 0x80, 0x00, 0x00, 0x49, 0x8b, 0x8e, 0x30, 0x05, 0x00, 0x00],
        name: c"ReleaseSemaphore",
        ours: 1,
    },
    Site {
        rva: 0x014b_c276,
        before: &[0x48, 0x8b, 0x48, 0x08, 0x48, 0x85, 0xc9, 0x74, 0x08, 0x33, 0xd2],
        name: c"SetThreadPriority",
        ours: 2,
    },
];
/// The semaphore released by one, nobody asks what it was.
const RELEASE_ONE: [u8; 14] =
    [0x45, 0x33, 0xc0, 0x41, 0x8d, 0x50, 0x01, 0x48, 0x8b, 0x8f, 0x30, 0x05, 0x00, 0x00];
/// The longest `before` and the call.
const LONGEST: usize = 15 + CALL;

/// The words our calls go through. Never given back: a thread may read one at any time.
static PAGE: Cell<Option<OwnPage<4096>>> = Cell::new(None);
/// X4's displacements, for the way back.
static X4S: [AtomicI32; SITES.len()] = [const { AtomicI32::new(0) }; SITES.len()];
/// How many of the sites are ours, from the first.
static OURS: AtomicU32 = AtomicU32::new(0);

/// The displacement of the call in `code`, X4's bytes from `before` on; None: other code.
fn displacement(before: &[u8], code: &[u8]) -> Option<i32> {
    let [0xff, 0x15, a, b, c, d] = *code.strip_prefix(before)? else { return None };
    Some(i32::from_le_bytes([a, b, c, d]))
}

impl Site {
    /// X4's displacement, when the call is as read and goes to the function it is to go to.
    fn x4s(&self) -> Option<i32> {
        let at = image::address(self.rva);
        let mut code = [0; LONGEST];
        let code = code.get_mut(..self.before.len() + CALL)?;
        for (i, byte) in code.iter_mut().enumerate() {
            *byte = Address::new(at.value() - self.before.len() + i).read()?;
        }
        let far = displacement(self.before, code)?;
        let entry = Address::new(at.value().wrapping_add(CALL).wrapping_add_signed(far as isize));
        let kernel32 = (*b"kernel32.dll\0").map(u16::from);
        (entry.read::<usize>()? == os::export(&kernel32, self.name)?.value()).then_some(far)
    }

    /// The displacement to our word.
    fn ours(&self, page: OwnPage<4096>) -> Option<i32> {
        let word = page.address_at::<0>().offset(self.ours * size_of::<u64>()).as_c().cast_const();
        patch::disp_fits(self.rva, CALL as u32, word).then(|| patch::disp_to(self.rva, CALL as u32, word))
    }

    /// `new` in place of `old`.
    fn exchange(&self, old: i32, new: i32) -> bool {
        let base = Address::new(image::base() as usize);
        patch::swap_block(base, self.rva + DISPLACEMENT as u32, &old.to_le_bytes(), &new.to_le_bytes())
    }
}

/// X4's calls become ours: the wait, the release, the priority. All, or none.
pub(super) fn install(ours: [Code; 3]) -> bool {
    let fits = |page| SITES.iter().all(|site| site.ours(page).is_some());
    let Some(page) = PAGE.get().or_else(|| OwnPage::near(&RUN, fits)) else { return false };
    PAGE.set(Some(page));
    page.word::<0>().store_code(ours[0]);
    page.word::<8>().store_code(ours[1]);
    page.word::<16>().store_code(ours[2]);
    for (site, x4s) in SITES.iter().zip(&X4S) {
        let Some(far) = site.x4s() else { return false };
        x4s.store(far, Relaxed);
    }
    for (site, x4s) in SITES.iter().zip(&X4S) {
        if !site.ours(page).is_some_and(|new| site.exchange(x4s.load(Relaxed), new)) {
            let _ = restore();
            return false;
        }
        OURS.fetch_add(1, Relaxed);
    }
    true
}

/// X4's calls again, the last one first; false when one is not ours any more.
pub(super) fn restore() -> bool {
    let Some(page) = PAGE.get() else { return true };
    while let Some(last) = (OURS.load(Relaxed) as usize).checked_sub(1) {
        let site = &SITES[last];
        if !site.ours(page).is_some_and(|new| site.exchange(new, X4S[last].load(Relaxed))) {
            return false;
        }
        OURS.fetch_sub(1, Relaxed);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only X4's own code before the call and a call through the import table are taken.
    #[test]
    fn other_code_is_refused() {
        let mut code = [0; RELEASE_ONE.len() + CALL];
        code[..RELEASE_ONE.len()].copy_from_slice(&RELEASE_ONE);
        code[RELEASE_ONE.len()..].copy_from_slice(&[0xff, 0x15, 0xfe, 0xff, 0xff, 0xff]);
        assert_eq!(displacement(&RELEASE_ONE, &code), Some(-2));
        code[RELEASE_ONE.len() + 1] = 0x25; // a jump
        assert_eq!(displacement(&RELEASE_ONE, &code), None);
        code[RELEASE_ONE.len() + 1] = 0x15;
        code[6] = 2; // two at once
        assert_eq!(displacement(&RELEASE_ONE, &code), None);
    }

    /// Every displacement lies in one 16-byte block, and every site's code fits the buffer.
    #[test]
    fn every_site_can_be_exchanged_at_once() {
        for site in &SITES {
            assert!((site.rva + DISPLACEMENT as u32) % 16 <= 12 && site.before.len() + CALL <= LONGEST);
            assert!(site.ours < 3);
        }
    }
}
