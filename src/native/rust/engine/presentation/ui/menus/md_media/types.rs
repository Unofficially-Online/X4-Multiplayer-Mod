//! The picture table's entry and the table's sizes.
use x4::{Address, Cell};

/// Pictures the table holds (C: MDV_MAX).
pub const PICTURES: usize = 16;
/// Nodes walked in the manager's list at most (C: MDV_LIST_MAX).
pub const LIST_STEPS: u32 = 256;
/// Characters of a cutscene's key compared; X4's keys are shorter (C: MDV_KEY_MAX).
pub const KEY_BYTES: usize = 96;
/// Running cutscenes of one key a start passes at most (C: MDV_SAME_KEY_MAX).
pub const SAME_KEY_MAX: usize = 32;
/// An std::string up to this capacity keeps its characters inside.
pub const INLINE_CAPACITY: u64 = 15;
/// The UI's Lua entries answered here: priority, start, stop, release (C: MDV_UI).
pub const UI_ENTRIES: usize = 4;
/// The manager's start's kind argument for a notification's picture (C passes 2).
pub const START_KIND_NOTIFICATION: i32 = 2;
/// The end reason "ended by the next notification" (C: reason 3).
pub const END_REASON_NEXT_NOTIFICATION: i32 = 3;

/// One started notification's picture (C's mdv_t). The frame thread only: MD frames, the probe's frame, the UI
/// hooks.
#[repr(C)]
pub struct Picture {
    /// X4's notification.
    pub note: Cell<Address>,
    /// Its cutscene descriptor.
    pub desc: Cell<Address>,
    /// The game time its timeout ends; 0 none.
    pub end: Cell<f64>,
    /// The notification's ID.
    pub id: Cell<i32>,
    /// The ID of the cutscene it started.
    pub cutscene: Cell<i32>,
    /// Simulation owner, used to determine which pictures replace each other.
    pub owner: Cell<u32>,
    /// Client that sees the picture, or zero when shared.
    pub show: Cell<u32>,
    /// Its number in the simulation's order of starts.
    pub seq: Cell<u32>,
    /// The entry is taken.
    pub used: Cell<u8>,
    /// Set before raising an answer, so chat and X4 cannot both deliver a single press.
    pub answered: Cell<u8>,
    /// The scope at question creation, independent of the display and the player who presses F.
    pub scope: Cell<u8>,
}
x4::cell_struct!(Picture { note, desc, end, id, cutscene, owner, show, seq, used, answered, scope });

impl Picture {
    /// Slot one and unscoped fleet calls both run on the canonical player.
    pub fn answer_scope(slot: u32, slots: u32) -> u32 {
        if (2..=slots).contains(&slot) { slot } else { 0 }
    }

    /// Return 1 for the first answer, 0 for a missing or repeated question, -1 if opening its scope fails.
    pub fn take_answer(&self, id: i32, enter: impl FnOnce() -> bool) -> i32 {
        if id == 0 || self.answered.get() != 0 {
            return 0;
        }
        if !enter() {
            return -1;
        }
        self.answered.set(1);
        1
    }

    /// A free entry.
    pub const fn new() -> Self {
        Self {
            note: Cell::new(Address::NULL),
            desc: Cell::new(Address::NULL),
            end: Cell::new(0.0),
            id: Cell::new(0),
            cutscene: Cell::new(0),
            owner: Cell::new(0),
            show: Cell::new(0),
            seq: Cell::new(0),
            used: Cell::new(0),
            answered: Cell::new(0),
            scope: Cell::new(0),
        }
    }

    /// Every field back to zero (C's memset of the entry).
    pub fn clear(&self) {
        self.note.set(Address::NULL);
        self.desc.set(Address::NULL);
        self.end.set(0.0);
        self.id.set(0);
        self.cutscene.set(0);
        self.owner.set(0);
        self.show.set(0);
        self.seq.set(0);
        self.used.set(0);
        self.answered.set(0);
        self.scope.set(0);
    }
}
