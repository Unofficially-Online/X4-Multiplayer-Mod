//! Tables of our own records in memory we allocate, as C modules VirtualAlloc them at arming: zeroed, committed
//! read-write, and NULL until then. A State field `Cell<Option<OwnTable<T, N>>>` is C's `T *` (pointer-sized), so C
//! code and tests that test or read the pointer see the same thing.
use core::ptr::NonNull;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::c::CellStruct;
use crate::mem::Plain;
use crate::os;

/// A table of `N` records of ours, allocated by `allocate` and kept for good (or until `release`).
#[repr(transparent)]
pub struct OwnTable<T: Plain, const N: usize>(NonNull<[T; N]>);

impl<T: Plain, const N: usize> Clone for OwnTable<T, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Plain, const N: usize> Copy for OwnTable<T, N> {}

// SAFETY: the table is our own memory; its records are read and written by plain loads and stores under the
// module's thread rule, as C's table is (the same rule as x4::Cell).
unsafe impl<T: Plain, const N: usize> Sync for OwnTable<T, N> {}
// SAFETY: as above.
unsafe impl<T: Plain, const N: usize> Send for OwnTable<T, N> {}

impl<T: Plain, const N: usize> OwnTable<T, N> {
    /// C's `VirtualAlloc(NULL, N * sizeof(T), MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)`: zeroed; None when Windows
    /// refuses (C's NULL).
    pub fn allocate() -> Option<Self> {
        let bytes = size_of::<[T; N]>();
        // SAFETY: a fresh allocation of our own; VirtualAlloc reports failure as NULL.
        let p = unsafe {
            os::VirtualAlloc(
                core::ptr::null_mut(),
                bytes,
                os::MEM_RESERVE | os::MEM_COMMIT,
                os::PAGE_READWRITE,
            )
        };
        NonNull::new(p.cast::<[T; N]>()).map(Self)
    }

    /// The table's length (N).
    #[inline(always)]
    pub const fn len(self) -> usize {
        N
    }

    /// No records (N is 0).
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        N == 0
    }

    /// Record `i` (an index past N ends the process, where C would read past the table).
    #[inline(always)]
    pub fn at(self, i: usize) -> T {
        assert!(i < N);
        // SAFETY: an element of our own live table; plain data.
        unsafe { self.0.as_ptr().cast::<T>().add(i).read() }
    }

    /// Store record `i`.
    #[inline(always)]
    pub fn set_at(self, i: usize, value: T) {
        assert!(i < N);
        // SAFETY: as at.
        unsafe { self.0.as_ptr().cast::<T>().add(i).write(value) }
    }

    /// The whole table as a slice for `body` (one user at a time by the module's thread rule; never nested).
    pub fn with_mut<R>(self, body: impl FnOnce(&mut [T]) -> R) -> R {
        // SAFETY: our own live table; the module's thread rule makes this the only reference for the call.
        body(unsafe { &mut *self.0.as_ptr() })
    }

    /// The address C sees (`T *`).
    #[inline(always)]
    pub fn as_ptr(self) -> *mut T {
        self.0.as_ptr().cast()
    }

    /// C's `VirtualFree(table, 0, MEM_RELEASE)`: the table is gone (the caller drops every copy of the handle).
    pub fn release(self) -> bool {
        os::release(self.0.as_ptr().cast())
    }
}

// SAFETY: OwnTable is a transparent non-null pointer, so Option<OwnTable> is C's nullable `T *`.
unsafe impl<T: Plain, const N: usize> crate::c::SameLayout<*mut T> for Option<OwnTable<T, N>> {}

/// A table of `N` cell structs of ours in memory we allocate (C's VirtualAlloc'd ring whose rows C writes field by
/// field and publishes with an interlocked store): zeroed at allocation, which is a valid cell struct, and NULL until
/// then. The rows are only ever reached as cells, never copied whole.
#[repr(transparent)]
pub struct OwnCells<T: CellStruct, const N: usize>(NonNull<[T; N]>);

impl<T: CellStruct, const N: usize> Clone for OwnCells<T, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: CellStruct, const N: usize> Copy for OwnCells<T, N> {}

// SAFETY: our own memory of cells, read and written cell by cell under the module's thread rule, as C's ring is.
unsafe impl<T: CellStruct, const N: usize> Sync for OwnCells<T, N> {}
// SAFETY: as above.
unsafe impl<T: CellStruct, const N: usize> Send for OwnCells<T, N> {}

impl<T: CellStruct, const N: usize> OwnCells<T, N> {
    /// C's `VirtualAlloc(NULL, N * sizeof(T), MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)`: zeroed; None when Windows
    /// refuses (C's NULL).
    pub fn allocate() -> Option<Self> {
        let bytes = size_of::<[T; N]>();
        // SAFETY: a fresh allocation of our own; VirtualAlloc reports failure as NULL.
        let p = unsafe {
            os::VirtualAlloc(
                core::ptr::null_mut(),
                bytes,
                os::MEM_RESERVE | os::MEM_COMMIT,
                os::PAGE_READWRITE,
            )
        };
        NonNull::new(p.cast::<[T; N]>()).map(Self)
    }

    /// The table's length (N).
    #[inline(always)]
    pub const fn len(self) -> usize {
        N
    }

    /// No rows (N is 0).
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        N == 0
    }

    /// The rows, each reached through its cells (shared: cells need no exclusive reference).
    #[inline(always)]
    pub fn rows(&self) -> &[T] {
        // SAFETY: our own live table; zeroed memory is a valid cell struct and every write goes through cells.
        unsafe { &*self.0.as_ptr() }
    }

    /// The address C sees (`T *`).
    #[inline(always)]
    pub fn as_ptr(self) -> *mut T {
        self.0.as_ptr().cast()
    }

    /// C's `VirtualFree(table, 0, MEM_RELEASE)`: the table is gone (the caller drops every copy of the handle).
    pub fn release(self) -> bool {
        os::release(self.0.as_ptr().cast())
    }
}

// SAFETY: OwnCells is a transparent non-null pointer, so Option<OwnCells> is C's nullable `T *`.
unsafe impl<T: CellStruct, const N: usize> crate::c::SameLayout<*mut T> for Option<OwnCells<T, N>> {}

/// As OwnCells, but `reserve` takes only the address range of `N` rows and `grow` commits them piece by piece, so a
/// list that is rarely long costs its short length and its rows never move. The module keeps how many rows are
/// committed (its room) beside the table, as C does, and reaches no row past it.
#[repr(transparent)]
pub struct GrowCells<T: CellStruct, const N: usize>(NonNull<T>);

impl<T: CellStruct, const N: usize> Clone for GrowCells<T, N> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: CellStruct, const N: usize> Copy for GrowCells<T, N> {}

// SAFETY: as OwnCells.
unsafe impl<T: CellStruct, const N: usize> Sync for GrowCells<T, N> {}
// SAFETY: as above.
unsafe impl<T: CellStruct, const N: usize> Send for GrowCells<T, N> {}

impl<T: CellStruct, const N: usize> GrowCells<T, N> {
    /// C's `VirtualAlloc(NULL, N * sizeof(T), MEM_RESERVE, PAGE_NOACCESS)`: no row can be reached before `grow`;
    /// None when Windows refuses (C's NULL).
    pub fn reserve() -> Option<Self> {
        let range = os::reserve(crate::Address::new(0), size_of::<[T; N]>())?;
        NonNull::new(range.value() as *mut T).map(Self)
    }

    /// C's `VirtualAlloc(table + room, more * sizeof(T), MEM_COMMIT, PAGE_READWRITE)`: rows `room..room + more`,
    /// zeroed; false past N or when Windows has no memory.
    pub fn grow(self, room: usize, more: usize) -> bool {
        room.checked_add(more).is_some_and(|end| end <= N)
            && os::commit(
                crate::Address::new(self.0.as_ptr() as usize + room * size_of::<T>()),
                more * size_of::<T>(),
            )
    }

    /// The first `room` rows, each reached through its cells; `room` is what `grow` committed.
    #[inline(always)]
    pub fn rows(&self, room: usize) -> &[T] {
        assert!(room <= N);
        // SAFETY: our own live range, committed up to the room the module keeps; zeroed memory is a valid cell struct
        // and every write goes through cells.
        unsafe { core::slice::from_raw_parts(self.0.as_ptr(), room) }
    }

    /// The address C sees (`T *`).
    #[inline(always)]
    pub fn as_ptr(self) -> *mut T {
        self.0.as_ptr()
    }

    /// C's `VirtualFree(table, 0, MEM_RELEASE)`: the whole range is gone (the caller drops every copy of the handle).
    pub fn release(self) -> bool {
        os::release(self.0.as_ptr().cast())
    }
}

// SAFETY: GrowCells is a transparent non-null pointer, so Option<GrowCells> is C's nullable `T *`.
unsafe impl<T: CellStruct, const N: usize> crate::c::SameLayout<*mut T> for Option<GrowCells<T, N>> {}

/// A table of our own records whose length is known only at run time (C's `VirtualAlloc(NULL, count * sizeof(T),
/// MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)` of world_hash's items, step_watch's system buffer): zeroed, NULL
/// until allocated. A State field `Cell<Option<RunTable<T>>>` is C's `T *`. The room is the allocation's own (its
/// committed pages), so no length the module keeps can reach past it; the module keeps its count as C does.
/// `allocate` notes the room in a process-wide list (`ROOMS`), so `at` / `set_at` (a census's hot path) ask Windows
/// nothing; a table C allocated is not listed and its room is asked of Windows (VirtualQuery) as before.
#[repr(transparent)]
pub struct RunTable<T: Plain>(NonNull<T>);

impl<T: Plain> Clone for RunTable<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Plain> Copy for RunTable<T> {}

// SAFETY: as OwnTable.
unsafe impl<T: Plain> Sync for RunTable<T> {}
// SAFETY: as above.
unsafe impl<T: Plain> Send for RunTable<T> {}

impl<T: Plain> RunTable<T> {
    /// C's `VirtualAlloc(NULL, count * sizeof(T), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)`: zeroed; None when
    /// Windows refuses or the size overflows (C's NULL).
    pub fn allocate(count: usize) -> Option<Self> {
        let bytes = count.checked_mul(size_of::<T>())?;
        let table = os::alloc(bytes).and_then(|a| NonNull::new(a.value() as *mut T)).map(Self)?;
        rooms_note(table.base(), os::committed_bytes(table.base()));
        Some(table)
    }

    /// How many records the allocation holds (its committed pages / sizeof(T); at least the count allocated), asked
    /// of Windows.
    pub fn room(self) -> usize {
        os::committed_bytes(self.base()) / size_of::<T>().max(1)
    }

    /// The room `allocate` noted (no call into Windows), or asked of Windows for a table C allocated.
    fn room_known(self) -> usize {
        rooms_find(self.base()).unwrap_or_else(|| os::committed_bytes(self.base())) / size_of::<T>().max(1)
    }

    /// Record `i` (an index past the room ends the process, where C would read past the table).
    pub fn at(self, i: usize) -> T {
        assert!(i < self.room_known(), "RunTable: record {i} past the table's room");
        // SAFETY: record i lies in our own live allocation (checked above), zeroed or written as plain data.
        unsafe { self.0.as_ptr().add(i).read() }
    }

    /// Store record `i` (an index past the room ends the process).
    pub fn set_at(self, i: usize, value: T) {
        assert!(i < self.room_known(), "RunTable: record {i} past the table's room");
        // SAFETY: as at; the module's thread rule makes this the only access to the record for the call.
        unsafe { self.0.as_ptr().add(i).write(value) }
    }

    /// The table's first byte as an address (the key of its `ROOMS` entry).
    fn base(self) -> crate::Address {
        crate::Address::new(self.0.as_ptr() as usize)
    }

    /// The whole room as a slice for `body` (one user at a time by the module's thread rule; never nested).
    pub fn with<R>(self, body: impl FnOnce(&[T]) -> R) -> R {
        let room = self.room();
        // SAFETY: our own live allocation of `room` records, zeroed or written as plain data.
        body(unsafe { core::slice::from_raw_parts(self.0.as_ptr(), room) })
    }

    /// The whole room as a mutable slice for `body` (as with).
    pub fn with_mut<R>(self, body: impl FnOnce(&mut [T]) -> R) -> R {
        let room = self.room();
        // SAFETY: as with; the module's thread rule makes this the only reference for the call.
        body(unsafe { core::slice::from_raw_parts_mut(self.0.as_ptr(), room) })
    }

    /// The first `count` records (the count the module keeps, as C's `T *` + count) as a slice for `body`, checked
    /// against the noted room: no call into Windows. For a hot path: `with` asks VirtualQuery, whose kernel cost
    /// grows with the table's pages (one per gone key froze a joiner's first census, world_hash init).
    pub fn with_rows<R>(self, count: usize, body: impl FnOnce(&[T]) -> R) -> R {
        assert!(count <= self.room_known(), "RunTable: {count} records past the table's room");
        // SAFETY: our own live allocation holds at least `count` records (checked above), zeroed or plain data.
        body(unsafe { core::slice::from_raw_parts(self.0.as_ptr(), count) })
    }

    /// The first `count` records as a mutable slice for `body` (as with_rows).
    pub fn with_rows_mut<R>(self, count: usize, body: impl FnOnce(&mut [T]) -> R) -> R {
        assert!(count <= self.room_known(), "RunTable: {count} records past the table's room");
        // SAFETY: as with_rows; the module's thread rule makes this the only reference for the call.
        body(unsafe { core::slice::from_raw_parts_mut(self.0.as_ptr(), count) })
    }

    /// The address C sees (`T *`).
    pub fn as_ptr(self) -> *mut T {
        self.0.as_ptr()
    }

    /// C's `VirtualFree(table, 0, MEM_RELEASE)`: the table is gone (the caller drops every copy of the handle).
    pub fn release(self) -> bool {
        rooms_forget(self.base());
        os::release(self.0.as_ptr().cast())
    }
}

// SAFETY: RunTable is a transparent non-null pointer, so Option<RunTable> is C's nullable `T *`.
unsafe impl<T: Plain> crate::c::SameLayout<*mut T> for Option<RunTable<T>> {}

/// How many tables' rooms `ROOMS` holds at once (more live tables are asked of Windows, as C-allocated ones are).
const ROOMS_LISTED: usize = 64;
/// The bits of a `ROOMS` word that hold the committed pages (the bits above hold the table's 64 KiB number).
const ROOM_PAGE_BITS: u32 = 33;

/// The rooms of the tables `RunTable::allocate` made, one word each: the table's address / 64 KiB (VirtualAlloc
/// places a new allocation on a 64 KiB boundary) above, its committed pages (4 KiB) below; 0 = a free entry. A
/// table released by C's VirtualFree instead of `release` stays listed until `allocate` gets its address again.
static ROOMS: [AtomicU64; ROOMS_LISTED] = [const { AtomicU64::new(0) }; ROOMS_LISTED];

/// The `ROOMS` word of a table at `base` with `bytes` committed; None when it does not fit one word.
fn rooms_word(base: crate::Address, bytes: usize) -> Option<u64> {
    let (base, pages) = (base.value() as u64, (bytes >> 12) as u64);
    let key_fits = base.is_multiple_of(0x1_0000) && base >> 16 >> (64 - ROOM_PAGE_BITS) == 0;
    let fits = key_fits && pages >> ROOM_PAGE_BITS == 0;
    (fits && pages != 0).then_some(((base >> 16) << ROOM_PAGE_BITS) | pages)
}

/// The `ROOMS` key part of the table at `base` (what rooms_word puts above the pages); None for an address off a
/// 64 KiB boundary (never a table `allocate` made: a pointer into one must not take its room).
fn rooms_key(base: crate::Address) -> Option<u64> {
    let base = base.value() as u64;
    base.is_multiple_of(0x1_0000).then_some(base >> 16)
}

/// Note the room of a table `allocate` made (an older entry of the same address goes; a full list notes nothing).
fn rooms_note(base: crate::Address, bytes: usize) {
    rooms_forget(base);
    let Some(word) = rooms_word(base, bytes) else {
        return;
    };
    for entry in &ROOMS {
        if entry.compare_exchange(0, word, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            return;
        }
    }
}

/// The committed bytes noted for the table at `base`, if it is listed.
pub(crate) fn rooms_find(base: crate::Address) -> Option<usize> {
    let key = rooms_key(base)?;
    let word = ROOMS
        .iter()
        .map(|entry| entry.load(Ordering::Acquire))
        .find(|&word| word != 0 && word >> ROOM_PAGE_BITS == key)?;
    Some(((word & ((1u64 << ROOM_PAGE_BITS) - 1)) as usize) << 12)
}

/// Drop the entry of the table at `base` (it is being released or its address was handed out again).
fn rooms_forget(base: crate::Address) {
    let Some(key) = rooms_key(base) else {
        return;
    };
    for entry in &ROOMS {
        let word = entry.load(Ordering::Acquire);
        if word != 0 && word >> ROOM_PAGE_BITS == key {
            let _ = entry.compare_exchange(word, 0, Ordering::AcqRel, Ordering::Relaxed);
        }
    }
}
