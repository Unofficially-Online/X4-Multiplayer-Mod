//! Per-thread values: our own thread-locals (C's `_Thread_local`), and X4's per-thread block (its random word).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::address::Address;
#[cfg(windows)]
use crate::generated::{teb, thread_state};
use crate::mem::Plain;

#[cfg(windows)]
unsafe extern "system" {
    fn TlsAlloc() -> u32;
    fn TlsGetValue(index: u32) -> *mut c_void;
    fn TlsSetValue(index: u32, value: *mut c_void) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{TlsAlloc, TlsGetValue, TlsSetValue};

/// TLS_OUT_OF_INDEXES.
const NO_INDEX: u32 = u32::MAX;

/// Windows x64 TEB: TlsSlots, the first 64 TLS slot values of the thread (what TlsGetValue reads for index < 64).
#[cfg(windows)]
const TEB_TLS_SLOTS: usize = 0x1480;
/// Windows x64 TEB: TlsExpansionSlots, the pointer to slots 64..1088 (NULL until the thread stores one of them).
const TEB_TLS_EXPANSION_SLOTS: usize = 0x1780;
/// The number of TLS slots kept in the TEB itself.
const TEB_SLOTS: u32 = 64;

/// A value of up to 8 bytes per thread, every thread starting at `initial` (C's `static _Thread_local T x = v;`).
/// Kept in one Windows TLS slot, allocated at first use; a thread that never set it reads `initial`. Reads and
/// writes go to the TEB's slot directly (inline, as C's `_Thread_local` access is): no TlsGetValue call, so the
/// thread's last error stays untouched, as with C's.
pub struct ThreadLocal<T: Plain> {
    index: AtomicU32,
    initial: u64,
    kind: core::marker::PhantomData<T>,
}

// SAFETY: each thread reads and writes only its own slot value; the slot index is set once, atomically.
unsafe impl<T: Plain> Sync for ThreadLocal<T> {}

impl<T: Plain> ThreadLocal<T> {
    /// A thread-local whose every thread starts at `initial`.
    pub const fn new(initial: T) -> Self {
        const {
            assert!(size_of::<T>() <= 8, "x4::ThreadLocal holds at most 8 bytes; larger values: ask the lead")
        };
        Self { index: AtomicU32::new(NO_INDEX), initial: to_bits(initial), kind: core::marker::PhantomData }
    }

    /// The slot index, allocated on the first use of any thread.
    #[inline(always)]
    fn slot(&self) -> u32 {
        let index = self.index.load(Ordering::Acquire);
        if index != NO_INDEX {
            return index;
        }
        self.allocate()
    }

    /// The first use: a Windows TLS index for this value (kept for the process's life).
    #[cold]
    #[inline(never)]
    fn allocate(&self) -> u32 {
        // SAFETY: TlsAlloc has no preconditions.
        let fresh = unsafe { TlsAlloc() };
        assert!(fresh != NO_INDEX, "out of Windows TLS slots");
        match self.index.compare_exchange(NO_INDEX, fresh, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => fresh,
            Err(won) => won, // another thread allocated first; ours stays unused (a slot is never freed)
        }
    }

    /// This thread's value: one load of the index and one of the TEB slot (the rest out of line, cold).
    #[inline(always)]
    pub fn get(&self) -> T {
        let index = self.index.load(Ordering::Acquire);
        let bits = if index < TEB_SLOTS { slot_get_low(index) } else { self.get_slow() };
        from_bits(bits ^ self.initial)
    }

    /// Set this thread's value: one load of the index and one store into the TEB slot (the rest out of line, cold).
    #[inline(always)]
    pub fn set(&self, value: T) {
        // Stored XOR initial so an unset slot (0) reads as `initial`.
        let bits = to_bits(value) ^ self.initial;
        let index = self.index.load(Ordering::Acquire);
        if index < TEB_SLOTS { slot_set_low(index, bits) } else { self.set_slow(bits) }
    }

    /// get's rare cases: the first use (no index yet) or an index from 64 (the expansion slots).
    #[cold]
    #[inline(never)]
    fn get_slow(&self) -> u64 {
        slot_get(self.slot())
    }

    /// set's rare cases: the first use (no index yet) or an index from 64 (the expansion slots).
    #[cold]
    #[inline(never)]
    fn set_slow(&self, bits: u64) {
        slot_set(self.slot(), bits);
    }
}

/// This thread's value of a TLS index below 64: one load of the TEB's TlsSlots (TlsGetValue's own read).
#[cfg(windows)]
#[inline(always)]
fn slot_get_low(index: u32) -> u64 {
    let value: u64;
    // SAFETY: this thread's TEB is mapped while it runs; TlsSlots holds 64 words; the caller checked index < 64.
    unsafe {
        core::arch::asm!("mov {value}, qword ptr gs:[{index} * 8 + {slots}]", index = in(reg) index as usize,
            value = out(reg) value, slots = const TEB_TLS_SLOTS, options(nostack, readonly, preserves_flags))
    };
    value
}

/// This thread's value of a TLS index (not Windows: the pthread key TlsAlloc gave).
#[cfg(not(windows))]
#[inline(always)]
fn slot_get_low(index: u32) -> u64 {
    // SAFETY: a key of TlsAlloc; pthread_getspecific only reads the calling thread's value.
    unsafe { TlsGetValue(index) as u64 }
}

/// Store this thread's value of a TLS index (not Windows: the pthread key TlsAlloc gave).
#[cfg(not(windows))]
#[inline(always)]
fn slot_set_low(index: u32, bits: u64) {
    // SAFETY: as slot_get_low; the calling thread's own value.
    unsafe { TlsSetValue(index, bits as *mut c_void) };
}

/// Store this thread's value of a TLS index below 64: one store into the TEB's TlsSlots (TlsSetValue's own).
#[cfg(windows)]
#[inline(always)]
fn slot_set_low(index: u32, bits: u64) {
    // SAFETY: as slot_get_low; the thread's own slot.
    unsafe {
        core::arch::asm!("mov qword ptr gs:[{index} * 8 + {slots}], {bits}", index = in(reg) index as usize,
            bits = in(reg) bits, slots = const TEB_TLS_SLOTS, options(nostack, preserves_flags))
    };
}

/// This thread's value of a TLS index (TlsGetValue's read): 0 for a slot the thread never stored.
fn slot_get(index: u32) -> u64 {
    if index < TEB_SLOTS || cfg!(not(windows)) {
        return slot_get_low(index);
    }
    let teb = teb().as_c().cast::<u8>();
    // SAFETY: this thread's TEB; the expansion pointer is a plain word.
    let expansion = unsafe { teb.add(TEB_TLS_EXPANSION_SLOTS).cast::<*const u64>().read_volatile() };
    if expansion.is_null() {
        return 0;
    }
    // SAFETY: the expansion array holds 1024 words, allocated by Windows; TlsAlloc never hands out more indexes.
    unsafe { expansion.add((index - TEB_SLOTS) as usize).read_volatile() }
}

/// Store this thread's value of a TLS index (TlsSetValue's store; the call itself only where Windows must first
/// allocate the thread's expansion slots).
fn slot_set(index: u32, bits: u64) {
    if index < TEB_SLOTS || cfg!(not(windows)) {
        slot_set_low(index, bits);
        return;
    }
    let teb = teb().as_c().cast::<u8>();
    // SAFETY: as slot_get.
    let expansion = unsafe { teb.add(TEB_TLS_EXPANSION_SLOTS).cast::<*mut u64>().read_volatile() };
    if expansion.is_null() {
        slot_set_first(index, bits);
        return;
    }
    // SAFETY: as slot_get; the thread's own slot.
    unsafe { expansion.add((index - TEB_SLOTS) as usize).write_volatile(bits) };
}

/// The thread's first store into an expansion slot: TlsSetValue allocates the array.
#[cold]
#[inline(never)]
fn slot_set_first(index: u32, bits: u64) {
    // SAFETY: an index TlsAlloc handed out; the value is a plain word.
    let stored = unsafe { TlsSetValue(index, bits as usize as *mut c_void) };
    assert!(stored != 0, "TlsSetValue failed");
}

/// This thread's value of a TLS index by TlsGetValue itself (the self-test's reference).
pub fn slot_by_windows(index: u32) -> u64 {
    // SAFETY: TlsGetValue reads the calling thread's slot; any index TlsAlloc handed out is valid.
    unsafe { TlsGetValue(index) as u64 }
}

impl<T: Plain> ThreadLocal<T> {
    /// The Windows TLS index behind this value (allocated now if no thread used it yet); for the self-test.
    pub fn windows_index(&self) -> u32 {
        self.slot()
    }
}

/// A value's bytes as a u64 (zero-extended).
const fn to_bits<T: Plain>(value: T) -> u64 {
    let mut bytes = [0u8; 8];
    // SAFETY: T is plain and at most 8 bytes (checked in new); its bytes are copied into the low bytes.
    unsafe {
        core::ptr::copy_nonoverlapping((&raw const value).cast::<u8>(), bytes.as_mut_ptr(), size_of::<T>())
    };
    u64::from_le_bytes(bytes)
}

/// A u64's low bytes as a T.
fn from_bits<T: Plain>(bits: u64) -> T {
    let bytes = bits.to_le_bytes();
    // SAFETY: T is plain (any bytes are valid) and at most 8 bytes.
    unsafe { core::ptr::read_unaligned(bytes.as_ptr().cast::<T>()) }
}

/// X4 9.00 Linux static TLS offsets from the x86-64 thread pointer `fs:[0]` (matching `src/native/engine/x4/tls.h`).
#[cfg(not(windows))]
pub const LINUX_RNG_OFFSET: isize = -0x2720;
#[cfg(not(windows))]
pub const LINUX_TIME_OFFSET: isize = -0x2728;
#[cfg(not(windows))]
pub const LINUX_PREVIOUS_TIME_OFFSET: isize = -0x2628;
#[cfg(not(windows))]
pub const LINUX_VIEW_OFFSET: isize = -0x2620;

/// This thread's x86-64 Linux thread pointer (`fs:[0]`, glibc's TCB self pointer).
#[cfg(not(windows))]
#[inline(always)]
pub fn thread_pointer() -> Address {
    let tp: usize;
    // SAFETY: `fs:[0]` holds the TCB self pointer on x86-64 Linux (System V ABI / glibc).
    unsafe {
        core::arch::asm!("mov {}, qword ptr fs:[0]", out(reg) tp, options(nostack, readonly, preserves_flags))
    };
    Address::new(tp)
}

/// This thread's TEB (not Windows: 0, since Linux uses `fs:[0]` via `thread_pointer()`).
#[cfg(not(windows))]
pub(crate) fn teb() -> Address {
    Address::new(0)
}

/// This thread's TEB.
#[cfg(windows)]
#[inline(always)]
pub(crate) fn teb() -> Address {
    let teb: usize;
    // SAFETY: gs:[0x30] is the TEB's self pointer on x64 Windows.
    unsafe {
        core::arch::asm!("mov {}, gs:[0x30]", out(reg) teb, options(nostack, readonly, preserves_flags))
    };
    Address::new(teb)
}

/// X4's per-thread block on this thread:
/// - Windows: TLS slot 0 of the TEB's slot array; NULL when the thread has none.
/// - Linux: the x86-64 thread pointer (`fs:[0]`), from which X4's static TLS lives at negative offsets
///   (`LINUX_RNG_OFFSET`, `LINUX_TIME_OFFSET`, `LINUX_VIEW_OFFSET`).
#[cfg(windows)]
pub fn x4_block() -> Address {
    let slots_at = teb().offset(teb::proposed::THREAD_LOCAL_STORAGE_POINTER);
    // SAFETY: this thread's TEB is mapped while the thread runs; its slot-array pointer is a plain word.
    let slots = unsafe { slots_at.as_c().cast::<usize>().read_volatile() };
    if slots == 0 {
        return Address::NULL;
    }
    // SAFETY: the slot array of this thread (allocated by the loader when the thread started); slot 0 is a word.
    Address::new(unsafe { (slots as *const usize).read_volatile() })
}

/// X4's per-thread block on Linux: this thread's `fs:[0]` thread pointer (never dereferences a Windows TEB).
#[cfg(not(windows))]
#[inline(always)]
pub fn x4_block() -> Address {
    thread_pointer()
}

/// The address of this thread's X4 random word (the state Random::U64State steps); NULL when there is none.
#[cfg(windows)]
pub fn random_word_address() -> Address {
    let block = x4_block();
    if block.is_null() { Address::NULL } else { block.offset(thread_state::RNG_STATE) }
}

/// The address of this thread's X4 random word on Linux (`fs:[0] + GATE_TLS_LINUX_RNG`); NULL if `fs:[0]` is 0.
#[cfg(not(windows))]
#[inline(always)]
pub fn random_word_address() -> Address {
    let block = x4_block();
    if block.is_null() {
        Address::NULL
    } else {
        Address::new(block.value().wrapping_add_signed(LINUX_RNG_OFFSET))
    }
}

/// The address of this thread's X4 game time (`CurTime`) on Linux (`fs:[0] + GATE_TLS_LINUX_TIME`).
#[cfg(not(windows))]
#[inline(always)]
pub fn linux_cur_time_address() -> Address {
    let block = x4_block();
    if block.is_null() {
        Address::NULL
    } else {
        Address::new(block.value().wrapping_add_signed(LINUX_TIME_OFFSET))
    }
}

/// The address of this thread's X4 view selector on Linux (`fs:[0] + GATE_TLS_LINUX_VIEW`).
#[cfg(not(windows))]
#[inline(always)]
pub fn linux_view_address() -> Address {
    let block = x4_block();
    if block.is_null() {
        Address::NULL
    } else {
        Address::new(block.value().wrapping_add_signed(LINUX_VIEW_OFFSET))
    }
}

/// This thread's X4 random word (a plain load, as X4 reads it); None when there is none.
pub fn random_word() -> Option<u64> {
    let at = random_word_address();
    if at.is_null() {
        return None;
    }
    // SAFETY: this thread's own X4 TLS block, live while the thread runs.
    Some(unsafe { at.as_c().cast::<u64>().read_volatile() })
}

/// Set this thread's X4 random word, as X4's own code stores it (a plain store); false when there is none.
pub fn set_random_word(value: u64) -> bool {
    let at = random_word_address();
    if at.is_null() {
        return false;
    }
    // SAFETY: this thread's own X4 TLS block, live while the thread runs; X4 itself stores this word in place.
    unsafe { at.as_c().cast::<u64>().write_volatile(value) };
    true
}

/// The TEB's TLS slot array of this thread, by a plain load (as C's `*(void ***)(NtCurrentTeb() + 0x58)`); a module
/// then reads slot 0 guarded (`Address::read`) or plainly (`x4_block`) exactly as its C does.
#[cfg(windows)]
pub fn slot_array() -> Address {
    let slots_at = teb().offset(teb::proposed::THREAD_LOCAL_STORAGE_POINTER);
    // SAFETY: this thread's TEB is mapped while the thread runs; the slot-array pointer is a plain word.
    Address::new(unsafe { slots_at.as_c().cast::<usize>().read_volatile() })
}

/// Linux has no Windows TEB slot array (static TLS lives below `fs:[0]`); returns NULL safely.
#[cfg(not(windows))]
pub fn slot_array() -> Address {
    Address::NULL
}

/// A plain load of a value inside X4's per-thread block of this thread (C's `*(T *)(block + offset)`); None when
/// the thread has no block.
pub fn block_load<T: Plain>(offset: usize) -> Option<T> {
    let block = x4_block();
    if block.is_null() {
        return None;
    }
    // SAFETY: this thread's own X4 TLS block, live while the thread runs; any bytes are a valid T (Plain).
    Some(unsafe { block.offset(offset).as_c().cast::<T>().read_volatile() })
}

/// The gate's TLS index (C's `_tls_index`: this DLL's slot in every thread's ThreadLocalStoragePointer array).
#[cfg(windows)]
static STATIC_INDEX: AtomicU32 = AtomicU32::new(NO_INDEX);

/// The calling thread's static TLS base on Linux (`fs:[0]`, glibc's thread pointer).
#[cfg(not(windows))]
#[inline(always)]
pub fn static_block() -> Address {
    thread_pointer()
}

/// The calling thread's static TLS block of the gate (where C's `_Thread_local` variables live), as C's own
/// thread-local access finds it: `gs:[0x58][_tls_index]`.
#[cfg(windows)]
#[inline(always)]
pub fn static_block() -> Address {
    let index = STATIC_INDEX.load(Ordering::Relaxed);
    let index = if index == NO_INDEX { static_index_now() } else { index };
    let block: usize;
    // SAFETY: this thread's TEB is mapped while it runs; ThreadLocalStoragePointer holds one block per module with
    // static TLS, the gate's at its _tls_index (allocated by the loader for every thread).
    unsafe {
        core::arch::asm!("mov {block}, qword ptr gs:[{array}]", "mov {block}, qword ptr [{block} + {index} * 8]",
            block = out(reg) block, index = in(reg) index as usize,
            array = const teb::proposed::THREAD_LOCAL_STORAGE_POINTER, options(nostack, readonly, preserves_flags))
    };
    Address::new(block)
}

/// The first use: C gives `_tls_index`.
#[cfg(windows)]
#[cold]
#[inline(never)]
fn static_index_now() -> u32 {
    let index = crate::bridge::tls_index();
    STATIC_INDEX.store(index, Ordering::Relaxed);
    index
}
