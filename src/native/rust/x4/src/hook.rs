//! Hooks: X4's code calling ours. A hook is a plain `extern "C" fn` of the module, with the C prototype of the call
//! X4 makes; a patch site is aimed at it (`x4::patch`), so X4's own instruction calls it with X4's registers.
//!
//! `Code` is the address X4's code reaches: a hook function, a stub on a page of ours (`patch::Stub`), a slot of
//! the gate's thunk page (`thunk::Slot`). A module never sees the number: it names a function and gets a `Code`.
//! The function's type is the X4 call's signature, written once as a named type at the place the site is aimed:
//! ```ignore
//! /// What X4's ConnectTo passes to SetAttention: the object and its level.
//! type SetAttention = extern "C" fn(Option<Component>, CInt);
//!
//! pub extern "C" fn connect_attention(object: Option<Component>, level: CInt) { ... }
//!
//! sites.connect_call.aim_call(
//!     &component::site::CONNECT_TO_SET_ATTENTION_CALL,
//!     OWNER,
//!     Some(Code::of::<SetAttention>(connect_attention)),
//! );
//! ```
//! The compiler refuses a hook of another signature, and a Rust-ABI function (X4 calls with the C ABI). Writing
//! `Code::of(connect_attention as extern "C" fn(_, _))` also works; a bare `Code::of(connect_attention)` does
//! not compile (Rust turns a function into a pointer only where the pointer's type is spelled out).
//! Rules: a hook never unwinds (the library aborts on panic) and never relies on Drop; what C's hook did with its
//! arguments, the Rust hook does in the same order. A register-level site in the middle of X4's code uses a
//! thunk instead (`x4::register_thunk!`), whose name is `Code::of::<unsafe extern "C" fn()>(name)`.
use core::ffi::c_void;
use core::ptr::NonNull;

/// An address of our code that X4's code reaches (a patched call or jump, a pointer X4 calls through).
/// Pointer-sized: `Option<Code>` is C's `void *` (null: no code yet).
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Code(NonNull<c_void>);

impl Code {
    /// The code of a hook function. `F` is the X4 call's signature (an `extern "C" fn` type); see the module doc.
    #[inline]
    pub fn of<F: Target>(function: F) -> Code {
        Code(function.code())
    }

    /// Code at an address C hands over: a C function the C tests compare with, a stub's start (c_api.rs and
    /// the core only). None for null.
    #[inline]
    pub fn from_c(address: *const c_void) -> Option<Code> {
        NonNull::new(address.cast_mut()).map(Code)
    }

    /// Code at an address the core knows is code of ours (a stub page's start, a thunk slot).
    #[inline]
    pub(crate) const fn at(address: NonNull<c_void>) -> Code {
        Code(address)
    }

    /// The address as C sees it (`void *`): c_api.rs and the core only.
    #[inline]
    pub const fn as_c(self) -> *const c_void {
        self.0.as_ptr().cast_const()
    }

    /// The code's address (a site's rel32 target, the jump a near-page session writes).
    #[inline]
    pub fn address(self) -> crate::Address {
        crate::Address::new(self.0.as_ptr() as usize)
    }

    /// The address as a byte pointer (the core's rel32 arithmetic).
    #[inline]
    pub(crate) const fn as_bytes(self) -> *const u8 {
        self.0.as_ptr().cast_const().cast()
    }

    /// The code `bytes` further on (a stub or slot part inside our own page).
    #[inline]
    pub(crate) fn offset(self, bytes: usize) -> Code {
        // SAFETY: the address of our own code plus an offset inside the same page is never null.
        Code(unsafe { NonNull::new_unchecked(self.0.as_ptr().cast::<u8>().wrapping_add(bytes).cast()) })
    }
}

mod sealed {
    pub trait Sealed {}
}

/// A function X4's code can call: an `extern "C" fn` (or `unsafe extern "C" fn`) pointer type of up to 18
/// arguments, or 21. Sealed: only those types.
pub trait Target: Copy + sealed::Sealed {
    /// The function's address (a function pointer is never null).
    #[doc(hidden)]
    fn code(self) -> NonNull<c_void>;

    /// The function at `code`, as this type.
    ///
    /// # Safety
    /// The code at that address must be a function of exactly this C signature (a pinned X4 function, a
    /// trampoline of one, or one of ours).
    #[doc(hidden)]
    unsafe fn at(code: Code) -> Self;
}

macro_rules! targets {
    ($($argument:ident),*) => {
        impl<R, $($argument),*> sealed::Sealed for extern "C" fn($($argument),*) -> R {}
        impl<R, $($argument),*> Target for extern "C" fn($($argument),*) -> R {
            #[inline]
            fn code(self) -> NonNull<c_void> {
                // SAFETY: a function pointer is never null.
                unsafe { NonNull::new_unchecked(self as *mut c_void) }
            }

            #[inline]
            unsafe fn at(code: Code) -> Self {
                // SAFETY: the caller's contract: a function of this signature lives there; both are one pointer.
                unsafe { core::mem::transmute::<*const c_void, Self>(code.as_c()) }
            }
        }
        impl<R, $($argument),*> sealed::Sealed for unsafe extern "C" fn($($argument),*) -> R {}
        impl<R, $($argument),*> Target for unsafe extern "C" fn($($argument),*) -> R {
            #[inline]
            fn code(self) -> NonNull<c_void> {
                // SAFETY: a function pointer is never null.
                unsafe { NonNull::new_unchecked(self as *mut c_void) }
            }

            #[inline]
            unsafe fn at(code: Code) -> Self {
                // SAFETY: as above.
                unsafe { core::mem::transmute::<*const c_void, Self>(code.as_c()) }
            }
        }
    };
}

targets!();
targets!(A);
targets!(A, B);
targets!(A, B, C);
targets!(A, B, C, D);
targets!(A, B, C, D, E);
targets!(A, B, C, D, E, F);
targets!(A, B, C, D, E, F, G);
targets!(A, B, C, D, E, F, G, H);
targets!(A, B, C, D, E, F, G, H, I);
targets!(A, B, C, D, E, F, G, H, I, J);
targets!(A, B, C, D, E, F, G, H, I, J, K);
targets!(A, B, C, D, E, F, G, H, I, J, K, L);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, S);
targets!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, S, T, U, V);

/// Change memory protection on the page-aligned span covering `[address, address + size)` via Linux `mprotect(2)`.
/// Used by native ELF64 trampoline/hook writers to toggle RW <-> RX without requiring the Windows C bridge.
#[cfg(not(windows))]
pub fn protect_code_pages(address: *mut u8, size: usize, writable: bool, executable: bool) -> bool {
    if address.is_null() || size == 0 {
        return false;
    }
    let start = (address as usize) & !0xFFF;
    let Some(end) = (address as usize).checked_add(size) else {
        return false;
    };
    let span = (end - start).next_multiple_of(4096);
    let mut prot = crate::platform::libc::PROT_READ;
    if writable {
        prot |= crate::platform::libc::PROT_WRITE;
    }
    if executable {
        prot |= crate::platform::libc::PROT_EXEC;
    }
    // SAFETY: page-aligned address and length within the process's own mapping; mprotect reports invalid ranges cleanly.
    unsafe { crate::platform::libc::mprotect(start as *mut c_void, span, prot) == 0 }
}

/// A hook entry that knows where X4's call returns to (C's `__builtin_return_address(0)` in a noinline hook):
/// `x4::return_address_hook!(entry, body, N)` makes the function `entry` (exported under that name, so C tests
/// compare it as `(void *)entry`) that X4's site or vtable entry is aimed at as
/// `Code::of::<unsafe extern "C" fn()>(entry)`. `body` is an `extern "C" fn` of X4's N arguments (N = 0 to 10) plus
/// `ret: Address` last:
/// - N = 0 to 3: a naked entry loads the return address at [rsp] into argument N + 1's register and jumps to
///   `body`, which returns straight to X4 with X4's stack as the call left it;
/// - N = 4: `ret` is a stack argument, so the entry has a frame of its own (sub rsp, 0x38; the return address
///   stored at the fifth argument's slot; call `body`; add rsp, 0x38; ret) with an unwind entry for that frame
///   (stack walks and exceptions pass through it). X4's four register arguments reach `body` untouched and its
///   answer (rax or xmm0) reaches X4 untouched;
/// - N = 5 to 8 (nav_search's eight-argument search): the same frame (0x38 for 5 and 6, 0x48 for 7 and 8), X4's
///   stack arguments 5..N copied slot by slot (8 bytes each, whatever their type: a float, a byte or a double
///   arrives as X4 passed it) to the body's slots, the return address in slot N + 1.
/// - N = 9 and 10 (creation_trace_forward's InitializeShip and Generate): the same with a frame of 0x58.
/// ```ignore
/// /// X4's aim getter (one controller argument) answered by the call site it came from.
/// pub extern "C" fn player_get(controller: Address, ret: Address) -> CInt { ... }
/// x4::return_address_hook!(paim_player_get, player_get, 1);
/// ```
/// A C hook that ends in `musttail return x4_store(..)` (find_order) becomes a body that calls X4's function and
/// returns its answer: the same arguments reach X4's function and the same answer reaches X4's caller.
/// A c_api function X4 calls under its C name takes the mark `#[return_address]` instead (see `x4::c_api!`): its
/// last argument `ret: Address` is the return address, and the C prototype is the one without it.
#[macro_export]
macro_rules! return_address_hook {
    ($entry:ident, $body:path, 0) => {
        $crate::return_address_hook!(@naked $entry, $body, "mov rcx, [rsp]", "mov rdi, [rsp]");
    };
    ($entry:ident, $body:path, 1) => {
        $crate::return_address_hook!(@naked $entry, $body, "mov rdx, [rsp]", "mov rsi, [rsp]");
    };
    ($entry:ident, $body:path, 2) => {
        $crate::return_address_hook!(@naked $entry, $body, "mov r8, [rsp]", "mov rdx, [rsp]");
    };
    ($entry:ident, $body:path, 3) => {
        $crate::return_address_hook!(@naked $entry, $body, "mov r9, [rsp]", "mov rcx, [rsp]");
    };
    ($entry:ident, $body:path, 4) => {
        $crate::return_address_hook!(@frame [stringify!($entry)], $body);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    // N = 5 to 8: on Windows X4's stack arguments 5..N are copied to the body's slots (frames 0x38 / 0x48);
    // on Linux System V AMD64, integer arguments 1..6 live in rdi..r9 (N=4,5 tail-jump with ret in r8/r9;
    // N=6..8 copy stack arguments 7..N and ret into a 16-aligned 0x18 frame with DWARF CFI).
    ($entry:ident, $body:path, 5) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 5);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 6) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 6);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 7) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 7);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 8) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 8);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    // N = 9 and 10 (creation_trace_forward's InitializeShip and Generate): 0x58 on Win64, 0x28 on SysV AMD64.
    ($entry:ident, $body:path, 9) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 9);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 10) => {
        $crate::return_address_hook!(@args [stringify!($entry)], $body, 10);
        $crate::return_address_hook!(@declare $entry, $body);
    };
    // N = 5 to 10: Win64 SEH framed entries and Linux System V AMD64 entries under the symbol `$name`.
    (@args [$($name:tt)*], $body:path, 5) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x38",
            "mov rax, qword ptr [rsp + 0x60]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x38]", "mov qword ptr [rsp + 0x28], rax");
        $crate::return_address_hook!(@sysv_tail [$($name)*], $body, "mov r9, qword ptr [rsp]");
    };
    (@args [$($name:tt)*], $body:path, 6) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x38",
            "mov rax, qword ptr [rsp + 0x60]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x68]", "mov qword ptr [rsp + 0x28], rax",
            "mov rax, qword ptr [rsp + 0x38]", "mov qword ptr [rsp + 0x30], rax");
        $crate::return_address_hook!(@frame_n_sysv [$($name)*], $body, "0x18", "32",
            "mov rax, qword ptr [rsp + 0x18]", "mov qword ptr [rsp + 0x00], rax");
    };
    (@args [$($name:tt)*], $body:path, 7) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x48",
            "mov rax, qword ptr [rsp + 0x70]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x78]", "mov qword ptr [rsp + 0x28], rax",
            "mov rax, qword ptr [rsp + 0x80]", "mov qword ptr [rsp + 0x30], rax",
            "mov rax, qword ptr [rsp + 0x48]", "mov qword ptr [rsp + 0x38], rax");
        $crate::return_address_hook!(@frame_n_sysv [$($name)*], $body, "0x18", "32",
            "mov rax, qword ptr [rsp + 0x20]", "mov qword ptr [rsp + 0x00], rax",
            "mov rax, qword ptr [rsp + 0x18]", "mov qword ptr [rsp + 0x08], rax");
    };
    (@args [$($name:tt)*], $body:path, 8) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x48",
            "mov rax, qword ptr [rsp + 0x70]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x78]", "mov qword ptr [rsp + 0x28], rax",
            "mov rax, qword ptr [rsp + 0x80]", "mov qword ptr [rsp + 0x30], rax",
            "mov rax, qword ptr [rsp + 0x88]", "mov qword ptr [rsp + 0x38], rax",
            "mov rax, qword ptr [rsp + 0x48]", "mov qword ptr [rsp + 0x40], rax");
        $crate::return_address_hook!(@frame_n_sysv [$($name)*], $body, "0x18", "32",
            "mov rax, qword ptr [rsp + 0x20]", "mov qword ptr [rsp + 0x00], rax",
            "mov rax, qword ptr [rsp + 0x28]", "mov qword ptr [rsp + 0x08], rax",
            "mov rax, qword ptr [rsp + 0x18]", "mov qword ptr [rsp + 0x10], rax");
    };
    (@args [$($name:tt)*], $body:path, 9) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x58",
            "mov rax, qword ptr [rsp + 0x80]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x88]", "mov qword ptr [rsp + 0x28], rax",
            "mov rax, qword ptr [rsp + 0x90]", "mov qword ptr [rsp + 0x30], rax",
            "mov rax, qword ptr [rsp + 0x98]", "mov qword ptr [rsp + 0x38], rax",
            "mov rax, qword ptr [rsp + 0xa0]", "mov qword ptr [rsp + 0x40], rax",
            "mov rax, qword ptr [rsp + 0x58]", "mov qword ptr [rsp + 0x48], rax");
        $crate::return_address_hook!(@frame_n_sysv [$($name)*], $body, "0x28", "48",
            "mov rax, qword ptr [rsp + 0x30]", "mov qword ptr [rsp + 0x00], rax",
            "mov rax, qword ptr [rsp + 0x38]", "mov qword ptr [rsp + 0x08], rax",
            "mov rax, qword ptr [rsp + 0x40]", "mov qword ptr [rsp + 0x10], rax",
            "mov rax, qword ptr [rsp + 0x28]", "mov qword ptr [rsp + 0x18], rax");
    };
    (@args [$($name:tt)*], $body:path, 10) => {
        $crate::return_address_hook!(@frame_n_win [$($name)*], $body, "0x58",
            "mov rax, qword ptr [rsp + 0x80]", "mov qword ptr [rsp + 0x20], rax",
            "mov rax, qword ptr [rsp + 0x88]", "mov qword ptr [rsp + 0x28], rax",
            "mov rax, qword ptr [rsp + 0x90]", "mov qword ptr [rsp + 0x30], rax",
            "mov rax, qword ptr [rsp + 0x98]", "mov qword ptr [rsp + 0x38], rax",
            "mov rax, qword ptr [rsp + 0xa0]", "mov qword ptr [rsp + 0x40], rax",
            "mov rax, qword ptr [rsp + 0xa8]", "mov qword ptr [rsp + 0x48], rax",
            "mov rax, qword ptr [rsp + 0x58]", "mov qword ptr [rsp + 0x50], rax");
        $crate::return_address_hook!(@frame_n_sysv [$($name)*], $body, "0x28", "48",
            "mov rax, qword ptr [rsp + 0x30]", "mov qword ptr [rsp + 0x00], rax",
            "mov rax, qword ptr [rsp + 0x38]", "mov qword ptr [rsp + 0x08], rax",
            "mov rax, qword ptr [rsp + 0x40]", "mov qword ptr [rsp + 0x10], rax",
            "mov rax, qword ptr [rsp + 0x48]", "mov qword ptr [rsp + 0x18], rax",
            "mov rax, qword ptr [rsp + 0x28]", "mov qword ptr [rsp + 0x20], rax");
    };
    // The framed entry's Rust name (it is defined in global_asm).
    (@declare $entry:ident, $body:path) => {
        unsafe extern "C" {
            #[doc = concat!("The entry of `", stringify!($body), "` (x4::return_address_hook!, a frame of its own).")]
            #[allow(dead_code)]
            pub fn $entry();
        }
    };
    // A Win64 framed entry of `$size` bytes: the copies (stack arguments, then the return address) and the call.
    (@frame_n_win [$($name:tt)*], $body:path, $size:literal, $($copy:literal),*) => {
        #[cfg(windows)]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", $($name)*),
            ".p2align 4",
            concat!(".seh_proc ", $($name)*),
            concat!($($name)*, ":"),
            concat!("sub rsp, ", $size),
            concat!(".seh_stackalloc ", $size),
            ".seh_endprologue",
            $($copy,)*
            "call {body}",
            "nop",
            concat!("add rsp, ", $size),
            "ret",
            ".seh_endproc",
            body = sym $body,
        );
    };
    // A System V AMD64 tail-jumping entry (N=4: r8, N=5: r9) for ELF64 shared objects and executables.
    (@sysv_tail [$($name:tt)*], $body:path, $load:literal) => {
        #[cfg(not(windows))]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", $($name)*),
            concat!(".type ", $($name)*, ", @function"),
            ".p2align 4",
            concat!($($name)*, ":"),
            ".cfi_startproc",
            $load,
            "jmp {body}@PLT",
            ".cfi_endproc",
            concat!(".size ", $($name)*, ", .-", $($name)*),
            body = sym $body,
        );
    };
    // A System V AMD64 framed entry of `$size` bytes with DWARF CFI (N = 6..10).
    (@frame_n_sysv [$($name:tt)*], $body:path, $size:literal, $cfa:literal, $($copy:literal),*) => {
        #[cfg(not(windows))]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", $($name)*),
            concat!(".type ", $($name)*, ", @function"),
            ".p2align 4",
            concat!($($name)*, ":"),
            ".cfi_startproc",
            concat!("sub rsp, ", $size),
            concat!(".cfi_def_cfa_offset ", $cfa),
            $($copy,)*
            "call {body}@PLT",
            concat!("add rsp, ", $size),
            ".cfi_def_cfa_offset 8",
            "ret",
            ".cfi_endproc",
            concat!(".size ", $($name)*, ", .-", $($name)*),
            body = sym $body,
        );
    };
    (@naked $entry:ident, $body:path, $win_load:literal, $sysv_load:literal) => {
        /// # Safety
        /// Only X4's call reaches it (a patched site or entry), with the arguments `body` takes before `ret`.
        #[cfg(windows)]
        #[unsafe(naked)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $entry() {
            ::core::arch::naked_asm!($win_load, "jmp {body}", body = sym $body)
        }
        /// # Safety
        /// Only X4's call reaches it (a patched site or entry), with the arguments `body` takes before `ret`.
        #[cfg(not(windows))]
        #[unsafe(naked)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $entry() {
            ::core::arch::naked_asm!($sysv_load, "jmp {body}@PLT", body = sym $body)
        }
    };
    // The four-argument entry under the symbol the literals `$name` concatenate to.
    // On Win64, the 5th argument (`ret`) goes on the stack (`0x38` frame); on System V AMD64, the 5th integer
    // argument goes in `r8` (tail jump, zero stack overhead).
    (@frame [$($name:tt)*], $body:path) => {
        $crate::return_address_hook!(@sysv_tail [$($name)*], $body, "mov r8, qword ptr [rsp]");
        #[cfg(windows)]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", $($name)*),
            ".p2align 4",
            concat!(".seh_proc ", $($name)*),
            concat!($($name)*, ":"),
            "sub rsp, 0x38",
            ".seh_stackalloc 0x38",
            ".seh_endprologue",
            "mov rax, qword ptr [rsp + 0x38]",
            "mov qword ptr [rsp + 0x20], rax",
            "call {body}",
            "nop",
            "add rsp, 0x38",
            "ret",
            ".seh_endproc",
            body = sym $body,
        );
    };
    // c_api's `#[return_address] fn name(.., ret: Address)`: the entry exported as `<prefix>_<name>` jumps to (or,
    // with stack-spilled arguments, calls) the c_api function `name`, which takes the return address last.
    (@c_api $prefix:ident, $function:ident, [$a:ident]) => {
        $crate::return_address_hook!(@c_api_naked $prefix, $function, "mov rcx, [rsp]", "mov rdi, [rsp]");
    };
    (@c_api $prefix:ident, $function:ident, [$a:ident $b:ident]) => {
        $crate::return_address_hook!(@c_api_naked $prefix, $function, "mov rdx, [rsp]", "mov rsi, [rsp]");
    };
    (@c_api $prefix:ident, $function:ident, [$a:ident $b:ident $c:ident]) => {
        $crate::return_address_hook!(@c_api_naked $prefix, $function, "mov r8, [rsp]", "mov rdx, [rsp]");
    };
    (@c_api $prefix:ident, $function:ident, [$a:ident $b:ident $c:ident $d:ident]) => {
        $crate::return_address_hook!(@c_api_naked $prefix, $function, "mov r9, [rsp]", "mov rcx, [rsp]");
    };
    (@c_api $prefix:ident, $function:ident, [$a:ident $b:ident $c:ident $d:ident $e:ident]) => {
        $crate::return_address_hook!(@frame [stringify!($prefix), "_", stringify!($function)], $function);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 5);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 6);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 7);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident $i:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 8);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident $i:ident $j:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 9);
    };
    (@c_api $prefix:ident, $function:ident,
     [$a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident $i:ident $j:ident
      $k:ident]) => {
        $crate::return_address_hook!(@args [stringify!($prefix), "_", stringify!($function)], $function, 10);
    };
    (@c_api_naked $prefix:ident, $function:ident, $win_load:literal, $sysv_load:literal) => {
        #[doc = concat!("The entry X4 calls for `", stringify!($function), "` (its return address loaded).")]
        #[allow(non_snake_case)]
        pub mod $function {
            /// # Safety
            /// Only X4's call reaches it, with the arguments the c_api function takes before `ret`.
            #[cfg(windows)]
            #[unsafe(naked)]
            #[unsafe(export_name = concat!(stringify!($prefix), "_", stringify!($function)))]
            pub unsafe extern "C" fn entry() {
                ::core::arch::naked_asm!($win_load, "jmp {body}", body = sym super::$function)
            }
            /// # Safety
            /// Only X4's call reaches it, with the arguments the c_api function takes before `ret`.
            #[cfg(not(windows))]
            #[unsafe(naked)]
            #[unsafe(export_name = concat!(stringify!($prefix), "_", stringify!($function)))]
            pub unsafe extern "C" fn entry() {
                ::core::arch::naked_asm!($sysv_load, "jmp {body}@PLT", body = sym super::$function)
            }
        }
    };
}

/// A router X4's vtable slot is aimed at (pilot_native's naked pnat_vf6 / pnat_vf7 / pnat_vf10): when the call's
/// first argument (`rcx` on Win64, `rdi` on System V AMD64 — the object) equals the word `controller`, ONE `lock inc`
/// of the counter `hits[i]` and a jump through the word `ours[i]`; otherwise a jump through the word `original[i]`.
/// Nothing else is touched, so every register and stack argument reaches the target as X4 passed it. The words are
/// fields of a module's state static (`STATE` of type `State`, `#[repr(C)]`; an array field with its index), read by
/// RIP-relative loads:
/// ```ignore
/// x4::vtable_router!(pnat_vf6, STATE, State, controller: route_controller, hits: vf_hits[0], ours: vf_base[0],
///     original: vf_orig[0]);
/// // aimed by: Code::of(pnat_vf6 as unsafe extern "C" fn()).address()
/// ```
#[macro_export]
macro_rules! vtable_router {
    ($entry:ident, $state:path, $State:ty, controller: $controller:ident, hits: $hits:ident[$hit:expr],
     ours: $ours:ident[$our:expr], original: $original:ident[$orig:expr]) => {
        /// # Safety
        /// Only X4's call through the vtable slot reaches it; the target words hold functions of that slot's type.
        #[cfg(windows)]
        #[unsafe(naked)]
        pub unsafe extern "C" fn $entry() {
            ::core::arch::naked_asm!(
                "cmp rcx, qword ptr [rip + {state} + {controller}]",
                "jne 2f",
                "lock inc qword ptr [rip + {state} + {hits}]",
                "jmp qword ptr [rip + {state} + {ours}]",
                "2:",
                "jmp qword ptr [rip + {state} + {original}]",
                state = sym $state,
                controller = const ::core::mem::offset_of!($State, $controller),
                hits = const ::core::mem::offset_of!($State, $hits) + 8 * $hit,
                ours = const ::core::mem::offset_of!($State, $ours) + 8 * $our,
                original = const ::core::mem::offset_of!($State, $original) + 8 * $orig,
            )
        }
        /// # Safety
        /// Only X4's call through the vtable slot reaches it; the target words hold functions of that slot's type.
        #[cfg(not(windows))]
        #[unsafe(naked)]
        pub unsafe extern "C" fn $entry() {
            ::core::arch::naked_asm!(
                "cmp rdi, qword ptr [rip + {state} + {controller}]",
                "jne 2f",
                "lock inc qword ptr [rip + {state} + {hits}]",
                "jmp qword ptr [rip + {state} + {ours}]",
                "2:",
                "jmp qword ptr [rip + {state} + {original}]",
                state = sym $state,
                controller = const ::core::mem::offset_of!($State, $controller),
                hits = const ::core::mem::offset_of!($State, $hits) + 8 * $hit,
                ours = const ::core::mem::offset_of!($State, $ours) + 8 * $our,
                original = const ::core::mem::offset_of!($State, $original) + 8 * $orig,
            )
        }
    };
}

/// An entry for an X4 call whose caller keeps a value in rbx and takes it back changed (region_camera's
/// rc_ev_entry: EffectField's distance call, the chosen sector returned in rbx): `x4::rbx_entry!(entry, body, K)`
/// makes the function `entry` (exported under that name) for a call of `4 + K` arguments (K = 0 to 3). It has its
/// own frame with an unwind entry (SEH on Win64, DWARF CFI on Linux System V AMD64): the caller's `rbx` is saved into
/// a local slot whose address is passed as the body's last argument (`&mut usize`), the call runs, and `rbx` is
/// reloaded from that slot before returning. `body` is an `extern "C" fn` of the `4 + K` arguments plus
/// `rbx: &mut usize`; its answer (`rax` or `xmm0`) reaches X4 untouched:
/// ```ignore
/// /// EffectField's distance call: the nearest view point's sector into the caller's rbx.
/// extern "C" fn distance(object: Address, point: Address, space: Address, flag: u32, e: u64, f: f32,
///     sector: &mut usize) -> f32 { ... }
/// x4::rbx_entry!(rc_ev_entry, distance, 2);
/// // aimed by: Code::of::<unsafe extern "C" fn()>(rc_ev_entry)
/// ```
#[macro_export]
macro_rules! rbx_entry {
    ($entry:ident, $body:path, 0) => {
        $crate::rbx_entry!(@frame_win $entry, $body, "0x38", [], "0x20", "0x28");
        $crate::rbx_entry!(@frame_sysv_reg $entry, $body, "r8");
        $crate::rbx_entry!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 1) => {
        $crate::rbx_entry!(@frame_win $entry, $body, "0x38",
            ["mov rax, qword ptr [rsp + 0x60]", "mov qword ptr [rsp + 0x20], rax"], "0x28", "0x30");
        $crate::rbx_entry!(@frame_sysv_reg $entry, $body, "r9");
        $crate::rbx_entry!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 2) => {
        $crate::rbx_entry!(@frame_win $entry, $body, "0x48",
            ["mov rax, qword ptr [rsp + 0x70]", "mov qword ptr [rsp + 0x20], rax",
             "mov rax, qword ptr [rsp + 0x78]", "mov qword ptr [rsp + 0x28], rax"], "0x30", "0x38");
        $crate::rbx_entry!(@frame_sysv_stack $entry, $body, [], "0x00", "0x08");
        $crate::rbx_entry!(@declare $entry, $body);
    };
    ($entry:ident, $body:path, 3) => {
        $crate::rbx_entry!(@frame_win $entry, $body, "0x48",
            ["mov rax, qword ptr [rsp + 0x70]", "mov qword ptr [rsp + 0x20], rax",
             "mov rax, qword ptr [rsp + 0x78]", "mov qword ptr [rsp + 0x28], rax",
             "mov rax, qword ptr [rsp + 0x80]", "mov qword ptr [rsp + 0x30], rax"], "0x38", "0x40");
        $crate::rbx_entry!(@frame_sysv_stack $entry, $body,
            ["mov rax, qword ptr [rsp + 0x20]", "mov qword ptr [rsp + 0x00], rax"], "0x08", "0x10");
        $crate::rbx_entry!(@declare $entry, $body);
    };
    // Win64 frame: frame size, stack copies, slot of the pointer argument, slot of rbx's copy.
    (@frame_win $entry:ident, $body:path, $size:literal, [$($copy:literal),*], $pointer:literal, $slot:literal) => {
        #[cfg(windows)]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", stringify!($entry)),
            ".p2align 4",
            concat!(".seh_proc ", stringify!($entry)),
            concat!(stringify!($entry), ":"),
            concat!("sub rsp, ", $size),
            concat!(".seh_stackalloc ", $size),
            ".seh_endprologue",
            $($copy,)*
            concat!("mov qword ptr [rsp + ", $slot, "], rbx"),
            concat!("lea rax, [rsp + ", $slot, "]"),
            concat!("mov qword ptr [rsp + ", $pointer, "], rax"),
            "call {body}",
            concat!("mov rbx, qword ptr [rsp + ", $slot, "]"),
            concat!("add rsp, ", $size),
            "ret",
            ".seh_endproc",
            body = sym $body,
        );
    };
    // System V AMD64 frame (K = 0, 1): &mut rbx passed in r8 (K=0) or r9 (K=1).
    (@frame_sysv_reg $entry:ident, $body:path, $reg:literal) => {
        #[cfg(not(windows))]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", stringify!($entry)),
            concat!(".type ", stringify!($entry), ", @function"),
            ".p2align 4",
            concat!(stringify!($entry), ":"),
            ".cfi_startproc",
            "sub rsp, 0x18",
            ".cfi_def_cfa_offset 32",
            "mov qword ptr [rsp + 0x08], rbx",
            concat!("lea ", $reg, ", [rsp + 0x08]"),
            "call {body}@PLT",
            "mov rbx, qword ptr [rsp + 0x08]",
            "add rsp, 0x18",
            ".cfi_def_cfa_offset 8",
            "ret",
            ".cfi_endproc",
            concat!(".size ", stringify!($entry), ", .-", stringify!($entry)),
            body = sym $body,
        );
    };
    // System V AMD64 frame (K = 2, 3): &mut rbx passed on the stack at `$pointer`, rbx saved at `$slot`.
    (@frame_sysv_stack $entry:ident, $body:path, [$($copy:literal),*], $pointer:literal, $slot:literal) => {
        #[cfg(not(windows))]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", stringify!($entry)),
            concat!(".type ", stringify!($entry), ", @function"),
            ".p2align 4",
            concat!(stringify!($entry), ":"),
            ".cfi_startproc",
            "sub rsp, 0x18",
            ".cfi_def_cfa_offset 32",
            $($copy,)*
            concat!("mov qword ptr [rsp + ", $slot, "], rbx"),
            concat!("lea rax, [rsp + ", $slot, "]"),
            concat!("mov qword ptr [rsp + ", $pointer, "], rax"),
            "call {body}@PLT",
            concat!("mov rbx, qword ptr [rsp + ", $slot, "]"),
            "add rsp, 0x18",
            ".cfi_def_cfa_offset 8",
            "ret",
            ".cfi_endproc",
            concat!(".size ", stringify!($entry), ", .-", stringify!($entry)),
            body = sym $body,
        );
    };
    (@declare $entry:ident, $body:path) => {
        unsafe extern "C" {
            #[doc = concat!("The rbx entry of `", stringify!($body), "` (x4::rbx_entry!).")]
            #[allow(dead_code)]
            pub fn $entry();
        }
    };
}

/// An entry for an X4 call whose caller goes on using registers that a call may change, because X4's own function leaves
/// them alone (region_camera's rc_active8_entry: rcx). `x4::keeping_entry!(entry, body)` makes the function `entry`
/// (exported under that name) that calls `body`, an `extern "C" fn` of register arguments alone, and gives every register
/// a call may change back as it was, except the answer in rax: no float answer. It has its own frame with an unwind entry.
/// ```ignore
/// x4::keeping_entry!(rc_active8_entry, active_camera);
/// // aimed by: Code::of::<unsafe extern "C" fn()>(rc_active8_entry)
/// ```
#[macro_export]
macro_rules! keeping_entry {
    ($entry:ident, $body:path) => {
        #[cfg(windows)]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", stringify!($entry)),
            ".p2align 4",
            concat!(".seh_proc ", stringify!($entry)),
            concat!(stringify!($entry), ":"),
            "sub rsp, 0xb8",
            ".seh_stackalloc 0xb8",
            ".seh_endprologue",
            "movaps xmmword ptr [rsp + 0x20], xmm0",
            "movaps xmmword ptr [rsp + 0x30], xmm1",
            "movaps xmmword ptr [rsp + 0x40], xmm2",
            "movaps xmmword ptr [rsp + 0x50], xmm3",
            "movaps xmmword ptr [rsp + 0x60], xmm4",
            "movaps xmmword ptr [rsp + 0x70], xmm5",
            "mov qword ptr [rsp + 0x80], rcx",
            "mov qword ptr [rsp + 0x88], rdx",
            "mov qword ptr [rsp + 0x90], r8",
            "mov qword ptr [rsp + 0x98], r9",
            "mov qword ptr [rsp + 0xa0], r10",
            "mov qword ptr [rsp + 0xa8], r11",
            "call {body}",
            "movaps xmm0, xmmword ptr [rsp + 0x20]",
            "movaps xmm1, xmmword ptr [rsp + 0x30]",
            "movaps xmm2, xmmword ptr [rsp + 0x40]",
            "movaps xmm3, xmmword ptr [rsp + 0x50]",
            "movaps xmm4, xmmword ptr [rsp + 0x60]",
            "movaps xmm5, xmmword ptr [rsp + 0x70]",
            "mov rcx, qword ptr [rsp + 0x80]",
            "mov rdx, qword ptr [rsp + 0x88]",
            "mov r8, qword ptr [rsp + 0x90]",
            "mov r9, qword ptr [rsp + 0x98]",
            "mov r10, qword ptr [rsp + 0xa0]",
            "mov r11, qword ptr [rsp + 0xa8]",
            "add rsp, 0xb8",
            "ret",
            ".seh_endproc",
            body = sym $body,
        );
        #[cfg(not(windows))]
        ::core::arch::global_asm!(
            ".text",
            concat!(".globl ", stringify!($entry)),
            concat!(".type ", stringify!($entry), ", @function"),
            ".p2align 4",
            concat!(stringify!($entry), ":"),
            ".cfi_startproc",
            "sub rsp, 0x148",
            ".cfi_def_cfa_offset 336",
            "movaps xmmword ptr [rsp + 0x00], xmm0",
            "movaps xmmword ptr [rsp + 0x10], xmm1",
            "movaps xmmword ptr [rsp + 0x20], xmm2",
            "movaps xmmword ptr [rsp + 0x30], xmm3",
            "movaps xmmword ptr [rsp + 0x40], xmm4",
            "movaps xmmword ptr [rsp + 0x50], xmm5",
            "movaps xmmword ptr [rsp + 0x60], xmm6",
            "movaps xmmword ptr [rsp + 0x70], xmm7",
            "movaps xmmword ptr [rsp + 0x80], xmm8",
            "movaps xmmword ptr [rsp + 0x90], xmm9",
            "movaps xmmword ptr [rsp + 0xa0], xmm10",
            "movaps xmmword ptr [rsp + 0xb0], xmm11",
            "movaps xmmword ptr [rsp + 0xc0], xmm12",
            "movaps xmmword ptr [rsp + 0xd0], xmm13",
            "movaps xmmword ptr [rsp + 0xe0], xmm14",
            "movaps xmmword ptr [rsp + 0xf0], xmm15",
            "mov qword ptr [rsp + 0x100], rdi",
            "mov qword ptr [rsp + 0x108], rsi",
            "mov qword ptr [rsp + 0x110], rdx",
            "mov qword ptr [rsp + 0x118], rcx",
            "mov qword ptr [rsp + 0x120], r8",
            "mov qword ptr [rsp + 0x128], r9",
            "mov qword ptr [rsp + 0x130], r10",
            "mov qword ptr [rsp + 0x138], r11",
            "call {body}@PLT",
            "movaps xmm0, xmmword ptr [rsp + 0x00]",
            "movaps xmm1, xmmword ptr [rsp + 0x10]",
            "movaps xmm2, xmmword ptr [rsp + 0x20]",
            "movaps xmm3, xmmword ptr [rsp + 0x30]",
            "movaps xmm4, xmmword ptr [rsp + 0x40]",
            "movaps xmm5, xmmword ptr [rsp + 0x50]",
            "movaps xmm6, xmmword ptr [rsp + 0x60]",
            "movaps xmm7, xmmword ptr [rsp + 0x70]",
            "movaps xmm8, xmmword ptr [rsp + 0x80]",
            "movaps xmm9, xmmword ptr [rsp + 0x90]",
            "movaps xmm10, xmmword ptr [rsp + 0xa0]",
            "movaps xmm11, xmmword ptr [rsp + 0xb0]",
            "movaps xmm12, xmmword ptr [rsp + 0xc0]",
            "movaps xmm13, xmmword ptr [rsp + 0xd0]",
            "movaps xmm14, xmmword ptr [rsp + 0xe0]",
            "movaps xmm15, xmmword ptr [rsp + 0xf0]",
            "mov rdi, qword ptr [rsp + 0x100]",
            "mov rsi, qword ptr [rsp + 0x108]",
            "mov rdx, qword ptr [rsp + 0x110]",
            "mov rcx, qword ptr [rsp + 0x118]",
            "mov r8, qword ptr [rsp + 0x120]",
            "mov r9, qword ptr [rsp + 0x128]",
            "mov r10, qword ptr [rsp + 0x130]",
            "mov r11, qword ptr [rsp + 0x138]",
            "add rsp, 0x148",
            ".cfi_def_cfa_offset 8",
            "ret",
            ".cfi_endproc",
            concat!(".size ", stringify!($entry), ", .-", stringify!($entry)),
            body = sym $body,
        );
        unsafe extern "C" {
            #[doc = concat!("The entry of `", stringify!($body), "` that keeps the registers (x4::keeping_entry!).")]
            #[allow(dead_code)]
            pub fn $entry();
        }
    };
}

/// An entry that notes registers of X4's call in a module's state words, then jumps to another entry
/// (warp_rng's wr_construct: the poster's ship in rdi and its gate in r12 go to wr_regs, then the
/// return-address entry). `x4::register_note!(entry, STATE, State, field, [rdi => 0, r12 => 1], next)`
/// makes the naked function `entry` (exported under that name) that stores each named register into
/// `STATE.field[i]` (8 bytes each, a RIP-relative store; `State` is `#[repr(C)]`, the field an array of
/// 8-byte atomics) and jumps to `next`. Nothing else is touched: X4's registers, stack arguments and return
/// address reach `next` as X4's call left them, so `next` may be a `return_address_hook!` entry. No frame,
/// so no unwind entry (as C's).
/// ```ignore
/// x4::register_note!(wr_construct, STATE, State, regs, [rdi => 0, r12 => 1], wr_construct_entry);
/// x4::return_address_hook!(wr_construct_entry, construct, 6);
/// ```
#[macro_export]
macro_rules! register_note {
    ($entry:ident, $state:path, $State:ty, $field:ident, [$($register:ident => $index:literal),+],
     $next:path) => {
        /// # Safety
        /// Only X4's call reaches it (a patched site or entry), with the arguments `next` takes.
        #[unsafe(naked)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $entry() {
            ::core::arch::naked_asm!(
                $(concat!("mov qword ptr [rip + {} + {}], ", stringify!($register)),)+
                "jmp {next}",
                $(sym $state, const ::core::mem::offset_of!($State, $field) + 8 * $index,)+
                next = sym $next,
            )
        }
    };
}
