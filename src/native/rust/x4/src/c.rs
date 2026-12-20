//! What a module's `c_api.rs` needs while the module's C twin and its C neighbours exist: the C types by their C
//! names, the conversions at the boundary, C structs and callbacks of the neighbours, and the `c_api!` macro that
//! tools/dev/rust_shell.py reads to write the module's C shell (docs/NATIVE-RUST.md, RESHAPE\PORT.md 3.2, 4.4.10).
#![allow(non_camel_case_types)]

use core::ffi::c_void;

pub use core::ffi::{c_char, c_double, c_float, c_int, c_long, c_uchar, c_uint, c_ulong, c_void as void};

use crate::address::Address;
use crate::generated::Component;
use crate::mem::Plain;
use crate::row::Row;
use crate::state::{CText, Flag};

/// C's `uintptr_t`, for the C view of a record field (`layouts`, `field: field as *mut uintptr_t`).
pub type uintptr_t = usize;

/// C's `x4_component` (a value handle: NULL is None).
pub type x4_component = Option<Component>;

/// C's `lua_State` (only ever behind a pointer).
#[repr(C)]
pub struct lua_State {
    _opaque: [u8; 0],
}

/// C's `SRWLOCK` (pointer-sized), for a neighbour's lock read through a mirror.
#[repr(C)]
pub struct SRWLOCK {
    _raw: usize,
}

/// C's `CRITICAL_SECTION` (40 bytes; only ever behind a pointer or as `x4::sync::Lock`'s C view).
#[repr(C, align(8))]
pub struct CRITICAL_SECTION {
    _opaque: [u8; 40],
}

/// C's `LARGE_INTEGER` (QueryPerformanceCounter's out-parameter): its QuadPart. A state field is a `Cell<i64>`,
/// shown to C as this type.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct LargeInteger(pub i64);

/// C's `volatile T` in a c_api type (`registry_observing: Volatile<c_long>`): for Rust the type itself; the shell
/// generator writes C's `volatile` and checks the C declaration has it (and only then).
pub type Volatile<T> = T;

/// A C `void *` that Rust only keeps and passes back (a callback's context, a sentinel like `(void *)1`): never
/// read through.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Opaque(*mut c_void);

// SAFETY: never dereferenced by Rust; it is a value C gave and takes back.
unsafe impl Sync for Opaque {}
// SAFETY: as above.
unsafe impl Send for Opaque {}

impl Opaque {
    /// C's NULL.
    pub const NULL: Self = Self(core::ptr::null_mut());

    /// A sentinel value (`(void *)1`).
    pub const fn of_value(value: usize) -> Self {
        Self(value as *mut c_void)
    }

    /// The pointer as a number (identity compares, a key).
    pub fn value(self) -> usize {
        self.0 as usize
    }

    /// C's `p == NULL`.
    pub fn is_null(self) -> bool {
        self.0.is_null()
    }
}

impl Default for Opaque {
    fn default() -> Self {
        Self::NULL
    }
}

/// A C struct of ours or of a C neighbour, handed over by pointer (a callback table, a neighbour's record): the
/// Rust mirror is `#[repr(C)]` with the same field order and types (listed in c_api `layouts`), its writable fields
/// cells. None for NULL. The reference lives for the call that received the pointer.
pub fn refer<'a, T>(pointer: *const T) -> Option<&'a T> {
    // SAFETY: C passes NULL or a valid, aligned T that lives for the call (the C prototype's contract); every
    // field C may change during the call is a cell in the mirror, so a shared reference is sound.
    unsafe { pointer.as_ref() }
}

/// A C array of our own records handed over by pointer and count (a table a C neighbour allocated, rows it
/// shares): empty for NULL or 0. The records are mirrors whose fields C may write are cells (`x4::cell_struct!`).
pub fn refer_slice<'a, T>(pointer: *const T, count: usize) -> &'a [T] {
    if pointer.is_null() || count == 0 {
        return &[];
    }
    // SAFETY: C passes `count` valid, aligned records that live for the call (or for good: a table never freed);
    // fields C may change are cells, so a shared slice is sound.
    unsafe { core::slice::from_raw_parts(pointer, count) }
}

pub use crate::ffi::{cstr, get, put, slice, slice_mut};

/// A C function that reads memory as read_local does (`int (*)(const void *source, void *dest, size_t bytes)`), as
/// C modules take one so their tests can pass their own: 1 read, 0 not.
#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
pub struct Reader(pub Option<extern "C" fn(*const c_void, *mut c_void, usize) -> c_int>);

impl Reader {
    /// The gate's own guarded read (read_local), as C passes it where a module takes a reader.
    pub const GATE: Reader = Reader(Some(gate_read));

    /// The value at `address`; None when the reader fails (or is NULL: C would fault, so this ends the process).
    pub fn read<T: Plain>(self, address: Address) -> Option<T> {
        let read = self.0.expect("reader callback");
        let mut value = core::mem::MaybeUninit::<T>::uninit();
        if read(address.as_c().cast_const().cast(), value.as_mut_ptr().cast(), size_of::<T>()) == 0 {
            return None;
        }
        // SAFETY: the reader wrote size_of::<T>() bytes (its contract on success); any bytes are a valid T (Plain).
        Some(unsafe { value.assume_init() })
    }

    /// The bytes at `address` into `buffer` (C's `reader(p, buffer, n)`): false when the reader fails.
    pub fn read_into(self, address: Address, buffer: &mut [u8]) -> bool {
        let read = self.0.expect("reader callback");
        read(address.as_c().cast_const().cast(), buffer.as_mut_ptr().cast(), buffer.len()) != 0
    }
}

/// C's `condition ? 1 : 0` for an int result.
#[inline(always)]
pub fn flag(condition: bool) -> c_int {
    c_int::from(condition)
}

/// C's `if (value)` of an int argument.
#[inline(always)]
pub fn is(value: c_int) -> bool {
    value != 0
}

/// A status function of C's shape (`int f(char *out, size_t capacity)` answering status_end) over a Rust one.
pub fn row(out: *mut c_char, capacity: usize, status: impl FnOnce(&mut Row<'_>)) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status(&mut row);
    row.end()
}

/// As `row`, for a C status function that answered status_end_or_negative.
pub fn row_or_negative(out: *mut c_char, capacity: usize, status: impl FnOnce(&mut Row<'_>)) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status(&mut row);
    row.end_or_negative()
}

/// As `row`, for a C status function that answered status_length (snprintf's count).
pub fn row_length(out: *mut c_char, capacity: usize, status: impl FnOnce(&mut Row<'_>)) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status(&mut row);
    row.length()
}

/// A part of C's shape that continues a row (status_continue on `out`), answering its length.
pub fn row_part(out: *mut c_char, capacity: usize, part: impl FnOnce(&mut Row<'_>)) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    part(&mut row);
    row.length()
}

/// Types that have C's layout `C` exactly (a newtype over it, or itself), so a state field of this type can be
/// shown to C as a `C`.
///
/// # Safety
/// Implement only for `#[repr(transparent)]` wrappers of `C` (or `C` itself) that accept every value C may store.
pub unsafe trait SameLayout<C> {}

// SAFETY: a type has its own layout.
unsafe impl<T> SameLayout<T> for T {}
// SAFETY: Address is a transparent usize, a pointer's size; any pointer value is a valid Address.
unsafe impl SameLayout<*mut u8> for Address {}
// SAFETY: as above.
unsafe impl SameLayout<*const u8> for Address {}
// SAFETY: as above.
unsafe impl SameLayout<*mut c_void> for Address {}
// SAFETY: as above (C's `const void *`).
unsafe impl SameLayout<*const c_void> for Address {}
// SAFETY: as above (C's `uint64_t *`: a word C reads through it; the Address only carries the value).
unsafe impl SameLayout<*mut u64> for Address {}
// SAFETY: as above (C's `CRITICAL_SECTION *`: a lock C enters through it; x4::sync::X4Lock::at takes the value).
unsafe impl SameLayout<*mut CRITICAL_SECTION> for Address {}
// SAFETY: as above (C's `unsigned char **`: a pointer cell C reads and writes through it).
unsafe impl SameLayout<*mut *mut u8> for Address {}
// SAFETY: as above (C's `void **`: a pointer cell or a table of pointers C reads through it).
unsafe impl SameLayout<*mut *mut c_void> for Address {}
// SAFETY: CText is a transparent C string pointer.
unsafe impl SameLayout<*const c_char> for CText {}
// SAFETY: Opaque is a transparent void pointer.
unsafe impl SameLayout<*mut c_void> for Opaque {}
// SAFETY: LargeInteger is a transparent i64 (C's LARGE_INTEGER is a union whose QuadPart covers it).
unsafe impl SameLayout<LargeInteger> for i64 {}
// SAFETY: an array of transparent pointer wrappers is the array of the pointers.
unsafe impl<const N: usize> SameLayout<[*const c_char; N]> for [CText; N] {}
// SAFETY: as above.
unsafe impl<const N: usize> SameLayout<[*mut u8; N]> for [Address; N] {}
// SAFETY: as above (C's `const void *name[N]`).
unsafe impl<const N: usize> SameLayout<[*const c_void; N]> for [Address; N] {}
// SAFETY: as above.
unsafe impl<const N: usize> SameLayout<[*mut c_void; N]> for [Opaque; N] {}
// SAFETY: a Component is a transparent NonNull pointer, so Option<Component> is the pointer with None as NULL.
unsafe impl SameLayout<*mut c_void> for Option<crate::generated::Component> {}
// SAFETY: as above, element by element.
unsafe impl<const N: usize> SameLayout<[*mut c_void; N]> for [Option<crate::generated::Component>; N] {}

/// A c_api constant's value as the 64 bits C's start check compares: an integer by value (C's int64_t cast), a
/// float by its bits (C's check copies the macro's double or float bits the same way), so 0.004 never equals 0.
pub trait ConstBits: Copy {
    /// The 64 bits C's check compares.
    fn c_bits(self) -> i64;
}

/// Integers: C's `(int64_t)` cast of the value.
macro_rules! const_bits_int {
    ($($t:ty),*) => { $(
        impl ConstBits for $t {
            #[allow(clippy::cast_lossless, clippy::cast_possible_wrap)]
            fn c_bits(self) -> i64 {
                self as i64
            }
        }
    )* };
}
const_bits_int!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl ConstBits for f64 {
    /// The double's 64 bits.
    fn c_bits(self) -> i64 {
        i64::from_ne_bytes(self.to_bits().to_ne_bytes())
    }
}

impl ConstBits for f32 {
    /// The float's 32 bits, zero-extended.
    fn c_bits(self) -> i64 {
        i64::from(self.to_bits())
    }
}

/// The value c_api's `constants` getter answers (ConstBits).
pub fn const_bits<T: ConstBits>(value: T) -> i64 {
    value.c_bits()
}

// SAFETY: a needs list is its array of `&'static Function` (transparent) = C's `const x4_function *const [N]`; C's
// type is const, so C only reads it through this pointer.
unsafe impl<const N: usize> CField<crate::module::Needs<N>> for crate::module::Needs<N> {
    fn c_pointer(&self) -> *mut crate::module::Needs<N> {
        core::ptr::from_ref(self).cast_mut()
    }
}

/// A state field C reads and writes as a `C` (the getter c_api's `state` section exports).
///
/// # Safety
/// `c_pointer` must give the field's own storage, of C's layout `C`.
pub unsafe trait CField<C> {
    /// The field's address, as C sees it.
    fn c_pointer(&self) -> *mut C;
}

// SAFETY: a Cell is its T (transparent); T has C's layout (SameLayout).
unsafe impl<C, T: Copy + SameLayout<C>> CField<C> for crate::global::Cell<T> {
    fn c_pointer(&self) -> *mut C {
        self.as_ptr().cast()
    }
}
// SAFETY: a Global is its T at offset 0.
unsafe impl<C, T: Copy + SameLayout<C>> CField<C> for crate::global::Global<T> {
    fn c_pointer(&self) -> *mut C {
        self.as_ptr().cast()
    }
}
// SAFETY: a hub's one field starts at offset zero. It supplies the same C pointer as the unwrapped cell.
unsafe impl<C, T: IsCell + CField<C>> CField<C> for crate::global::Table<T> {
    fn c_pointer(&self) -> *mut C {
        self.0.c_pointer()
    }
}
// SAFETY: a Flag is a transparent C int.
unsafe impl CField<c_int> for Flag {
    fn c_pointer(&self) -> *mut c_int {
        self.as_ptr()
    }
}
// SAFETY: an AtomicI32 has an i32's layout (C's `volatile LONG` is a 32-bit long on Windows).
#[cfg(windows)]
unsafe impl CField<c_long> for core::sync::atomic::AtomicI32 {
    fn c_pointer(&self) -> *mut c_long {
        self.as_ptr()
    }
}
// SAFETY: an AtomicI32 has an i32's layout (Linux `LONG` is `int32_t`).
#[cfg(not(windows))]
unsafe impl CField<i32> for core::sync::atomic::AtomicI32 {
    fn c_pointer(&self) -> *mut i32 {
        self.as_ptr()
    }
}
// SAFETY: an AtomicI64 has an i64's layout (C's `volatile LONG64`).
unsafe impl CField<i64> for core::sync::atomic::AtomicI64 {
    fn c_pointer(&self) -> *mut i64 {
        self.as_ptr()
    }
}
// SAFETY: an AtomicU64 has a u64's layout.
unsafe impl CField<u64> for core::sync::atomic::AtomicU64 {
    fn c_pointer(&self) -> *mut u64 {
        self.as_ptr()
    }
}
// SAFETY: an AtomicU32 has a u32's layout.
unsafe impl CField<u32> for core::sync::atomic::AtomicU32 {
    fn c_pointer(&self) -> *mut u32 {
        self.as_ptr()
    }
}
// SAFETY: an array of atomics has the layout of the array of their integers (C's `volatile LONG64 counts[N]`).
unsafe impl<const N: usize> CField<[i64; N]> for [core::sync::atomic::AtomicI64; N] {
    fn c_pointer(&self) -> *mut [i64; N] {
        self.as_ptr().cast_mut().cast()
    }
}
// SAFETY: as above.
unsafe impl<const N: usize> CField<[u64; N]> for [core::sync::atomic::AtomicU64; N] {
    fn c_pointer(&self) -> *mut [u64; N] {
        self.as_ptr().cast_mut().cast()
    }
}
// SAFETY: as above (C's `volatile LONG counts[N]`: a 32-bit long).
#[cfg(windows)]
unsafe impl<const N: usize> CField<[c_long; N]> for [core::sync::atomic::AtomicI32; N] {
    fn c_pointer(&self) -> *mut [c_long; N] {
        self.as_ptr().cast_mut().cast()
    }
}
// SAFETY: as above (Linux `LONG` is `int32_t`).
#[cfg(not(windows))]
unsafe impl<const N: usize> CField<[i32; N]> for [core::sync::atomic::AtomicI32; N] {
    fn c_pointer(&self) -> *mut [i32; N] {
        self.as_ptr().cast_mut().cast()
    }
}
// SAFETY: as above.
unsafe impl<const N: usize> CField<[u32; N]> for [core::sync::atomic::AtomicU32; N] {
    fn c_pointer(&self) -> *mut [u32; N] {
        self.as_ptr().cast_mut().cast()
    }
}
// SAFETY: our SrwLock is an SRWLOCK at offset 0.
unsafe impl CField<SRWLOCK> for crate::sync::SrwLock {
    fn c_pointer(&self) -> *mut SRWLOCK {
        self.as_ptr().cast()
    }
}

/// A state field's type that C may write while Rust holds a shared reference: a cell, a flag, an atomic, or an
/// array of them.
///
/// # Safety
/// Implement only for types whose every byte is inside an UnsafeCell.
pub unsafe trait IsCell {}
// SAFETY: a Cell is an UnsafeCell.
unsafe impl<T> IsCell for crate::global::Cell<T> {}
// SAFETY: a Flag is a Cell.
unsafe impl IsCell for Flag {}
// SAFETY: atomics are UnsafeCells.
unsafe impl IsCell for core::sync::atomic::AtomicI32 {}
// SAFETY: as above.
unsafe impl IsCell for core::sync::atomic::AtomicI64 {}
// SAFETY: as above.
unsafe impl IsCell for core::sync::atomic::AtomicU32 {}
// SAFETY: as above.
unsafe impl IsCell for core::sync::atomic::AtomicU64 {}
// SAFETY: as above.
unsafe impl IsCell for core::sync::atomic::AtomicU8 {}
// SAFETY: an array of cells is cells.
unsafe impl<T: IsCell, const N: usize> IsCell for [T; N] {}

/// A `#[repr(C)]` struct whose every field is a cell (rows two threads write field by field, as C does), so C may
/// write it through a state getter: `x4::cell_struct!(Marks { tick, at });` (the macro checks every field).
///
/// # Safety
/// Implemented only by `cell_struct!`, which proves each listed field `IsCell`.
pub unsafe trait CellStruct {}
// SAFETY: a cell struct's fields are all cells.
unsafe impl<T: CellStruct> IsCell for T {}

/// Declare a `#[repr(C)]` struct of cells a `CellStruct` (every field must be listed and be a cell).
#[macro_export]
macro_rules! cell_struct {
    ($name:ident { $( $field:ident ),* $(,)? }) => {
        const _: () = {
            #[allow(dead_code)]
            fn every_field_is_a_cell(value: &$name) {
                fn cell<T: $crate::c::IsCell>(_: &T) {}
                let $name { $( $field ),* } = value;
                $( cell($field); )*
            }
        };
        // SAFETY: every field is listed (the destructuring above names them all) and is a cell (checked above).
        unsafe impl $crate::c::CellStruct for $name {}
    };
}

// SAFETY: every byte of a cell struct is inside a cell, so C may write it while Rust holds &T.
unsafe impl<T: CellStruct> CField<T> for T {
    fn c_pointer(&self) -> *mut T {
        (self as *const T).cast_mut()
    }
}
// SAFETY: as above, for an array of cell structs.
unsafe impl<T: CellStruct, const N: usize> CField<[T; N]> for [T; N] {
    fn c_pointer(&self) -> *mut [T; N] {
        (self as *const [T; N]).cast_mut()
    }
}

/// The address C sees of a state field (c_api! state getters).
#[inline(always)]
pub fn field_pointer<C, F: CField<C>>(field: &F) -> *mut C {
    field.c_pointer()
}

/// Compiles only for a type C may write while Rust reads it (`x4::hub!` statics).
pub const fn assert_cell<T: IsCell>() {}

/// A hub variable: a static C code reads in hot paths under its C name, with no getter call (the shell declares it
/// `extern`; c_api's `hubs` section checks its C type). Every byte visible to C must be a cell.
/// Clang can use aligned vector stores for a global array even when its elements need less alignment.
/// Keep the payload at offset zero and apply the alignment to the whole static to preserve array stride.
/// ```ignore
/// x4::hub! {
///     /// The runtime ID of each actor slot (0: empty); bound by the registry, read by the per-ship hooks.
///     pub static ACTOR_IDS: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64] => "actor_ids";
/// }
/// ```
#[macro_export]
macro_rules! hub {
    ($(#[$doc:meta])* $vis:vis static $name:ident : $ty:ty = $init:expr => $c_name:literal ;) => {
        $(#[$doc])*
        #[unsafe(export_name = $c_name)]
        $vis static $name: $crate::global::Table<$ty> = $crate::global::Table($init);
        const _: () = {
            $crate::c::assert_cell::<$ty>();
            assert!(::core::mem::align_of_val(&$name) >= 16);
        };
    };
}

/// One c_api function: exported as `<prefix>_<name>`; with `#[return_address]`, the export is an entry that hands
/// the function X4's return address as its last argument (`x4::return_address_hook!`).
#[macro_export]
#[doc(hidden)]
macro_rules! c_api_function {
    ([return_address] $prefix:ident $function:ident ( $( $arg:ident : $arg_type:ty ),* ) $( -> $result:ty )?
     = $body:expr) => {
        #[doc = concat!("C's `", stringify!($function), "` behind its return-address entry (return_address).")]
        #[allow(clippy::too_many_arguments)]
        pub extern "C" fn $function( $( $arg : $arg_type ),* ) $( -> $result )? {
            $body
        }
        $crate::return_address_hook!(@c_api $prefix, $function, [$( $arg )*]);
    };
    ([$( $marker:ident )?] $prefix:ident $function:ident ( $( $arg:ident : $arg_type:ty ),* ) $( -> $result:ty )?
     = $body:expr) => {
        $( #[doc = concat!("(", stringify!($marker), ")")] )?
        #[doc = concat!("C's `", stringify!($function), "`.")]
        #[unsafe(export_name = concat!(stringify!($prefix), "_", stringify!($function)))]
        pub extern "C" fn $function( $( $arg : $arg_type ),* ) $( -> $result )? {
            $body
        }
    };
}

/// The module's C interface while its C twin exists; tools/dev/rust_shell.py writes the C shell from the same text.
/// Sections in this order, each optional:
/// ```ignore
/// x4::c_api! {
///     module "diagnostics/census/attention_census" prefix x4acen;
///     state { acen_every: u32 = STATE.every_ticks; }
///     hubs { actor_ids: [u64; 64] = ACTOR_IDS; }
///     functions {
///         fn acen_arm(every: f64) -> c_int = flag(arm::arm(every));
///         fn acen_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status::status);
///         #[hook] fn acen_attention(object: Opaque) -> c_int = attention::compute(object);
///     }
///     lua { lua_attention_census = lua::attention_census; }
///     imports { fn world_key(runtime: u64, class: &mut u32) -> u64 = "world_identity_key(runtime, class)"; }
///     constants { ACEN_LEVELS = LEVELS; #[c_define] ACEN_ROOM = ROOM; }
///     layouts { struct acen_sector = SectorCount { runtime: runtime }; type hit_staged = Staged { tick: tick }; }
///     c_includes { "diagnostics/census/attention_census/sites.h"; }
///     opaque { type pslot_slot = PslotSlot; }
/// }
/// ```
/// `constants { #[c_define] NAME = VALUE; }`: rust_shell.py also writes `#define NAME <value>` into the module's
/// shell, for C neighbours and tests that read the name once the module's C is gone (`#[c_define = "<C text>"]` when
/// the tool cannot read the value from the Rust expression); the macro itself treats it as a plain constant.
/// `strings` follows `constants` and takes the same marker for static C strings, compared by content.
/// In `state` and `hubs`, `#[c_typedef = "visit_fn"]` names a nullable callback's C type. In `layouts`,
/// `#[c_typedef]` asks for the named record's C definition from its Rust fields. Both keep the usual ABI
/// checks. A field of such a record that Rust keeps as an address (`usize`) may give its C view, a pointer or
/// `uintptr_t` of the same size: `pose: pose as *const c_uchar`. A callback field may name its C typedef:
/// `#[c_typedef = "ctor_fn"] ctor: ctor` (the macro ignores the marker).
/// `c_vars { stats_active: c_long = "stats.active"; }`: a C-owned variable Rust reads and writes in place
/// (`c_api::stats_active.get()`), without a call per access; the generator checks the type against C's. A C
/// `_Thread_local` is marked `#[thread] depth: c_uint = "actor_all_agent_depth";` (the generator refuses a
/// thread-local without the mark and the mark on a plain static). A thread-local the MODULE owns (any plain size: a
/// record, an array of records) is marked `#[thread_own] records: [Record; 19] = "fnot_records";`: its C module
/// defines it while selected, the generated shell (`static _Thread_local`, zero on every thread) while the Rust is,
/// so C's tests and neighbours read the same name in place either way.
/// `hubs`: statics made with `x4::hub!` under the C name (C reads them without a getter call); `#[hook]`: a
/// function X4 calls through a patch, so the C name is the Rust export itself (`(void *)name` is its address);
/// `#[return_address] fn name(a: A, .., ret: Address) -> R`: a hook as `#[hook]` (up to ten X4 arguments)
/// whose export is an entry handing the function X4's return address as `ret` (C's `__builtin_return_address(0)`);
/// C's prototype is the one without `ret`; `#[early]`: a function C calls before the module's shell (the
/// generator also puts its wrapper's prototype into the module's rust_early.h);
/// `c_includes`: C headers the shell includes at its end, in order.
/// `opaque { type pslot_slot = PslotSlot; }`: a neighbour's C record the module only passes by pointer (a c_api
/// function's or an import's `*const PslotSlot` is C's `const pslot_slot *`, so C's exact prototype is kept); the
/// macro declares `PslotSlot` as a type without layout or value (no mirror of C's fields). `struct tag = Name` for
/// a struct tag.
#[macro_export]
macro_rules! c_api {
    (
        module $path:literal prefix $prefix:ident;
        $( state { $( $( #[$state_marker:meta] )? $state:ident : $state_type:ty = $place:expr ; )* } )?
        $( hubs { $( $( #[$hub_marker:meta] )? $hub:ident : $hub_type:ty = $hub_place:path ; )* } )?
        $( functions { $( $( #[$marker:ident] )? fn $function:ident ( $( $arg:ident : $arg_type:ty ),* $(,)? ) $( -> $result:ty )? = $body:expr ; )* } )?
        $( lua { $( $method:ident = $method_path:path ; )* } )?
        $( imports { $( fn $import:ident ( $( $import_arg:ident : $import_type:ty ),* $(,)? ) $( -> $import_result:ty )? = $import_c:literal ; )* } )?
        $( c_vars { $( $( #[$c_var_marker:ident] )? $c_var:ident : $c_var_type:ty = $c_var_c:literal ; )* } )?
        $( constants { $( $( #[$constant_marker:meta] )? $constant:ident = $constant_value:expr ; )* } )?
        $( strings { $( $( #[$string_marker:meta] )? $string:ident = $string_value:expr ; )* } )?
        $( layouts { $(
            $( #[$layout_marker:meta] )? $c_kind:ident $c_struct:ident = $layout_type:ty {
                $( $( #[$field_marker:meta] )? $c_field:ident : $rust_field:ident $( as $c_view:ty )? ),* $(,)?
            } ;
        )* } )?
        $( c_includes { $( $c_include:literal ; )* } )?
        $( opaque { $( $opaque_kind:ident $opaque_c:ident = $opaque:ident ; )* } )?
    ) => {
        $( $(
            #[doc = concat!("C's `", stringify!($opaque_c), "` (a neighbour's record), by pointer only.")]
            #[repr(C)]
            pub struct $opaque {
                _no_value: [u8; 0],
                _not_send: ::core::marker::PhantomData<*mut u8>,
            }
        )* )?

        /// The module's state as C sees it: one getter of each field's address per C name.
        #[allow(non_snake_case, dead_code)]
        pub mod c_state {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                #[doc = concat!("The address of C's `", stringify!($state), "`.")]
                #[unsafe(export_name = concat!(stringify!($prefix), "_state_", stringify!($state)))]
                pub extern "C" fn $state() -> *mut $state_type {
                    $crate::c::field_pointer::<$state_type, _>(&$place)
                }
            )* )?
        }

        /// The hub statics C declares `extern` under their C names: each has the C type (checked here).
        #[allow(non_snake_case, dead_code)]
        pub mod c_hubs {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                #[doc = concat!("C's `", stringify!($hub), "` (a hub static): its address as C's type.")]
                pub fn $hub() -> *mut $hub_type {
                    $crate::c::field_pointer::<$hub_type, _>(&$hub_place)
                }
            )* )?
        }

        /// The module's functions under their C prototypes.
        #[allow(non_snake_case, dead_code, clippy::too_many_arguments, clippy::unused_unit)]
        pub mod c_functions {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                $crate::c_api_function!(
                    [$( $marker )?] $prefix $function ( $( $arg : $arg_type ),* ) $( -> $result )? = $body
                );
            )* )?
        }

        /// The module's Lua methods (gate.*) under their C names.
        #[allow(non_snake_case, dead_code)]
        pub mod c_lua {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                #[doc = concat!("C's Lua method `", stringify!($method), "`.")]
                #[unsafe(export_name = concat!(stringify!($prefix), "_", stringify!($method)))]
                pub extern "C" fn $method(state: *mut $crate::c::lua_State) -> $crate::c::c_int {
                    let mut lua = $crate::lua::Lua::from_c(state.cast());
                    $method_path(&mut lua)
                }
            )* )?
        }

        // What this module asks of C code: each a C expression in tools/dev/rust_shell.py's x4/rust_imports.h.
        $( $(
            #[cfg(not(test))]
            unsafe extern "C" {
                #[doc = concat!("C: `", $import_c, "`.")]
                #[link_name = concat!(stringify!($prefix), "_c_", stringify!($import))]
                pub safe fn $import( $( $import_arg : $import_type ),* ) $( -> $import_result )?;
            }
            // A #[test] binary links without C: the import is a stand-in that panics with its C name; it is
            // extern "C" since modules keep imports as extern "C" fn pointers (the panic ends the test binary).
            #[cfg(test)]
            #[doc = concat!("C: `", $import_c, "` (unit tests: a stand-in that panics with the C name).")]
            #[allow(clippy::too_many_arguments)]
            pub extern "C" fn $import( $( _ : $import_type ),* ) $( -> $import_result )? {
                ::core::panic!(concat!(
                    "C import ", stringify!($prefix), "_c_", stringify!($import), " called in a unit test"
                ))
            }
        )* )?

        // C-owned variables read and written in place (x4::c::CVar, x4::c::CThreadVar): asked of C once.
        $( $(
            $crate::c_var! { $( #[$c_var_marker] )? $prefix $c_var : $c_var_type = $c_var_c }
        )* )?

        /// Values the C side also defines: compared at the test program's start.
        #[allow(non_snake_case, dead_code)]
        pub mod c_constants {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                // One module per constant: the exported function is not named like the constant, so a Rust const
                // that shares the C name is the value read here, not the function itself (FAQ S30).
                #[doc = concat!("Rust's value of C's `", stringify!($constant), "`.")]
                pub mod $constant {
                    #[allow(unused_imports)]
                    use super::super::*;
                    #[doc = concat!("Rust's value of C's `", stringify!($constant), "`, as C's test program reads it.")]
                    #[unsafe(export_name = concat!(stringify!($prefix), "_const_", stringify!($constant)))]
                    pub extern "C" fn c_value() -> i64 {
                        $crate::c::const_bits($constant_value)
                    }
                }
            )* )?
        }

        /// Static C strings checked by content in the test program.
        #[allow(non_snake_case, dead_code)]
        pub mod c_strings {
            $( $(
                #[doc = concat!("The bytes of C's `", stringify!($string), "` including its terminator.")]
                pub mod $string {
                    #[allow(unused_imports)]
                    use super::super::*;
                    /// The backing string outlives every C caller.
                    #[unsafe(export_name = concat!(stringify!($prefix), "_string_", stringify!($string)))]
                    pub extern "C" fn c_value() -> *const ::core::ffi::c_char {
                        let text: &'static ::core::ffi::CStr = $string_value;
                        text.as_ptr()
                    }
                }
            )* )?
        }

        /// C structs mirrored in Rust: size and field offsets, compared with C's at the test program's start.
        #[allow(non_snake_case, dead_code)]
        pub mod c_layouts {
            #[allow(unused_imports)]
            use super::*;
            $( $(
                #[doc = concat!("Size and field offsets of the mirror of C's `struct ", stringify!($c_struct), "`.")]
                #[unsafe(export_name = concat!(stringify!($prefix), "_layout_", stringify!($c_struct)))]
                pub extern "C" fn $c_struct(index: u32) -> u64 {
                    let values: &[u64] = &[
                        size_of::<$layout_type>() as u64,
                        $( ::core::mem::offset_of!($layout_type, $rust_field) as u64 ),*
                    ];
                    if (index as usize) < values.len() { values[index as usize] } else { u64::MAX }
                }
                // a field's C view is an address of the field's size
                $( $( const _: () = assert!(size_of::<$c_view>() == size_of::<usize>()); )? )*
            )* )?
        }

        /// The C twin's path (tools/dev/rust_shell.py checks it against modules.txt).
        #[allow(dead_code)]
        pub const C_TWIN: &str = $path;

        /// The C headers the shell includes at its end (tools/dev/rust_shell.py writes them).
        #[allow(dead_code)]
        pub const C_INCLUDES: &[&str] = &[ $( $( $c_include ),* )? ];
    };
}

/// One `c_vars` entry of `c_api!`: a C static (`CVar`) or, marked `#[thread]`, a C `_Thread_local` (`CThreadVar`).
#[doc(hidden)]
#[macro_export]
macro_rules! c_var {
    (#[thread_own] $prefix:ident $c_var:ident : $c_var_type:ty = $c_var_c:literal) => {
        $crate::c_var! { #[thread] $prefix $c_var : $c_var_type = $c_var_c }
    };
    (#[thread] $prefix:ident $c_var:ident : $c_var_type:ty = $c_var_c:literal) => {
        #[allow(non_upper_case_globals)]
        #[doc = concat!("C's `", $c_var_c, "` (a thread-local), read and written in place on the calling thread.")]
        pub static $c_var: $crate::c::CThreadVar<$c_var_type> = {
            #[cfg(not(test))]
            unsafe extern "C" {
                #[link_name = concat!(stringify!($prefix), "_c_", stringify!($c_var), "_at")]
                safe fn locate() -> usize;
            }
            /// Unit tests link without C: a C variable read in a test ends it with the C name.
            #[cfg(test)]
            extern "C" fn locate() -> usize {
                ::core::panic!(concat!(
                    "C variable ", stringify!($prefix), "_c_", stringify!($c_var), " read in a unit test"
                ))
            }
            $crate::c::CThreadVar::new(locate)
        };
    };
    ($prefix:ident $c_var:ident : $c_var_type:ty = $c_var_c:literal) => {
        #[allow(non_upper_case_globals)]
        #[doc = concat!("C's `", $c_var_c, "`, read and written in place.")]
        pub static $c_var: $crate::c::CVar<$c_var_type> = {
            #[cfg(not(test))]
            unsafe extern "C" {
                #[link_name = concat!(stringify!($prefix), "_c_", stringify!($c_var), "_at")]
                safe fn locate() -> *mut $c_var_type;
            }
            /// Unit tests link without C: a C variable read in a test ends it with the C name.
            #[cfg(test)]
            extern "C" fn locate() -> *mut $c_var_type {
                ::core::panic!(concat!(
                    "C variable ", stringify!($prefix), "_c_", stringify!($c_var), " read in a unit test"
                ))
            }
            $crate::c::CVar::new(locate)
        };
    };
}

/// A C `_Thread_local` variable that Rust reads and writes in place on the calling thread, as C's code does: at its
/// offset in the gate's static TLS block of the thread (`gs:[0x58][_tls_index] + offset`, C's own access). The
/// offset is asked of C once (`locate`, a function the generated C shell defines) and kept.
pub struct CThreadVar<T: Plain> {
    offset: core::sync::atomic::AtomicUsize,
    locate: extern "C" fn() -> usize,
    kind: core::marker::PhantomData<T>,
}

impl<T: Plain> CThreadVar<T> {
    /// A thread-local whose offset in the static TLS block `locate` gives.
    pub const fn new(locate: extern "C" fn() -> usize) -> Self {
        Self {
            offset: core::sync::atomic::AtomicUsize::new(usize::MAX),
            locate,
            kind: core::marker::PhantomData,
        }
    }

    /// The calling thread's copy of the variable.
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut T {
        let offset = self.offset.load(core::sync::atomic::Ordering::Relaxed);
        let offset = if offset == usize::MAX { self.locate_now() } else { offset };
        crate::tls::static_block().offset(offset).as_c().cast::<T>()
    }

    /// The first use: C gives the offset (the same for every thread, so a race only repeats the store).
    #[cold]
    #[inline(never)]
    fn locate_now(&self) -> usize {
        let offset = (self.locate)();
        self.offset.store(offset, core::sync::atomic::Ordering::Relaxed);
        offset
    }

    /// C's `x` on this thread (a plain load, as C's code reads it).
    #[inline(always)]
    pub fn get(&self) -> T {
        // SAFETY: this thread's copy of a C thread-local of type T (the shell's _Static_assert checks the type); the
        // block lives while the thread runs; any bytes are a valid T (Plain).
        unsafe { self.as_ptr().read_volatile() }
    }

    /// C's `x = value` on this thread (a plain store, as C's code writes it).
    #[inline(always)]
    pub fn set(&self, value: T) {
        // SAFETY: as get.
        unsafe { self.as_ptr().write_volatile(value) }
    }
}

impl<T: Plain> CThreadVar<T> {
    /// C's `x` changed in place on this thread: a copy given to `change`, then stored back (one thread's own copy:
    /// nothing else writes it meanwhile unless `change` itself calls code that does).
    #[inline]
    pub fn modify<R>(&self, change: impl FnOnce(&mut T) -> R) -> R {
        let mut value = self.get();
        let result = change(&mut value);
        self.set(value);
        result
    }
}

impl<T: Plain, const N: usize> CThreadVar<[T; N]> {
    /// C's `x[i]` on this thread (one element read in place, not the whole array); None past the end.
    #[inline(always)]
    pub fn at(&self, i: usize) -> Option<T> {
        // SAFETY: element i < N of this thread's copy of a C `T x[N]`; any bytes are a valid T (Plain).
        (i < N).then(|| unsafe { self.as_ptr().cast::<T>().add(i).read_volatile() })
    }

    /// C's `x[i] = value` on this thread (one element written in place); false (nothing written) past the end.
    #[inline(always)]
    pub fn set_at(&self, i: usize, value: T) -> bool {
        if i >= N {
            return false;
        }
        // SAFETY: as at.
        unsafe { self.as_ptr().cast::<T>().add(i).write_volatile(value) };
        true
    }
}

// SAFETY: the cell holds an offset only (an atomic); every access is to the calling thread's own copy.
unsafe impl<T: Plain> Sync for CThreadVar<T> {}

/// A C-owned variable (a C static, a struct field of one) that Rust reads and writes in place, as C's own code
/// does: plain volatile loads and stores at its address. The address is asked of C once (`locate`, a function the
/// generated C shell defines) and kept; every later access is inline. Made by c_api's `c_vars` section.
pub struct CVar<T> {
    at: core::sync::atomic::AtomicPtr<T>,
    locate: extern "C" fn() -> *mut T,
}

impl<T> CVar<T> {
    /// A variable whose address `locate` gives.
    pub const fn new(locate: extern "C" fn() -> *mut T) -> Self {
        Self { at: core::sync::atomic::AtomicPtr::new(core::ptr::null_mut()), locate }
    }

    /// The variable's address (asked of C on the first use).
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut T {
        let at = self.at.load(core::sync::atomic::Ordering::Relaxed);
        if at.is_null() { self.locate_now() } else { at }
    }

    /// The first use: C gives the address (the same value for every thread, so a race only repeats the store).
    #[cold]
    #[inline(never)]
    fn locate_now(&self) -> *mut T {
        let at = (self.locate)();
        assert!(!at.is_null(), "a C variable without an address");
        self.at.store(at, core::sync::atomic::Ordering::Relaxed);
        at
    }
}

impl<T: Plain> CVar<T> {
    /// C's `x` (a plain load, as C's code reads it).
    #[inline(always)]
    pub fn get(&self) -> T {
        // SAFETY: the address of a C static of type T (the shell's _Static_assert checks the type), live for the
        // process; any bytes are a valid T (Plain).
        unsafe { self.as_ptr().read_volatile() }
    }

    /// C's `x = value` (a plain store, as C's code writes it).
    #[inline(always)]
    pub fn set(&self, value: T) {
        // SAFETY: as get.
        unsafe { self.as_ptr().write_volatile(value) }
    }
}

// SAFETY: the cell holds an address only (an atomic); the variable's accesses are C's own plain ones.
unsafe impl<T> Sync for CVar<T> {}

/// A value C hands over by pointer (`uint64_t *word`: X4's per-thread random word, or a test's local), read and
/// written with plain volatile loads and stores as the C does through it. Lives for the call that received it.
#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
pub struct Word<T: Plain>(core::ptr::NonNull<T>);

impl<T: Plain> Word<T> {
    /// The word C pointed at; None for NULL.
    pub fn from_c(pointer: *mut T) -> Option<Self> {
        core::ptr::NonNull::new(pointer).map(Self)
    }

    /// The word at an X4 address (X4's own per-thread word: x4::tls::random_word_address()).
    pub fn at(address: Address) -> Option<Self> {
        core::ptr::NonNull::new(address.as_c().cast::<T>()).map(Self)
    }

    /// C's `*word`.
    #[inline(always)]
    pub fn get(self) -> T {
        // SAFETY: C's contract: a live, aligned T for the call (the same plain load C makes).
        unsafe { self.0.as_ptr().read_volatile() }
    }

    /// C's `*word = value`.
    #[inline(always)]
    pub fn set(self, value: T) {
        // SAFETY: as get; the same plain store C makes.
        unsafe { self.0.as_ptr().write_volatile(value) }
    }

    /// The pointer C sees.
    pub fn as_ptr(self) -> *mut T {
        self.0.as_ptr()
    }
}

/// A C string C hands over, read at most `max` bytes far (C's bounded copy loop, strnlen): the bytes before the
/// first 0 or the first `max`; None for NULL. Plain byte loads, as the C loop makes them.
pub fn cstr_bounded<'a>(at: *const c_char, max: usize) -> Option<&'a [u8]> {
    if at.is_null() {
        return None;
    }
    let mut length = 0;
    // SAFETY: C's contract for this pointer: readable up to its 0 or `max` bytes, which is how far the C loop reads.
    while length < max && unsafe { at.add(length).read_volatile() } != 0 {
        length += 1;
    }
    // SAFETY: the `length` bytes just read, live for the call.
    Some(unsafe { core::slice::from_raw_parts(at.cast::<u8>(), length) })
}

/// read_local through the bridge, with C's reader signature (Reader::GATE).
extern "C" fn gate_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int {
    // SAFETY: the C gate's guarded read writes at most `bytes` bytes into `dest`, the reader's contract.
    unsafe { crate::bridge::x4c_read(source, dest, bytes) }
}
