//! Faction present's own numbers: the entries' places on pilot_slots' near page, the head sizes, the limits.

/// The near page's size (pilot_stock_view's PVIEW_PAGE: pilot_slots' page).
pub const PAGE_BYTES: usize = 4096;
/// The "known to" entry's jump to its wrapper (FPRES_KNOWN_STUB).
pub const KNOWN_STUB: u32 = 0x580;
/// Its trampoline: the test for all, its short jump as a near one, then on (FPRES_KNOWN_TRAMPOLINE).
pub const KNOWN_TRAMPOLINE: u32 = 0x5e0;
/// The "info unlocked" entry's jump to its wrapper (FPRES_INFO_STUB).
pub const INFO_STUB: u32 = 0x5a0;
/// Its trampoline: the first two instructions, then on (FPRES_INFO_TRAMPOLINE).
pub const INFO_TRAMPOLINE: u32 = 0x5c0;
/// The character lookup's jump to its wrapper (FPRES_CAST_STUB).
pub const CAST_STUB: u32 = 0x600;
/// Its trampoline: the first instruction, then on (FPRES_CAST_TRAMPOLINE).
pub const CAST_TRAMPOLINE: u32 = 0x620;
/// The UI player faction's tail jump to its wrapper, after the media conversation's stub (FPRES_UI_OWNER_STUB).
pub const UI_OWNER_STUB: u32 = 0x9a0;
/// The UI hostility test's entry jump to its wrapper, after the fade trampoline (FPRES_HOSTILE_STUB).
pub const HOSTILE_STUB: u32 = 0x160;
/// Its trampoline: the first instruction, then on; after the speech first walk (FPRES_HOSTILE_TRAMPOLINE).
pub const HOSTILE_TRAMPOLINE: u32 = 0xa20;
/// The relation answer's entry jump to its wrapper, on faction present's own page: the slots' page has no room left
/// (FPRES_TARGET_STUB).
pub const TARGET_STUB: u32 = 0x00;
/// Its trampoline on that page: the first instructions, then on (FPRES_TARGET_TRAMPOLINE).
pub const TARGET_TRAMPOLINE: u32 = 0x20;
/// The relation answer's first instructions the trampoline holds: push rbp; push rsi; push rdi; push r14; the entry
/// jump takes the first five bytes (FPRES_TARGET_HEAD).
pub const TARGET_HEAD: usize = 6;
/// The bytes the entry jump replaces (a `jmp rel32`).
pub const JUMP_BYTES: usize = 5;
/// The bytes of the "known to" and "info" heads as studied (two instructions).
pub const LONG_HEAD_BYTES: usize = 6;
/// The bytes of the "known to" head the trampoline copies before its rewritten jump (`cmp byte [rcx+0x72],0`).
pub const KNOWN_TEST_BYTES: usize = 4;
/// The bytes of the rewritten jump: `jne rel32`.
pub const NEAR_JNE_BYTES: usize = 6;
/// The most bytes one pin of the lookup compares.
pub const PIN_BYTES: usize = 9;
/// The last slot (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const LAST_SLOT: u32 = 8;
/// Our limit on the tree walk's depth (FPRES_DEPTH).
pub const TREE_DEPTH: u32 = 64;
/// Below this an X4 string keeps its text inline (its capacity is 15).
pub const SHORT_TEXT: u64 = 16;
/// The id prefix of this session's pool factions (x4lan_player<k>).
pub const POOL_PREFIX: &[u8] = b"x4lan_player";
/// The faction X4's UI asks for by name.
pub const PLAYER_ID: &[u8] = b"player";
/// Our limit on the walk up from a discovering ship to its cluster.
pub const DISCOVER_DEPTH: u32 = 16;
/// Company vision's stub for X4's source test at the owner update, on its own near page.
pub const SOURCE_STUB: u32 = 0x00;
/// Company vision's stub for the live-view entry's SetKnown call.
pub const CREDIT_STUB: u32 = 0x20;
/// Company vision's stub for the live-view test's entry.
pub const VIEW_STUB: u32 = 0x40;
/// The live-view test's trampoline: its first two instructions, then on.
pub const VIEW_TRAMPOLINE: u32 = 0x60;
/// Company vision's stub for X4's owner test in Zone and Sector slot 129 (an object entered the space).
pub const SPACE_STUB: u32 = 0x80;
/// The bytes of company vision's page written (the rest stays int3).
pub const VISION_WRITTEN: u32 = 0xa0;
/// The bytes of the SetKnown call through the vtable at the live-view entry (`call [rax+disp32]`).
pub const CREDIT_CALL_BYTES: usize = 6;
/// `nop`, after our 5-byte call in the 6 bytes of the SetKnown call.
pub const NOP: u8 = 0x90;
/// `State::pictures`: the station table's entry for "has a snapshot" is X4's.
pub const PICTURES_X4S: u32 = 0;
/// It is ours: in a company's own view a snapshot counts only when the company knows the station.
pub const PICTURES_KNOWN: u32 = 1;
/// Something else stood there: X4's answers.
pub const PICTURES_REFUSED: u32 = 2;
/// It is ours and counts alone (X4MP_VISION_PICTURES=0).
pub const PICTURES_COUNTED: u32 = 3;
/// The companies company vision keeps apart: slot k's company is k (1 = the player faction).
pub const COMPANIES: usize = LAST_SLOT as usize;
/// The "seen" table's places (objects seen by some company's source; a power of two).
pub const SEEN_SLOTS: usize = 1 << 17;
/// The source table's places (assets that are a company's radar source; a power of two).
pub const SOURCE_SLOTS: usize = 1 << 14;
/// The live test's cache: the most sectors and clusters one company's sources are counted in.
pub const COVER_MAX: usize = 256;
/// The most places one lookup probes before it gives up (the table counts it as full).
pub const PROBE_LIMIT: usize = 64;
/// Fibonacci hashing's multiplier for a runtime ID.
pub const HASH_MUL: u64 = 0x9e37_79b9_7f4a_7c15;
/// A stamp is fresh for this many seconds of ticks (the radar renews a contact about every second).
pub const FRESH_SECONDS: u32 = 3;
/// A known set's component: the object or space the set belongs to (known_set +0x60).
pub const KNOWN_SET_COMPONENT: usize = 0x60;
