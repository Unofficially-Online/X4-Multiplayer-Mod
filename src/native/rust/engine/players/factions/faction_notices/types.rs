//! Faction notices' own numbers: how many sites, the stub page's layout, the site and reach sizes, the per-thread
//! record.
use x4::Address;

/// The question sites (FNOT_QUESTIONS; their table is C data, c_shared.h).
pub const QUESTIONS: u32 = 20;
/// The post sites (FNOT_POSTS).
pub const POSTS: u32 = 18;
/// The attacked object's question (FNOT_ATTACKED).
pub const ATTACKED: u32 = 19;
/// Its post (FNOT_ATTACKED_POST).
pub const ATTACKED_POST: u32 = 17;
/// Every site, the questions first (FNOT_SITES).
pub const SITES: u32 = QUESTIONS + POSTS;
/// Bytes of one stub on our page: `jmp [rip+0]`, the target, int3 (FNOT_STUB).
pub const STUB_BYTES: u32 = 16;
/// Our page's size (FNOT_PAGE).
pub const PAGE_BYTES: usize = 0x1000;

/// What a question saw, per question and thread (C: fnot_record; 24 bytes, its tail padding explicit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Record {
    /// The object the question was about.
    pub object: Address,
    /// The company (slot) that owns it, 0 none.
    pub company: u32,
    /// The thread's question counter when it was asked.
    pub seq: u32,
    /// 1 when the answer was yes.
    pub yes: u8,
    /// C's tail padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(Record { object, company, seq, yes, pad });
/// The stubs' bytes at the page's start.
pub const STUBS_BYTES: usize = (STUB_BYTES * SITES) as usize;
/// A site must reach our page with this much room in a rel32.
pub const REACH_MARGIN: i64 = 0x1000;
/// Bytes of an inline question (`call [rax+0x1620]`), the most a site has.
pub const INLINE_BYTES: usize = 6;
/// Bytes of a call question or a post (`call rel32`).
pub const CALL_BYTES: u32 = 5;
/// The block one compare-and-swap writes; a site across two is written whole.
pub const BLOCK: u32 = 16;
/// The last slot (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const LAST_SLOT: u32 = 8;
/// `call rel32`.
pub const CALL: u8 = 0xe8;
/// `nop` after a call written over an inline question.
pub const NOP: u8 = 0x90;
/// `int3`, what fills a stub after its jump.
pub const INT3: u8 = 0xcc;
/// `jmp [rip+0]`, a stub's first six bytes (the target follows).
pub const JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
