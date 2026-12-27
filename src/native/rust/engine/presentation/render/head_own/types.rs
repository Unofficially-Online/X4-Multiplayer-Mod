//! The modes, the near page's layout, the walks' bound and the types of X4's two vtable calls on a camera link.
use core::ffi::c_int;

use x4::Address;

/// Not armed: X4 makes and drops heads as it does (HOWN_OFF).
pub const MODE_OFF: c_int = 0;
/// A head only for this client's own player (HOWN_ON).
pub const MODE_ON: c_int = 1;
/// Counts what it would skip or keep; X4 does as it does (HOWN_OBSERVE).
pub const MODE_OBSERVE: c_int = 2;
/// Added to a mode: the teleport's two resets stay X4's (native_gate_head_own_teleport=false; HOWN_TELE_OFF).
pub const TELE_OFF: c_int = 4;
/// The near page's size (pilot_stock_view's PVIEW_PAGE: the pages pslot_alloc_page hands out).
pub const PAGE_BYTES: usize = 4096;
/// Where the head maker's stub sits on the page (HOWN_MAKE_STUB).
pub const MAKE_STUB: u32 = 0x00;
/// Where the maker's trampoline sits: X4's first instruction, then the jump back (HOWN_MAKE_TRAMPOLINE).
pub const MAKE_TRAMPOLINE: u32 = 0x20;
/// Where the head drop's stub sits (HOWN_DROP_STUB).
pub const DROP_STUB: u32 = 0x40;
/// The length of an entry's `jmp rel32` and of X4's bytes it covers.
pub const PATCH_BYTES: usize = 5;
/// The walks' bound over a camera's links: a guard against a loop and nothing else (HOWN_LINKS). X4's own walks have
/// none, and the shakes of a long fight stand in front of the head by the hundred.
pub const LINKS: u32 = 0x1_0000;
/// The longest pin another module may ask to see through our jumps (HOWN_DROP_SIZE + 0x100).
pub const PIN_VIEW_BYTES: usize = 0x17f;
/// The status row's head list's room (`char heads[40]`).
pub const HEADS_BYTES: usize = 40;

/// X4's IsOfClass(link, class) on a camera link (vtable slot IS_OF_CLASS): 1 when the link is of the class.
pub type IsOfClass = extern "C" fn(Address, c_int) -> u8;
/// X4's next link of a camera link (vtable slot NEXT).
pub type NextLink = extern "C" fn(Address) -> Address;
