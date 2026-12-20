//! The wire's size limits (C: core/net/wire/types.h, which C code across the gate uses as array sizes) and the
//! answer of a permit check.

/// Most clients in one permit (C's GATE_CLIENTS_MAX).
pub const CLIENTS_MAX: u32 = 8;
/// Longest blob in lowercase hex characters, 240 bytes, as in the relay (C's GATE_BLOB_HEX_MAX).
pub const BLOB_HEX_MAX: u32 = 480;
/// NGSTATE line buffer in bytes; a real line is at most 649 (C's GATE_STATE_MAX).
pub const STATE_MAX: u32 = 1024;
/// Every permit is shorter than this many bytes; a real one is at most 3,912 (C's GATE_PERMIT_MAX).
pub const PERMIT_MAX: u32 = 8192;
/// Widest protocol-4 permit window in ticks; LOOKAHEAD_MAX in the relay (C's GATE_LOOKAHEAD_MAX).
pub const LOOKAHEAD_MAX: u32 = 8;
/// Widest relay forwarding window k+m in ticks; the relay's FORWARD_MAX (C's GATE_FORWARD_MAX).
pub const FORWARD_MAX: u32 = 32;
/// One blob row as callers store it: the hex text and its 0 (C's `char [GATE_BLOB_HEX_MAX + 1]`).
pub const BLOB_ROW_BYTES: usize = BLOB_HEX_MAX as usize + 1;
/// A protocol-2 command: 8 lowercase hex characters.
pub const COMMAND_HEX: usize = 8;
/// A protocol-2 command as callers store it: the 8 characters and their 0.
pub const COMMAND_ROW_BYTES: usize = COMMAND_HEX + 1;

/// What a permit check answers; C's int answer is `code()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermitAnswer {
    /// 1: every slot's input copied out.
    Copied,
    /// 0: not this permit, or malformed; nothing copied.
    NotThis,
    /// -1: the relay returned another own proposal (stop 56 in the callers); nothing copied.
    OtherProposal,
}

impl PermitAnswer {
    /// C's answer: 1, 0 or -1.
    pub fn code(self) -> i32 {
        match self {
            PermitAnswer::Copied => 1,
            PermitAnswer::NotThis => 0,
            PermitAnswer::OtherProposal => -1,
        }
    }
}

/// The own proposal a protocol-3 permit is checked against (C's `proposal` argument).
#[derive(Clone, Copy, Debug)]
pub enum Proposal<'a> {
    /// C's gate_proposal_any: no own-slot comparison (a joiner's slot before its handover).
    Any,
    /// The own proposal's text: a C string's bytes before its 0.
    Own(&'a [u8]),
}
