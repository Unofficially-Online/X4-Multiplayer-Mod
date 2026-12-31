//! The types of X4 facts. The facts themselves are data (src/native/engine/x4/data/*.facts), generated into
//! `generated.rs` by x4gen's generator; this file holds only their shapes, which generated code fills in.
//! Every address is an X4 9.00 RVA; the running build's address comes from `image::p`.
use core::ffi::{CStr, c_char};
use core::marker::PhantomData;

/// An X4 function: its 9.00 RVA, the pinned length and the pin's SHA-256 (64 hex digits, NUL-terminated), as the C
/// `x4_function` (same layout: a needs list can be handed to the C x4_require).
#[repr(C)]
#[derive(Debug)]
pub struct Function {
    /// 9.00 RVA of the entry.
    pub rva: u32,
    /// Pinned length in bytes (the whole function unless the fact says partial).
    pub size: u32,
    /// SHA-256 of the 9.00 bytes, 64 lowercase hex digits and a NUL.
    pub sha: *const c_char,
    /// X4's name of it.
    pub name: *const c_char,
}

// SAFETY: a Function is immutable data with pointers into 'static strings.
unsafe impl Sync for Function {}

impl Function {
    /// A fact (generated code only).
    pub const fn new(rva: u32, size: u32, sha: &'static CStr, name: &'static CStr) -> Self {
        Self { rva, size, sha: sha.as_ptr(), name: name.as_ptr() }
    }

    /// Pinned: size 0 is a function the data names but no module pins (no hash): no require or hash path uses it.
    #[inline]
    pub const fn pinned(&self) -> bool {
        self.size != 0
    }

    /// The pin's expected hash.
    pub fn sha(&self) -> &'static CStr {
        // SAFETY: built by `new` from a 'static CStr.
        unsafe { CStr::from_ptr(self.sha) }
    }

    /// The running build's address of the entry.
    #[inline]
    pub fn address(&self) -> *mut u8 {
        crate::image::p(self.rva)
    }

    /// The running build's address of the entry, as an Address.
    #[inline]
    pub fn entry(&self) -> crate::Address {
        crate::Address::new(self.address() as usize)
    }

    /// The pinned function as a typed C function pointer (a value to hand to C or to store): `F` is the
    /// `extern "C" fn` type of the fact's prototype.
    #[inline]
    pub fn as_c_fn<F: CFn>(&self) -> F {
        crate::call::function::<F>(self)
    }
}

/// `extern "C" fn` pointer types (0 to 18 arguments): the only types a fact's address may become.
pub trait CFn: Copy + sealed::Sealed {}

/// The seal: no type outside this crate is a CFn.
mod sealed {
    /// Implemented for `extern "C" fn` types only.
    pub trait Sealed {}
}

/// CFn for `extern "C" fn(A, ..) -> R` of one arity.
macro_rules! c_fn_types {
    ($($arg:ident),*) => {
        impl<R, $($arg),*> sealed::Sealed for extern "C" fn($($arg),*) -> R {}
        impl<R, $($arg),*> CFn for extern "C" fn($($arg),*) -> R {}
    };
}
c_fn_types!();
c_fn_types!(A);
c_fn_types!(A, B);
c_fn_types!(A, B, C);
c_fn_types!(A, B, C, D);
c_fn_types!(A, B, C, D, E);
c_fn_types!(A, B, C, D, E, F);
c_fn_types!(A, B, C, D, E, F, G);
c_fn_types!(A, B, C, D, E, F, G, H);
c_fn_types!(A, B, C, D, E, F, G, H, I);
c_fn_types!(A, B, C, D, E, F, G, H, I, J);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, S);
c_fn_types!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, S, T, U, V);

/// A global of X4's image (a pointer or a record) at a 9.00 RVA.
#[derive(Clone, Copy, Debug)]
pub struct Global {
    /// 9.00 RVA.
    pub rva: u32,
}

/// A field of an X4 class: its offset and the type it holds (a plain value or a handle).
#[derive(Debug)]
pub struct Field<T> {
    /// Byte offset in the object.
    pub offset: usize,
    kind: PhantomData<fn() -> T>,
}

impl<T> Clone for Field<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Field<T> {}

impl<T> Field<T> {
    /// A fact (generated code only).
    pub const fn at(offset: usize) -> Self {
        Self { offset, kind: PhantomData }
    }
}

/// A virtual-function slot: its index in the vtable (byte offset = 8 * index).
#[derive(Clone, Copy, Debug)]
pub struct Slot(pub u32);

impl Slot {
    /// The byte offset in the vtable.
    pub const fn offset(self) -> usize {
        self.0 as usize * 8
    }
}

/// What an instruction at a patch site is (the C library's X4_SITE_* numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SiteKind {
    /// Bytes compared or replaced as they are.
    Other = 0,
    /// mov r64,[rip+d32] of `target` (a global); `modrm` names the register.
    Load = 1,
    /// call rel32 to `target`.
    Call = 2,
    /// call [reg+disp] (a virtual call).
    CallThrough = 3,
    /// jmp rel32 to `target`.
    Jump = 4,
    /// A function's first bytes (an entry hook).
    Entry = 5,
    /// A vtable slot (data: the address of a function).
    Slot = 6,
    /// Other data of the image.
    Data = 7,
    /// A conditional branch.
    Branch = 8,
    /// An instruction with a rip-relative operand to `target`; `modrm` = the offset of its 4 displacement
    /// bytes.
    RipRef = 9,
}

/// A patch site: an instruction of X4's at a 9.00 RVA, its original bytes (empty when they hold a displacement the
/// running build computes), the pinned function that holds it, and what it is.
///
/// The layout of the C `x4_site` (x4/core.h), as `Function` has `x4_function`'s: the C patch library aims a
/// `x4::patch::Site` from this fact and keeps a pointer to it (asserted against C by x4/tests/test_x4_patch.c).
#[repr(C)]
#[derive(Debug)]
pub struct Site {
    /// 9.00 RVA of the instruction.
    pub rva: u32,
    /// The number of original bytes (0: not compared; a displacement computed per build).
    pub(crate) length: u32,
    /// The original bytes in 9.00; null when there are none (C's NULL).
    pub(crate) original: *const u8,
    /// The pinned function holding it, when there is one.
    pub within: Option<&'static Function>,
    /// The 9.00 RVA it refers to (a call's callee, a load's global); 0 none.
    pub target: u32,
    /// What the instruction is.
    pub kind: SiteKind,
    /// A load's ModRM byte (the register); 0 otherwise.
    pub modrm: u8,
}

// SAFETY: a Site is immutable data; its byte pointer points into a 'static slice (`new`).
unsafe impl Sync for Site {}

impl Site {
    /// A fact (generated code only).
    pub const fn new(
        rva: u32,
        original: &'static [u8],
        within: Option<&'static Function>,
        target: u32,
        kind: SiteKind,
        modrm: u8,
    ) -> Self {
        let bytes = if original.is_empty() { core::ptr::null() } else { original.as_ptr() };
        Self { rva, length: original.len() as u32, original: bytes, within, target, kind, modrm }
    }

    /// Its bytes in 9.00 (empty for a displacement computed per build).
    pub const fn original(&self) -> &'static [u8] {
        if self.original.is_null() {
            return &[];
        }
        // SAFETY: built by `new` from a 'static slice of `length` bytes.
        unsafe { core::slice::from_raw_parts(self.original, self.length as usize) }
    }
}
/// A code range [lo, hi) at 9.00 RVAs (a function's body for a stack-walk test).
#[derive(Clone, Copy, Debug)]
pub struct Range {
    /// First byte.
    pub lo: u32,
    /// One past the last byte.
    pub hi: u32,
}

impl Range {
    /// lo <= rva < hi.
    #[inline]
    pub const fn holds(self, rva: u32) -> bool {
        rva >= self.lo && rva < self.hi
    }
}
