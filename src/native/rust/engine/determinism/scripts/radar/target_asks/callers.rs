//! Whose call leads to an order (`orders`), and what the order is about.
//!
//! When a thing is hung on another one or taken off it, X4 orders the copies of the one it hangs on (`CHANGE_PARENT`,
//! 0x3d7010): the order names the ship, not the marker, the effect or the camera anchor. That one stands in a register
//! of `CHANGE_PARENT`'s frame, which the walk up the stack restores.
//! History: docs/native/history/target_asks.md
use x4::data::component::proposed::function::CHANGE_PARENT;
use x4::guard::{self, Filter, FrameWalk};
use x4::{Address, Register, image, stack};

/// So many callers are kept, the nearest first.
pub(super) const CALLERS: usize = 6;
/// So many frames are looked at for them; the first few are ours.
const WINDOW: usize = 14;
/// So many are walked with their registers, as far as `CHANGE_PARENT` at most.
const FRAMES: usize = 10;

/// X4's return addresses (9.00) on the way to the function that asks here (any thread).
#[inline(never)]
pub(super) fn way_here() -> [u32; CALLERS] {
    let mut frames = [0u32; WINDOW];
    let found = stack::capture_rvas(0, &mut frames).min(CALLERS);
    core::array::from_fn(|n| if n < found { frames[n] } else { 0 })
}

/// Whether an order comes from there.
pub(super) fn is_change_parent(caller: u32) -> bool {
    (CHANGE_PARENT.rva..CHANGE_PARENT.rva + CHANGE_PARENT.size).contains(&caller)
}

/// What `CHANGE_PARENT` hangs on or takes off, when it is the nearest of X4's functions; null: not known.
#[inline(never)]
pub(super) fn thing_here() -> Address {
    let walk = FrameWalk::here();
    guard::catch(Filter::AccessViolation, move || thing_above(walk)).unwrap_or(Address::NULL)
}

/// Up from `walk` to X4's first frame.
fn thing_above(mut walk: FrameWalk) -> Address {
    for _ in 0..FRAMES {
        if !walk.step_by_table() || walk.rip() == 0 {
            break;
        }
        if let Some(at) = in_x4(walk.rip()) {
            let is_there = is_change_parent(at);
            return if is_there {
                Address::new(walk.register(Register::R14) as usize)
            } else {
                Address::NULL
            };
        }
    }
    Address::NULL
}

/// The 9.00 address of `place` in X4's code; None: it is not X4's.
fn in_x4(place: u64) -> Option<u32> {
    let base = image::base() as u64;
    let at = image::rva900(place.checked_sub(base)? as usize);
    (at < image::IMAGE_SPAN as usize).then_some(at as u32)
}
