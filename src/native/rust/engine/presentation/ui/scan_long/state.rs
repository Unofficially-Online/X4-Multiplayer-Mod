//! What scan long keeps, in C's statics' types (the tests read and write it by its C names through c_api.rs).
//! Owners: the main thread (arming, the slots' steps, the presentation scope); the ring's counters and the
//! presented count are bumped on the frame thread (Interlocked). The armed flag is pilot_stock's (imports).
use core::ffi::c_int;

use x4::{AtomicI64, CText, Cell};

use super::c_api::{Functions, OffsetFn};
use super::types::{PLAYER_SLOTS, Slot};

/// The ring's counts of drawn frames while a charge is between 0 and full (frame thread).
#[repr(C)]
pub struct Ring {
    /// Frames counted.
    pub frames: AtomicI64,
    /// Frames whose shown power moved on from the frame before (display clock).
    pub moved: AtomicI64,
    /// Frames whose shown power stood still.
    pub still: AtomicI64,
    /// Frames whose shown power went back.
    pub back: AtomicI64,
    /// Frames whose power by the step clock moved on.
    pub step_moved: AtomicI64,
    /// Frames whose power by the step clock stood still.
    pub step_still: AtomicI64,
    /// Frames whose power by the step clock went back.
    pub step_back: AtomicI64,
    /// The last counted frame's shown power (-1: none).
    pub last: Cell<f32>,
    /// The last counted frame's power by the step clock (-1: none).
    pub step_last: Cell<f32>,
}

/// What the presentation scope of client k put aside of the canonical player (main thread).
#[repr(C)]
pub struct Saved {
    /// The canonical player's charging byte.
    pub charging: Cell<u8>,
    /// The canonical player's power.
    pub power: Cell<f32>,
    /// X4's charge duration global.
    pub duration: Cell<f32>,
    /// X4's charge start global.
    pub start: Cell<f64>,
    /// A scope is open (1): its leave puts the bytes back.
    pub open: Cell<c_int>,
    /// Scopes entered while the slot charged (frame thread, Interlocked).
    pub presented: AtomicI64,
    /// Slot 1's power X4 had before a ring call (put back after it).
    pub ring_power: Cell<f32>,
}

/// The module's state (C's scl_* statics).
#[repr(C, align(16))]
pub struct State {
    /// Each slot's charge (written at the slot's step; cleared at arming and at the stop).
    pub slots: Cell<[Slot; PLAYER_SLOTS as usize]>,
    /// X4's can-scan test and send (arming fills them; C tests fill stand-ins).
    pub functions: Cell<Functions>,
    /// Pins: 0 unchecked, 1 hold, -1 not this build.
    pub pins_checked: Cell<c_int>,
    /// Charges started.
    pub starts: Cell<u64>,
    /// Scans sent.
    pub sends: Cell<u64>,
    /// Charges lost past the full window.
    pub lost: Cell<u64>,
    /// Charges cancelled by leaving the mode.
    pub cancelled: Cell<u64>,
    /// Presses X4's test (or the duration) refused.
    pub refused: Cell<u64>,
    /// Presses without the scan's resource.
    pub no_resource: Cell<u64>,
    /// Charge sounds started here (this client's own charges).
    pub sound_starts: Cell<u64>,
    /// Of those, the ones X4 gave a voice.
    pub sound_voices: Cell<u64>,
    /// Charge sounds ended with a cancelled charge.
    pub sound_stops: Cell<u64>,
    /// Charges whose ship named no sound.
    pub sound_none: Cell<u64>,
    /// The tick of the last start or send.
    pub last_tick: Cell<u64>,
    /// The last send's power.
    pub last_power: Cell<f32>,
    /// A test's display offset in steps (None: the render's own).
    pub offset_test: Cell<Option<OffsetFn>>,
    /// The ring's frame counts.
    pub ring: Ring,
    /// Why arming failed ("-" when it did not).
    pub why: Cell<CText>,
    /// A test's input delay in game seconds (negative: the session's own).
    pub delay_test: Cell<f64>,
    /// What the presentation scope and a ring call put aside.
    pub saved: Saved,
}

/// The one instance.
pub static STATE: State = State {
    slots: Cell::new([Slot::EMPTY; PLAYER_SLOTS as usize]),
    functions: Cell::new(Functions::NONE),
    pins_checked: Cell::new(0),
    starts: Cell::new(0),
    sends: Cell::new(0),
    lost: Cell::new(0),
    cancelled: Cell::new(0),
    refused: Cell::new(0),
    no_resource: Cell::new(0),
    sound_starts: Cell::new(0),
    sound_voices: Cell::new(0),
    sound_stops: Cell::new(0),
    sound_none: Cell::new(0),
    last_tick: Cell::new(0),
    last_power: Cell::new(0.0),
    offset_test: Cell::new(None),
    ring: Ring {
        frames: AtomicI64::new(0),
        moved: AtomicI64::new(0),
        still: AtomicI64::new(0),
        back: AtomicI64::new(0),
        step_moved: AtomicI64::new(0),
        step_still: AtomicI64::new(0),
        step_back: AtomicI64::new(0),
        last: Cell::new(-1.0),
        step_last: Cell::new(-1.0),
    },
    why: Cell::new(CText::of(c"-")),
    delay_test: Cell::new(-1.0),
    saved: Saved {
        charging: Cell::new(0),
        power: Cell::new(0.0),
        duration: Cell::new(0.0),
        start: Cell::new(0.0),
        open: Cell::new(0),
        presented: AtomicI64::new(0),
        ring_power: Cell::new(0.0),
    },
};
