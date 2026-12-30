//! What player settings keeps: each slot's faction and table, X4's functions, the hooks and their page, the swap
//! of X4's player's fields, the stage texts and the counters. Arming and the scopes run on the UI thread, the pass
//! on the frame thread between frames; X4's readers read the slots and the swap from any thread.
use core::ffi::c_char;

use x4::c::Opaque;
use x4::{Address, AtomicI64, CText, Cell, Ordering};

use super::c_api::Functions;
use super::types::{BLOCK, DEPTH, ENTRY_BYTES, HOOKS, ID_MAX, PLAYER_SLOTS};

/// A slot's faction and table (C's pss_slot_t): the pass writes it on the frame thread, X4's readers read it.
#[repr(C, align(16))]
pub struct SlotTable {
    /// The slot's values of the canonical player's fields, at their block offsets.
    pub values: Cell<[u8; BLOCK]>,
    /// The owner of the slot's ship (the pass, every client the same); NULL none.
    pub faction: Cell<Opaque>,
    /// Its faction is known and not the player faction: the readers answer the table.
    pub used: Cell<i32>,
    /// The table holds values.
    pub filled: Cell<i32>,
}
x4::cell_struct!(SlotTable { values, faction, used, filled });

impl SlotTable {
    /// An empty slot.
    pub const fn new() -> Self {
        Self {
            values: Cell::new([0; BLOCK]),
            faction: Cell::new(Opaque::NULL),
            used: Cell::new(0),
            filled: Cell::new(0),
        }
    }
}

/// The swap of the canonical player's fields (UI thread only; a stack: the view inside the presentation).
#[repr(C, align(16))]
pub struct Swap {
    /// X4's player's own bytes of every region while a scope holds a slot's (pss_saved).
    pub saved: Cell<[u8; BLOCK]>,
    /// The slot whose values the player's fields hold, 0 none (pss_swap_slot; the readers read it).
    pub slot: Cell<u32>,
    /// Open scopes (pss_swap_depth).
    pub depth: Cell<u32>,
    /// The presentation scope is open (pss_present_on).
    pub present_on: Cell<u32>,
    /// Each open scope's kind (pss_swap_kind).
    pub kind: Cell<[u8; DEPTH]>,
    /// Each open scope set the cover (pss_swap_covered).
    pub covered: Cell<[u8; DEPTH]>,
    /// The player object the scope swapped, null none (pss_swap_player).
    pub player: Cell<Address>,
    /// The player's cover faction before the scope set it (pss_saved_cover).
    pub saved_cover: Cell<Address>,
    /// The cover the scope set (pss_cover_faction).
    pub cover_faction: Cell<Address>,
    /// A scope holds the cover (pss_cover_on).
    pub cover_on: Cell<i32>,
}

/// The status row's counters (interlocked).
pub struct Counters {
    /// Scopes entered by kind (pss_swaps).
    pub swaps: [AtomicI64; 4],
    /// UI scopes whose changes were refused (pss_refused).
    pub refused: AtomicI64,
    /// Reads answered from a slot's table: paint, clothing, illegal (pss_reads_slot).
    pub reads_slot: [AtomicI64; 3],
    /// Reads of the player faction inside a scope (pss_reads_player).
    pub reads_player: [AtomicI64; 3],
    /// Reads left to X4's own answer (pss_reads_stock).
    pub reads_stock: [AtomicI64; 3],
    /// Getter arguments rewritten (pss_rewrites).
    pub rewrites: AtomicI64,
    /// Getter arguments left as they are: the names are exchanged (pss_exchanged).
    pub exchanged: AtomicI64,
    /// Tables filled (pss_fills).
    pub fills: AtomicI64,
    /// Wares pushed into filled tables (pss_fill_wares).
    pub fill_wares: AtomicI64,
    /// Scopes refused (pss_swap_refused).
    pub swap_refused: AtomicI64,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions the module calls (set at arming from the image; C tests set fakes) (pss_fn).
    pub functions: Cell<Functions>,
    /// Each slot's faction and table, slots 0..N (pss_slots).
    pub slots: [SlotTable; PLAYER_SLOTS + 1],
    /// Armed (pss_armed; UI thread).
    pub armed: Cell<i32>,
    /// The hooks are in (pss_installed; frame thread).
    pub installed: Cell<i32>,
    /// The pins: 0 unchecked, 1 as pinned, -1 not (pss_pins_checked).
    pub pins_checked: Cell<i32>,
    /// Every entry is X4's again (pss_restored).
    pub restored: Cell<i32>,
    /// A bit per hook: its entry holds our jump (pss_done).
    pub done: Cell<u32>,
    /// The stubs' near page, null none (pss_page; C's search, kept in C, finds it).
    pub page: Cell<Address>,
    /// Each entry's first bytes as ours (pss_patched).
    pub patched: Cell<[[u8; ENTRY_BYTES]; HOOKS as usize]>,
    /// The stage (pss_stage).
    pub stage: Cell<CText>,
    /// The first failure's reason (pss_why).
    pub why: Cell<CText>,
    /// Why arming refused (pss_arm_why).
    pub arm_why: Cell<CText>,
    /// The region whose UI change was refused last (pss_refused_region).
    pub refused_region: Cell<CText>,
    /// This client's slot faction's ID for the getters' "player", NUL-terminated (pss_own_id; the Lua surface).
    pub own_id: Cell<[c_char; ID_MAX + 1]>,
    /// The refused pin's reason text that arm_why points at (pss_arm's pin_why).
    pub pin_why: Cell<[u8; 40]>,
    /// The swap of the canonical player's fields.
    pub swap: Swap,
    /// The status row's counters.
    pub counters: Counters,
}

/// A counter's start value.
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The one state.
pub static STATE: State = State {
    functions: Cell::new(Functions::NONE),
    slots: [const { SlotTable::new() }; PLAYER_SLOTS + 1],
    armed: Cell::new(0),
    installed: Cell::new(0),
    pins_checked: Cell::new(0),
    restored: Cell::new(1),
    done: Cell::new(0),
    page: Cell::new(Address::new(0)),
    patched: Cell::new([[0; ENTRY_BYTES]; HOOKS as usize]),
    stage: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
    arm_why: Cell::new(CText::of(c"-")),
    refused_region: Cell::new(CText::of(c"-")),
    own_id: Cell::new([0; ID_MAX + 1]),
    pin_why: Cell::new([0; 40]),
    swap: Swap {
        saved: Cell::new([0; BLOCK]),
        slot: Cell::new(0),
        depth: Cell::new(0),
        present_on: Cell::new(0),
        kind: Cell::new([0; DEPTH]),
        covered: Cell::new([0; DEPTH]),
        player: Cell::new(Address::new(0)),
        saved_cover: Cell::new(Address::new(0)),
        cover_faction: Cell::new(Address::new(0)),
        cover_on: Cell::new(0),
    },
    counters: Counters {
        swaps: [ZERO; 4],
        refused: ZERO,
        reads_slot: [ZERO; 3],
        reads_player: [ZERO; 3],
        reads_stock: [ZERO; 3],
        rewrites: ZERO,
        exchanged: ZERO,
        fills: ZERO,
        fill_wares: ZERO,
        swap_refused: ZERO,
    },
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, Ordering::SeqCst);
}

/// A counter's value as C's plain read of a volatile LONG64.
pub fn count(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::Relaxed)
}

/// A counter back to 0 (arming's memset).
pub fn clear(counter: &AtomicI64) {
    counter.store(0, Ordering::Relaxed);
}
