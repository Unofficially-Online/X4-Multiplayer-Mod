//! What pilot join keeps. Everything runs on the frame/UI thread (the Lua savers, the joiner's first pilot pass);
//! C tests read and set the received tables through c_api.rs.
use x4::{CText, Cell};

use super::types::{
    BLOCK_MAX_BYTES, IDS_MAX, OFD_MAX, OfdEntry, PCTL_WORDS, PILOT_RING_ENTRIES, PK_WORDS, PLAYERS_TEXT_BYTES,
    PilotStaged, SEAT_FLAG_BYTES, SLOTS, SNAP_BYTES, STATE_TEXT_BYTES, STOCK_RING_ENTRIES, STOCK_SCALARS,
    SlotReceived, StockStaged, WHY_TEXT_BYTES,
};

/// The module's state (C's statics of players/slots/pilot_join and its Lua file).
#[repr(C, align(16))]
pub struct State {
    /// The rebuild's long refusal text (pjoin_why_text); written by the rebuild, pointed at by `resume_why`.
    pub why_text: Cell<[u8; WHY_TEXT_BYTES]>,
    /// Each slot's parsed pilot_players line (pjoin_rx; index = slot number); written by the parse.
    pub received: Cell<[SlotReceived; SLOTS + 1]>,
    /// Slots with a player to rebuild, bit k-1 (pjoin_rx_mask); written by the parse.
    pub received_mask: Cell<u32>,
    /// The session's slot mask as the line gave it (pjoin_rx_slots); written by the parse.
    pub session_mask: Cell<u32>,
    /// pjoin_resumed: never written (kept as C keeps it).
    pub resumed: Cell<i32>,
    /// Why the last resume refused, "resumed" or "-" (pjoin_resume_why); also written by pilot_join_modules (C).
    pub resume_why: Cell<CText>,
    /// Slot ships a joiner took from the session (pjoin_ships_adopted); counted by pilot_join_modules (C).
    pub ships_adopted: Cell<u32>,
    /// Each slot's seat flags, 16 bytes per slot (pjoin_seat_flags[9][16]); packed at the save, read at the resume.
    pub seat_flags: Cell<[u8; (SLOTS + 1) * SEAT_FLAG_BYTES]>,
    /// Each slot's three P_k words (pjoin_pk_fields[9][3], C's bytes); packed at the save.
    pub pk_fields: Cell<[u8; (SLOTS + 1) * PK_WORDS * 8]>,
    /// Each slot's carried flag and controller words (pjoin_pctl[9][103], C's bytes); packed at the save.
    pub pctl: Cell<[u8; (SLOTS + 1) * (PCTL_WORDS + 1) * 8]>,
    /// Each slot controller's first bytes before [0] and after [1] the resume wrote them (pjoin_snap).
    pub snap: [[Cell<[u8; SNAP_BYTES]>; SLOTS + 1]; 2],
    /// 1 when the snapshot was read (pjoin_snap_ok).
    pub snap_ok: Cell<[[i32; SLOTS + 1]; 2]>,
    /// The stock path's scalars at the save (pjoin_stock_scalars[16], C's bytes).
    pub stock_scalars: Cell<[u8; STOCK_SCALARS * 8]>,
    /// The stock rings' entries after T (pjoin_pstk_ring); packed at the save, parsed on the joiner.
    pub stock_ring: Cell<[[StockStaged; STOCK_RING_ENTRIES]; SLOTS]>,
    /// The pilot ring's entries after T (pjoin_pilot_ring); packed at the save, parsed on the joiner.
    pub pilot_ring: Cell<[PilotStaged; PILOT_RING_ENTRIES]>,
    /// A seat's store with its pointers made portable (pjoin_tables_state's first `portable`).
    pub portable_store: Cell<[u8; BLOCK_MAX_BYTES]>,
    /// A first store with its pointers made portable (pjoin_tables_state's second `portable`).
    pub portable_first: Cell<[u8; BLOCK_MAX_BYTES]>,
    /// The parsed pilot_state's tick T (pjoin_tables_t).
    pub tables_tick: Cell<u64>,
    /// Each slot's received store (pjoin_store_rx).
    pub store_received: Cell<[[u8; BLOCK_MAX_BYTES]; SLOTS + 1]>,
    /// Each slot's received first store (pjoin_first_rx).
    pub first_received: Cell<[[u8; BLOCK_MAX_BYTES]; SLOTS + 1]>,
    /// Each received store's bytes, 0 none (pjoin_store_rx_len).
    pub store_received_bytes: Cell<[u32; SLOTS + 1]>,
    /// Each received first store's bytes, 0 none (pjoin_first_rx_len).
    pub first_received_bytes: Cell<[u32; SLOTS + 1]>,
    /// Each slot's packed offer discovery memory entries (pjoin_ofd).
    pub ofd: Cell<[[OfdEntry; OFD_MAX]; SLOTS + 1]>,
    /// Each slot's packed offer discovery entry count (pjoin_ofd_count).
    pub ofd_count: Cell<[u32; SLOTS + 1]>,
    /// Each slot's received offer discovery memory entries (pjoin_ofd_rx).
    pub ofd_received: Cell<[[OfdEntry; OFD_MAX]; SLOTS + 1]>,
    /// Each slot's received offer discovery entry count (pjoin_ofd_rx_count).
    pub ofd_received_count: Cell<[u32; SLOTS + 1]>,
    /// The pilot_state line on the joiner (pjoin_state_text).
    pub state_text: Cell<[u8; STATE_TEXT_BYTES]>,
    /// gate.pilot_players_state's text (lua_pilot_players_state's static out).
    pub players_out: Cell<[u8; PLAYERS_TEXT_BYTES]>,
    /// gate.pilot_join_state's text (lua_pilot_join_state's static out).
    pub tables_out: Cell<[u8; STATE_TEXT_BYTES]>,
}

/// The one state.
pub static STATE: State = State {
    why_text: Cell::new([0; WHY_TEXT_BYTES]),
    received: Cell::new([SlotReceived::ZERO; SLOTS + 1]),
    received_mask: Cell::new(0),
    session_mask: Cell::new(0),
    resumed: Cell::new(0),
    resume_why: Cell::new(CText::of(c"-")),
    ships_adopted: Cell::new(0),
    seat_flags: Cell::new([0; (SLOTS + 1) * SEAT_FLAG_BYTES]),
    pk_fields: Cell::new([0; (SLOTS + 1) * PK_WORDS * 8]),
    pctl: Cell::new([0; (SLOTS + 1) * (PCTL_WORDS + 1) * 8]),
    snap: [const { [const { Cell::new([0; SNAP_BYTES]) }; SLOTS + 1] }; 2],
    snap_ok: Cell::new([[0; SLOTS + 1]; 2]),
    stock_scalars: Cell::new([0; STOCK_SCALARS * 8]),
    stock_ring: Cell::new([[StockStaged::ZERO; STOCK_RING_ENTRIES]; SLOTS]),
    pilot_ring: Cell::new([PilotStaged::ZERO; PILOT_RING_ENTRIES]),
    portable_store: Cell::new([0; BLOCK_MAX_BYTES]),
    portable_first: Cell::new([0; BLOCK_MAX_BYTES]),
    tables_tick: Cell::new(0),
    store_received: Cell::new([[0; BLOCK_MAX_BYTES]; SLOTS + 1]),
    first_received: Cell::new([[0; BLOCK_MAX_BYTES]; SLOTS + 1]),
    store_received_bytes: Cell::new([0; SLOTS + 1]),
    first_received_bytes: Cell::new([0; SLOTS + 1]),
    ofd: Cell::new([[OfdEntry::ZERO; OFD_MAX]; SLOTS + 1]),
    ofd_count: Cell::new([0; SLOTS + 1]),
    ofd_received: Cell::new([[OfdEntry::ZERO; OFD_MAX]; SLOTS + 1]),
    ofd_received_count: Cell::new([0; SLOTS + 1]),
    state_text: Cell::new([0; STATE_TEXT_BYTES]),
    players_out: Cell::new([0; PLAYERS_TEXT_BYTES]),
    tables_out: Cell::new([0; STATE_TEXT_BYTES]),
};

/// IDS_MAX as the parse compares it (C's PJOIN_IDS_MAX is unsigned).
pub const IDS_MAX_U32: u32 = IDS_MAX as u32;
