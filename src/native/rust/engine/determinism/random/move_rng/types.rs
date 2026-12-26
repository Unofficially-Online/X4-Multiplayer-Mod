//! Move RNG's constants and records (C: determinism/random/move_rng/types.h).

/// Rows kept in the Move ring.
pub const MOVE_ROWS: usize = 65536;
/// The seed domain of a Move's word ("X4LMOVER").
pub const DOMAIN: u64 = 0x5834_4c4d_4f56_4552;
/// The kinds with a vtable entry of their own (NPC, SignalLeak).
pub const SITES: usize = 2;
/// Every kind of Move: the two with entries and a Player's.
pub const KINDS: usize = 3;
/// The kind of a Player's Move (players/player_timer.h calls in).
pub const PLAYER: u32 = 2;
/// A body keyed by its runtime ID (no portable ID yet): "RT" in the top bytes.
pub const RUNTIME_TAG: u64 = 0x5254_0000_0000_0000;
/// The runtime ID's bits under the tag.
pub const RUNTIME_MASK: u64 = 0x0000_ffff_ffff_ffff;
/// Rows kept in the body clock's ring.
pub const CLOCK_ROWS: usize = 262144;
/// Notes of the body clock (a power of two: the probe wraps with a mask).
pub const ENTRIES: usize = 4096;
/// Entries of the character -> body map (a power of two).
pub const CHARS: usize = 4096;
/// The body of a character two bodies asked about.
pub const AMBIGUOUS: u64 = u64::MAX;
/// Plays waiting for their body's ask.
pub const PENDING: usize = 64;
/// Steps a play waits at most.
pub const PENDING_TICKS: u64 = 30;
/// Probes of the two hash tables.
pub const PROBES: usize = 16;
/// The multiplier of the tables' hash (the golden ratio's 64 bits).
pub const GOLDEN: u64 = 0x9e37_79b9_7f4a_7c15;
/// The draws of a Move above actor_all's cap (C's UINT32_MAX).
pub const UNKNOWN_DRAWS: u32 = u32::MAX;

/// What X4 asked the clock: the row's `which`.
pub mod ask {
    /// Is the animation still active.
    pub const ACTIVE: u32 = 0;
    /// The remaining time.
    pub const REMAINING: u32 = 1;
    /// The elapsed time.
    pub const ELAPSED: u32 = 2;
    /// X4's remaining time at a play.
    pub const PLAY_REMAINING: u32 = 3;
    /// X4's elapsed time at a play.
    pub const PLAY_ELAPSED: u32 = 4;
    /// A motion's whole length (never a row).
    pub const LENGTH: u32 = 5;
}

/// One Move that drew (C's mrng_row_t), written whole.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct MoveRow {
    /// The tick.
    pub tick: u64,
    /// The body's key (portable ID, fallback or 0).
    pub id: u64,
    /// The parent's portable ID (0: none).
    pub parent: u64,
    /// Generator steps of the Move.
    pub draws: u32,
    /// The kind (0 NPC, 1 SignalLeak, 2 Player).
    pub site: u32,
}
x4::plain_struct!(MoveRow { tick, id, parent, draws, site });

/// One answer or play of the body clock (C's bclk_row_t), written whole.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct ClockRow {
    /// The tick.
    pub tick: u64,
    /// The body's key.
    pub id: u64,
    /// The answer (a flag, or a double's bits).
    pub value: u64,
    /// The motion as X4 passed it (low 32 bits).
    pub motion: u32,
    /// What was asked (`ask`).
    pub which: u32,
}
x4::plain_struct!(ClockRow { tick, id, value, motion, which });

/// One note of the clock (C's bclk_entry_t); the join package copies the table whole.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Entry {
    /// The body's key.
    pub id: u64,
    /// The tick the note was found over (0: running).
    pub over_tick: u64,
    /// The motion key.
    pub motion: u32,
    /// 1 when the slot holds a note.
    pub used: u32,
    /// The simulation's time of the play.
    pub start: f64,
    /// The animation's whole length (-1 or 0: no control, X4 answers).
    pub whole: f64,
    /// 1 when the note was taken from X4's answers, not from a play.
    pub observed: u32,
    /// 1 for a note a join brought that no ask has taken yet.
    pub carried: u32,
    /// The elapsed time X4 answered last for an observed note.
    pub seen: f64,
}
x4::plain_struct!(Entry { id, over_tick, motion, used, start, whole, observed, carried, seen });

/// One character's body (C's bclk_char_t).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct CharacterBody {
    /// The character key.
    pub character: u32,
    /// 1 when the slot holds one.
    pub used: u32,
    /// The body's key (AMBIGUOUS: two bodies asked).
    pub npc: u64,
}
x4::plain_struct!(CharacterBody { character, used, npc });

/// A play outside every Move, waiting for its body (C's bclk_pending_t).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Pending {
    /// The character key.
    pub character: u32,
    /// The motion key.
    pub motion: u32,
    /// 1 while waiting.
    pub used: u32,
    /// C's padding before `tick`.
    pub pad: u32,
    /// The tick of the play.
    pub tick: u64,
    /// The simulation's time of the play.
    pub start: f64,
    /// X4's whole length then (-1: no control).
    pub whole: f64,
}
x4::plain_struct!(Pending { character, motion, used, pad, tick, start, whole });

impl Entry {
    /// An empty slot (C's zero-initialised table).
    pub const ZERO: Entry = Entry {
        id: 0,
        over_tick: 0,
        motion: 0,
        used: 0,
        start: 0.0,
        whole: 0.0,
        observed: 0,
        carried: 0,
        seen: 0.0,
    };
}

impl CharacterBody {
    /// An empty slot.
    pub const ZERO: CharacterBody = CharacterBody { character: 0, used: 0, npc: 0 };
}

impl Pending {
    /// An empty slot.
    pub const ZERO: Pending =
        Pending { character: 0, motion: 0, used: 0, pad: 0, tick: 0, start: 0.0, whole: 0.0 };
}

const _: () = assert!(size_of::<MoveRow>() == 32);
const _: () = assert!(size_of::<ClockRow>() == 32);
const _: () = assert!(size_of::<Entry>() == 56);
const _: () = assert!(size_of::<CharacterBody>() == 16);
const _: () = assert!(size_of::<Pending>() == 40);
