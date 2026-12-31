//! The X4 return addresses of an allocation, innermost first: the whole walk once sealed or inside a load effect,
//! and before then for junctions, potential UI instances, action containers and attention parts. Other allocations
//! keep the direct caller.
use x4::{Address, AtomicU64, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{STACK, STACK_BEFORE};
use super::x4_needs::{ACTION_ID, ATTENTION_PART, JUNCTION, LOAD_STACK};

/// Allocations in play or inside a load effect with more than `STACK_BEFORE` frames, the gate's own counted. Those lost their
/// outer end, and what stands there says whether X4 is changing an object's attention: so whose list the number comes from.
/// How many of the gate's frames lie between is another number on each PC. MEASURED (share89-near, step 4): a mission
/// script's cue three signals deep had it on PC 1 and not on PC 2 (READING: by this cut), and they parted. By loading alone
/// it is a PC that is alone near a station (READING, not seen in a game).
static DEEP: AtomicU64 = AtomicU64::new(0);
/// The most frames one had.
static DEEPEST: AtomicU64 = AtomicU64::new(0);

/// See `DEEP` and `DEEPEST`: each PC's own numbers.
pub fn deep() -> [u64; 2] {
    [DEEP.load(Ordering::Relaxed), DEEPEST.load(Ordering::Relaxed)]
}

/// Keep the direct caller when the load stack has no frames inside the image.
fn load_frames(rva: u32, frames: &mut [u32; STACK], walk: impl FnOnce(&mut [u32; STACK]) -> usize) -> usize {
    if matches!(rva, LOAD_STACK | JUNCTION | ACTION_ID | ATTENTION_PART) {
        let n = walk(frames);
        if n != 0 {
            return n;
        }
    }
    frames[0] = rva;
    1
}

/// Keep the direct caller when a component stack has no more frames.
#[test]
fn component_construction_unwinds_and_falls_back_to_the_direct_caller() {
    let mut f = [0; STACK];
    assert_eq!(load_frames(LOAD_STACK, &mut f, |_| 0), 1);
    assert_eq!(f[0], LOAD_STACK);
    assert_eq!(load_frames(LOAD_STACK, &mut f, |_| 3), 3);
    assert_eq!(load_frames(JUNCTION, &mut f, |_| 0), 1);
    assert_eq!(f[0], JUNCTION);
    assert_eq!(load_frames(JUNCTION, &mut f, |_| 2), 2);
    assert_eq!(load_frames(ACTION_ID, &mut f, |_| 4), 4);
    assert_eq!(load_frames(ACTION_ID, &mut f, |_| 0), 1);
    assert_eq!(f[0], ACTION_ID);
    assert_eq!(load_frames(ATTENTION_PART, &mut f, |_| 8), 8);
    assert_eq!(load_frames(ATTENTION_PART, &mut f, |_| 0), 1);
    assert_eq!(f[0], ATTENTION_PART);
    assert_eq!(load_frames(1, &mut f, |_| 9), 1);
    assert_eq!(f[0], 1);
}

/// The whole walk into `frames`; the count of X4's.
fn whole(frames: &mut [u32; STACK]) -> usize {
    let (count, found) = x4::stack::capture_whole(0, frames);
    if found > STACK_BEFORE {
        DEEP.fetch_add(1, Ordering::Relaxed);
        DEEPEST.fetch_max(found as u64, Ordering::Relaxed);
    }
    count
}

/// The frames into `frames`; their count (C's rid_frames_of).
pub fn frames_of(caller: Address, frames: &mut [u32; STACK]) -> usize {
    if STATE.sealed.get() != 0 || c_api::rid_load_effect_depth() != 0 {
        return whole(frames);
    }
    let low = x4::image::address(0).value();
    let high = x4::image::address(x4::image::IMAGE_SPAN).value(); // the running build's own end
    if caller.value() >= low && caller.value() < high {
        let rva = x4::image::rva900_of(caller) as u32;
        return load_frames(rva, frames, whole);
    }
    0
}
