//! Who posted a warp: the WarpEvent constructor runs through our entry (any thread), which notes the
//! event's poster (tick, call site, thread class) in a table by the event's address; the dispatch takes the
//! note once. An event constructed inline finds no note, or another address's.
use x4::c::Opaque;
use x4::thunk::Slot;
use x4::{Address, Ordering, gate, image, lockstep};

use super::state::STATE;
use super::types::{CTOR_THUNK, CtorFn, FRAME_SITE, IMAGE_END, POSTERS, Poster, SITE_OUTSIDE};
use super::{c_api, frame_note, passage_note};

/// The constructor through the thunk's copied prologue (C's `thunk + WR_CTOR_THUNK`).
const CTOR_SLOT: Slot = Slot::at(CTOR_THUNK);

/// The poster table's slot of an event's address (C's wr_poster_slot).
pub fn poster_slot(event: usize) -> u32 {
    (lockstep::mix(event as u64) & (POSTERS as u64 - 1)) as u32
}

/// The call site's 9.00 RVA when `ret` lies in the image, else SITE_OUTSIDE.
fn site_of(ret: usize) -> u32 {
    let rva = image::rva900_of(Address::new(ret));
    if ret >= image::base() as usize && rva < IMAGE_END { rva as u32 } else { SITE_OUTSIDE }
}

/// The constructor `original` ran for its caller whose return address is `ret`; while armed, its poster
/// is noted, and at the gate poster's site also its frame (C's wr_construct_run). Any thread.
#[allow(clippy::too_many_arguments)]
pub fn construct_run(
    original: CtorFn,
    ret: usize,
    event: Opaque,
    space: Opaque,
    transform: Opaque,
    record: Opaque,
    a: u8,
    b: u8,
) -> Opaque {
    let result = original(event, space, transform, record, a, b);
    if !event.is_null() && STATE.active.load(Ordering::SeqCst) != 0 {
        let poster = Poster {
            event: event.value(),
            tick: gate::tick(),
            site: site_of(ret),
            thread: c_api::path_thread_class() as u8,
            pad: [0; 3],
        };
        let slot = poster_slot(event.value()) as usize;
        STATE.poster_lock.with_exclusive(|| STATE.posters.set_at(slot, poster));
        STATE.constructed.fetch_add(1, Ordering::SeqCst);
        passage_note::begun(event.value(), Address::new(transform.value()));
        if poster.site == FRAME_SITE {
            frame_note::note(event.value(), Address::new(transform.value()));
        }
    }
    result
}

/// The body of the constructor's entry: `ret` is the native caller's return address (C's wr_construct_c,
/// entered by jumps so its return address stays the caller's).
pub extern "C" fn construct(
    event: Opaque,
    space: Opaque,
    transform: Opaque,
    record: Opaque,
    a: u8,
    b: u8,
    ret: Address,
) -> Opaque {
    let original = match STATE.ctor_override.get() {
        Some(test) => test,
        None => CTOR_SLOT.original::<CtorFn>().expect("warp_rng: the constructor's thunk slot"),
    };
    construct_run(original, ret.value(), event, space, transform, record, a, b)
}

/// The dispatch takes its event's note (none: zero; C's wr_take_poster).
pub fn take_poster(event: usize) -> Poster {
    if event == 0 {
        return Poster::ZERO;
    }
    let slot = poster_slot(event) as usize;
    STATE.poster_lock.with_exclusive(|| {
        let poster = STATE.posters.at(slot);
        if poster.event != event {
            return Poster::ZERO;
        }
        STATE.posters.set_at(slot, Poster::ZERO);
        poster
    })
}
