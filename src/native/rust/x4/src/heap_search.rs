//! X4's own heap for graphics memory (`Vulkan::Alloc`, 9.00 `0x10213f0`) keeps its free pieces in one unsorted list of
//! 24-byte places. The search for a piece (`0x1020a10`) and the search for a returned piece's neighbours (`0x1020f80`)
//! each walk that whole list, one place after the other. Alignment leaves a sliver at most pieces, so the list grows
//! long: 10,000 to 15,000 places in a battle, three in four of them under 128 bytes. Here both walks look at four places
//! at a time and find what X4's walk finds, place for place.
//!
//! X4 comes here by a jump from the last instructions before its loop, with its registers as they are, and goes on
//! behind the loop with the answer in the registers where its loop leaves it. In `check` nothing is replaced: X4's
//! loop has run, and its answer is held against ours. The switch and the patches: the engine's `perf::heap_search`.
#![cfg_attr(not(windows), allow(dead_code))]
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Relaxed, Release},
};

/// No place found.
const NONE: u32 = u32::MAX;
/// The answer's low half: X4's own loop, please.
const LEAVE: u32 = u32::MAX - 1;
/// Sizes and alignments from here on are not the wide walk's business (its comparisons are signed).
const TOO_BIG: u64 = 1 << 62;
/// The words of a place: where the piece begins, its bytes (0: an empty place), one nobody compares.
const WORDS: usize = 3;
/// Places looked at in one go.
const WIDE: usize = 4;

/// Ours in this step (off while a comparison in one game has its off half).
static ON: AtomicU32 = AtomicU32::new(0);
/// Walks for a piece; the places in their lists; X4's answer was another one (`check` only).
static SEARCHES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The same for a returned piece's neighbours.
static RETURNS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Where X4 goes on: in front of its loop, behind it, and the two ways behind the instruction a check stands on.
#[repr(usize)]
#[derive(Clone, Copy)]
pub enum Way {
    /// The search's own loop.
    SearchLoop,
    /// Behind the search's loop.
    SearchOver,
    /// Behind the search's first question: a piece that fits closely.
    SearchClose,
    /// None that does.
    SearchNone,
    /// The neighbours' own loop.
    ReturnLoop,
    /// Behind the neighbours' loop.
    ReturnOver,
    /// A neighbour behind it, and one before it.
    ReturnBoth,
    /// A neighbour behind it only.
    ReturnBehind,
    /// A neighbour before it only.
    ReturnBefore,
    /// No neighbour.
    ReturnNone,
}

/// The number of `Way`s.
pub const WAYS: usize = 10;
/// Their addresses in the running X4, read by the thunks.
static WAY: [AtomicUsize; WAYS] = [const { AtomicUsize::new(0) }; WAYS];

/// Before a thunk is aimed at: where it goes on.
pub fn set_way(way: Way, address: crate::Address) {
    set_place(way as usize, address.as_c() as usize);
}

/// `set_way` by its number (the self test's own places).
pub(crate) fn set_place(way: usize, address: usize) {
    WAY[way].store(address, Release);
}

/// The way for the step that begins (frame thread, any time: each walk asks once).
pub fn set(on: bool) {
    ON.store(u32::from(on), Relaxed);
}

/// Walks, places and differences of the search, then of the returned pieces.
pub fn counts() -> [[u64; 3]; 2] {
    [&SEARCHES, &RETURNS].map(|group| group.each_ref().map(|n| n.load(Relaxed)))
}

/// What a walk for a piece has found so far.
#[derive(Clone, Copy)]
struct Search {
    /// The place of the smallest piece that fits closely (less than one alignment too large).
    close: u32,
    /// Its bytes.
    close_size: u64,
    /// The place of the largest piece that fits.
    largest: u32,
    /// Its bytes.
    largest_size: u64,
}

impl Search {
    /// Nothing yet.
    const START: Self = Self { close: NONE, close_size: 0, largest: NONE, largest_size: 0 };

    /// X4's questions at place `i`; true: a perfect fit, the walk is over.
    #[inline(always)]
    fn ask(&mut self, i: u32, piece: [u64; 2], need: u64, mask: u64) -> bool {
        let [start, size] = piece;
        let pad = (start.wrapping_add(mask) & !mask).wrapping_sub(start);
        if pad == 0 && size == need {
            self.close = i;
            return true;
        }
        if need.wrapping_add(pad) <= size {
            if size <= mask.wrapping_add(need) && (self.close == NONE || size < self.close_size) {
                (self.close, self.close_size) = (i, size);
            }
            if size > self.largest_size {
                (self.largest, self.largest_size) = (i, size);
            }
        }
        false
    }

    /// The answer for the thunk: the close one in the low half, the largest in the high half.
    fn packed(self) -> u64 {
        u64::from(self.close) | u64::from(self.largest) << 32
    }
}

/// The neighbours of a returned piece found so far.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Neighbours {
    /// The place of the one that ends where the returned piece starts.
    before: u32,
    /// The place of the one that starts where it ends.
    behind: u32,
}

impl Neighbours {
    /// Nothing yet.
    const START: Self = Self { before: NONE, behind: NONE };

    /// X4's questions at place `i`; true: both are found, the walk is over.
    #[inline(always)]
    fn ask(&mut self, i: u32, piece: [u64; 2], start: u64, end: u64) -> bool {
        let [at, size] = piece;
        if size != 0 {
            if size.wrapping_add(at) == start {
                self.before = i;
                return self.behind != NONE;
            }
            if at == end {
                self.behind = i;
                return self.before != NONE;
            }
        }
        false
    }

    /// The answer for the thunk: the one before in the low half, the one behind in the high half.
    fn packed(self) -> u64 {
        u64::from(self.before) | u64::from(self.behind) << 32
    }
}

/// Start and bytes of place `i`.
///
/// # Safety
/// `list` holds more than `i` places.
#[inline(always)]
unsafe fn piece(list: *const u64, i: usize) -> [u64; 2] {
    // SAFETY: the caller's; X4's lists are aligned to 8.
    unsafe { [list.add(i * WORDS).read(), list.add(i * WORDS + 1).read()] }
}

/// The processor has AVX2 and the system keeps its registers.
pub fn wide() -> bool {
    use core::arch::x86_64::{__cpuid, __cpuid_count};
    /// OSXSAVE and AVX in leaf 1's ecx.
    const SAVED: u32 = 1 << 27 | 1 << 28;
    /// AVX2 in leaf 7's ebx.
    const AVX2: u32 = 1 << 5;
    /// The registers of SSE and AVX in the system's word.
    const KEPT: u32 = 6;
    // SAFETY: cpuid is there in every 64-bit processor.
    #[allow(unused_unsafe)]
    let (most, one, seven) = unsafe { (__cpuid(0).eax, __cpuid(1).ecx, __cpuid_count(7, 0).ebx) };
    if most < 7 || one & SAVED != SAVED || seven & AVX2 == 0 {
        return false;
    }
    let state: u32;
    // SAFETY: OSXSAVE is set, so xgetbv is allowed; it changes eax and edx only.
    unsafe {
        core::arch::asm!("xgetbv", in("ecx") 0, out("eax") state, out("edx") _, options(nomem, nostack));
    }
    state & KEPT == KEPT
}

/// X4's walk for a piece of `need` bytes at a multiple of `mask + 1`, four places at a time.
///
/// # Safety
/// The processor has AVX2 (`wide`); `list` holds `count` places that nobody changes; `need`, `mask` < `TOO_BIG`.
#[target_feature(enable = "avx2")]
unsafe fn search_wide(list: *const u64, count: usize, need: u64, mask: u64) -> Search {
    use core::arch::x86_64::*;
    let mut found = Search::START;
    let whole = count & !(WIDE - 1);
    let below = _mm256_set1_epi64x(need as i64 - 1);
    // a closer fit is smaller than this
    let mut limit = _mm256_set1_epi64x((need + mask + 1) as i64);
    let mut most = _mm256_setzero_si256();
    let mut i = 0;
    while i < whole {
        // SAFETY: four places are twelve words, all inside the list.
        let [a, b, c] = unsafe {
            let at = list.add(i * WORDS);
            [
                _mm256_loadu_si256(at.cast()),
                _mm256_loadu_si256(at.add(4).cast()),
                _mm256_loadu_si256(at.add(8).cast()),
            ]
        };
        // the sizes of places 1, 0, 3, 2
        let sizes = _mm256_blend_epi32::<0x30>(_mm256_blend_epi32::<0x0c>(b, a), c);
        let wanted = _mm256_or_si256(_mm256_cmpgt_epi64(limit, sizes), _mm256_cmpgt_epi64(sizes, most));
        let fits = _mm256_and_si256(_mm256_cmpgt_epi64(sizes, below), wanted);
        // a size beyond the signed numbers is X4's question too
        if _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_or_si256(fits, sizes))) != 0 {
            for k in i..i + WIDE {
                // SAFETY: inside the list.
                if found.ask(k as u32, unsafe { piece(list, k) }, need, mask) {
                    return found;
                }
            }
            if found.close != NONE {
                limit = _mm256_set1_epi64x(found.close_size as i64);
            }
            most = _mm256_set1_epi64x(found.largest_size as i64);
        }
        i += WIDE;
    }
    for k in whole..count {
        // SAFETY: inside the list.
        if found.ask(k as u32, unsafe { piece(list, k) }, need, mask) {
            break;
        }
    }
    found
}

/// X4's walk for the neighbours of the piece from `start` to `end`, four places at a time.
///
/// # Safety
/// The processor has AVX2 (`wide`); `list` holds `count` places that nobody changes.
#[target_feature(enable = "avx2")]
unsafe fn neighbours_wide(list: *const u64, count: usize, start: u64, end: u64) -> Neighbours {
    use core::arch::x86_64::*;
    let mut found = Neighbours::START;
    let whole = count & !(WIDE - 1);
    let (starts, ends) = (_mm256_set1_epi64x(start as i64), _mm256_set1_epi64x(end as i64));
    let mut i = 0;
    while i < whole {
        // SAFETY: four places are twelve words, all inside the list.
        let [a, b, c] = unsafe {
            let at = list.add(i * WORDS);
            [
                _mm256_loadu_si256(at.cast()),
                _mm256_loadu_si256(at.add(4).cast()),
                _mm256_loadu_si256(at.add(8).cast()),
            ]
        };
        // the sizes of places 1, 0, 3, 2; the starts of 0, 3, 2, 1, then in the sizes' order
        let sizes = _mm256_blend_epi32::<0x30>(_mm256_blend_epi32::<0x0c>(b, a), c);
        let at = _mm256_blend_epi32::<0x30>(_mm256_blend_epi32::<0x0c>(a, c), b);
        let at = _mm256_permute4x64_epi64::<0x93>(at);
        let before = _mm256_cmpeq_epi64(_mm256_add_epi64(at, sizes), starts);
        let behind = _mm256_cmpeq_epi64(at, ends);
        if _mm256_movemask_epi8(_mm256_or_si256(before, behind)) != 0 {
            for k in i..i + WIDE {
                // SAFETY: inside the list.
                if found.ask(k as u32, unsafe { piece(list, k) }, start, end) {
                    return found;
                }
            }
        }
        i += WIDE;
    }
    for k in whole..count {
        // SAFETY: inside the list.
        if found.ask(k as u32, unsafe { piece(list, k) }, start, end) {
            break;
        }
    }
    found
}

/// Another walk over `count` places.
fn note(group: &[AtomicU64; 3], count: usize) {
    group[0].fetch_add(1, Relaxed);
    group[1].fetch_add(count as u64, Relaxed);
}

/// The search is for us: numbers a signed comparison takes, and a list whose places have a 32-bit number.
fn ours(count: usize, need: u64, mask: u64) -> bool {
    count < LEAVE as usize && need < TOO_BIG && mask < TOO_BIG
}

/// The walk for a piece of `need` bytes at a multiple of `mask + 1` in `list`: the close one and the largest, `u32::MAX`
/// for none (the largest means nothing beside a close one). None without AVX2.
pub fn piece_for(list: &[[u64; WORDS]], need: u64, mask: u64) -> Option<[u32; 2]> {
    // SAFETY: AVX2 is there, the numbers are small enough, and the slice is the list.
    let found = || unsafe { search_wide(list.as_ptr().cast(), list.len(), need, mask) };
    (ours(list.len(), need, mask) && wide()).then(found).map(|found| [found.close, found.largest])
}

/// The walk for the neighbours of the piece from `start` to `end` in `list`: the one before it and the one behind it,
/// `u32::MAX` for none. None without AVX2.
pub fn neighbours_of(list: &[[u64; WORDS]], start: u64, end: u64) -> Option<[u32; 2]> {
    // SAFETY: AVX2 is there, and the slice is the list.
    let found = || unsafe { neighbours_wide(list.as_ptr().cast(), list.len(), start, end) };
    (list.len() < LEAVE as usize && wide()).then(found).map(|found| [found.before, found.behind])
}

/// The thunk `x4_heap_search`: X4 stands in front of its loop.
///
/// # Safety
/// X4's own registers: `list` holds `count` places, the heap's lock is held. Aimed at only when `wide` said yes.
unsafe extern "win64" fn search(list: *const u64, count: usize, need: u64, mask: u64) -> u64 {
    if ON.load(Relaxed) == 0 || !ours(count, need, mask) {
        return u64::from(LEAVE);
    }
    note(&SEARCHES, count);
    // SAFETY: the caller's.
    unsafe { search_wide(list, count, need, mask) }.packed()
}

/// The thunk `x4_heap_search_check`: X4's loop has run and found `close` and `largest`.
///
/// # Safety
/// As `search`; the list is as the loop read it.
unsafe extern "win64" fn search_check(
    list: *const u64,
    count: usize,
    need: u64,
    mask: u64,
    close: u64,
    largest: u64,
) {
    if !ours(count, need, mask) {
        return;
    }
    note(&SEARCHES, count);
    // SAFETY: the caller's.
    let found = unsafe { search_wide(list, count, need, mask) };
    // the largest is asked for only when nothing fits closely
    let same = found.close == close as u32 && (found.close != NONE || found.largest == largest as u32);
    if !same {
        SEARCHES[2].fetch_add(1, Relaxed);
    }
}

/// The thunk `x4_heap_return`: X4 stands in front of its loop.
///
/// # Safety
/// As `search`.
unsafe extern "win64" fn give_back(list: *const u64, count: usize, start: u64, end: u64) -> u64 {
    if ON.load(Relaxed) == 0 || count >= LEAVE as usize {
        return u64::from(LEAVE);
    }
    note(&RETURNS, count);
    // SAFETY: the caller's.
    unsafe { neighbours_wide(list, count, start, end) }.packed()
}

/// The thunks `x4_heap_return_both` and `x4_heap_return_one`: X4's loop has run and found `before` and `behind`.
///
/// # Safety
/// As `search_check`.
unsafe extern "win64" fn give_back_check(
    list: *const u64,
    count: usize,
    start: u64,
    end: u64,
    before: u64,
    behind: u64,
) {
    if count >= LEAVE as usize {
        return;
    }
    note(&RETURNS, count);
    // SAFETY: the caller's.
    let found = unsafe { neighbours_wide(list, count, start, end) };
    if found != (Neighbours { before: before as u32, behind: behind as u32 }) {
        RETURNS[2].fetch_add(1, Relaxed);
    }
}

// The thunks. X4 comes by `jmp`, so the frame is its own function's: the unwind words describe X4's saved registers
// and locals and the thunk's room as one frame, and a walk over the stack goes on in X4's caller.
//
// The search (0x1020a10): rbx the heap, r15 the list, rdx its places, r10 the bytes wanted, r13 the alignment less 1,
// r14 its complement; behind the loop rdi and [rbp+0x60] the close one, r12 and [rbp-0x20] the largest, -1 for none.
// r8, r9, r11, rax and rcx are written before they are read on every way from there.
//
// The returned piece (0x1020f80): r15 the list, rbp its places, r14 and r12 where the piece starts and ends; behind the
// loop r10 the one before, r9 and [rsp+0x80] the one behind. r8, rax, rcx and rdx are written before they are read.
#[cfg(windows)]
core::arch::global_asm!(
    ".text",
    ".p2align 4",
    ".globl x4_heap_search",
    ".seh_proc x4_heap_search",
    "x4_heap_search:",
    ".seh_pushreg rbp",
    ".seh_pushreg rbx",
    ".seh_pushreg rsi",
    ".seh_pushreg rdi",
    ".seh_pushreg r12",
    ".seh_pushreg r13",
    ".seh_pushreg r14",
    ".seh_pushreg r15",
    ".seh_stackalloc 0x88",
    ".seh_endprologue",
    "mov r14, r13", // X4's two instructions here
    "not r14",
    "push rdx",
    "push r10",
    "sub rsp, 0x20",
    "mov rcx, r15",
    "mov r8, r10",
    "mov r9, r13",
    "call {search}",
    "add rsp, 0x20",
    "pop r10",
    "pop rdx",
    "cmp eax, -2",
    "je 2f",
    "movsxd rdi, eax",
    "sar rax, 32",
    "mov r12, rax",
    "mov qword ptr [rbp + 0x60], rdi",
    "mov qword ptr [rbp - 0x20], r12",
    "jmp qword ptr [rip + {way} + 8]",
    "2:",
    "xor r8d, r8d",
    "xor r11d, r11d",
    "jmp qword ptr [rip + {way}]",
    ".seh_endproc",
    ".p2align 4",
    ".globl x4_heap_search_check",
    ".seh_proc x4_heap_search_check",
    "x4_heap_search_check:",
    ".seh_pushreg rbp",
    ".seh_pushreg rbx",
    ".seh_pushreg rsi",
    ".seh_pushreg rdi",
    ".seh_pushreg r12",
    ".seh_pushreg r13",
    ".seh_pushreg r14",
    ".seh_pushreg r15",
    ".seh_stackalloc 0x98",
    ".seh_endprologue",
    "push r10",
    "sub rsp, 0x38",
    "mov rcx, r15",
    "mov r8, r10",
    "mov r9, r13",
    "mov qword ptr [rsp + 0x20], rdi",
    "mov qword ptr [rsp + 0x28], r12",
    "call {search_check}",
    "add rsp, 0x38",
    "pop r10",
    "cmp rdi, -1", // X4's two instructions here
    "je 2f",
    "jmp qword ptr [rip + {way} + 16]",
    "2:",
    "jmp qword ptr [rip + {way} + 24]",
    ".seh_endproc",
    ".p2align 4",
    ".globl x4_heap_return",
    ".seh_proc x4_heap_return",
    "x4_heap_return:",
    ".seh_pushreg rbx",
    ".seh_pushreg rbp",
    ".seh_pushreg rsi",
    ".seh_pushreg rdi",
    ".seh_pushreg r12",
    ".seh_pushreg r13",
    ".seh_pushreg r14",
    ".seh_pushreg r15",
    ".seh_stackalloc 0x58",
    ".seh_endprologue",
    "sub rsp, 0x20",
    "mov rcx, r15",
    "mov rdx, rbp",
    "mov r8, r14",
    "mov r9, r12",
    "call {give_back}",
    "add rsp, 0x20",
    "cmp eax, -2",
    "je 2f",
    "movsxd r10, eax",
    "sar rax, 32",
    "mov r9, rax",
    "mov qword ptr [rsp + 0x80], r9",
    "jmp qword ptr [rip + {way} + 40]",
    "2:",
    "mov r9, -1",
    "mov r10, r9",
    "xor r8d, r8d",
    "mov rcx, r15", // X4's instruction here
    "jmp qword ptr [rip + {way} + 32]",
    ".seh_endproc",
    // both, or only the one behind it
    ".p2align 4",
    ".globl x4_heap_return_both",
    ".seh_proc x4_heap_return_both",
    "x4_heap_return_both:",
    ".seh_pushreg rbx",
    ".seh_pushreg rbp",
    ".seh_pushreg rsi",
    ".seh_pushreg rdi",
    ".seh_pushreg r12",
    ".seh_pushreg r13",
    ".seh_pushreg r14",
    ".seh_pushreg r15",
    ".seh_stackalloc 0x78",
    ".seh_endprologue",
    "push r9",
    "push r10",
    "sub rsp, 0x30",
    "mov rcx, r15",
    "mov rdx, rbp",
    "mov r8, r14",
    "mov qword ptr [rsp + 0x20], r10",
    "mov qword ptr [rsp + 0x28], r9",
    "mov r9, r12",
    "call {give_back_check}",
    "add rsp, 0x30",
    "pop r10",
    "pop r9",
    "cmp r10, -1", // X4's two instructions here
    "je 2f",
    "jmp qword ptr [rip + {way} + 48]",
    "2:",
    "jmp qword ptr [rip + {way} + 56]",
    ".seh_endproc",
    // the one before it, or none
    ".p2align 4",
    ".globl x4_heap_return_one",
    ".seh_proc x4_heap_return_one",
    "x4_heap_return_one:",
    ".seh_pushreg rbx",
    ".seh_pushreg rbp",
    ".seh_pushreg rsi",
    ".seh_pushreg rdi",
    ".seh_pushreg r12",
    ".seh_pushreg r13",
    ".seh_pushreg r14",
    ".seh_pushreg r15",
    ".seh_stackalloc 0x78",
    ".seh_endprologue",
    "push r9",
    "push r10",
    "sub rsp, 0x30",
    "mov rcx, r15",
    "mov rdx, rbp",
    "mov r8, r14",
    "mov qword ptr [rsp + 0x20], r10",
    "mov qword ptr [rsp + 0x28], r9",
    "mov r9, r12",
    "call {give_back_check}",
    "add rsp, 0x30",
    "pop r10",
    "pop r9",
    "cmp r10, r9", // X4's two instructions here
    "je 2f",
    "jmp qword ptr [rip + {way} + 64]",
    "2:",
    "jmp qword ptr [rip + {way} + 72]",
    ".seh_endproc",
    way = sym WAY,
    search = sym search,
    search_check = sym search_check,
    give_back = sym give_back,
    give_back_check = sym give_back_check,
);

#[cfg(windows)]
unsafe extern "C" {
    fn x4_heap_search();
    fn x4_heap_search_check();
    fn x4_heap_return();
    fn x4_heap_return_both();
    fn x4_heap_return_one();
}

/// The places X4 jumps to: the search's and the returned piece's thunk (`check` false), or the three that only look.
#[cfg(windows)]
pub fn thunks(check: bool) -> [Option<crate::hook::Code>; 3] {
    let code = |f: unsafe extern "C" fn()| Some(crate::hook::Code::of::<unsafe extern "C" fn()>(f));
    if check {
        [code(x4_heap_search_check), code(x4_heap_return_both), code(x4_heap_return_one)]
    } else {
        [code(x4_heap_search), code(x4_heap_return), None]
    }
}

/// No thunks for another X4 than the Windows one.
#[cfg(not(windows))]
pub fn thunks(_check: bool) -> [Option<crate::hook::Code>; 3] {
    [None; 3]
}
