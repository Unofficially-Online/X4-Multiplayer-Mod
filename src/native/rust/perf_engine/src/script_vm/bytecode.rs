//! Compact register bytecode instruction set and fixed-capacity `Program<CODE>` container.
//! Supports transparent `FallbackNative` hand-back to X4's VM for rare or modded scripts.
use super::value::Val;

/// Maximum inline constants carried by one compiled `Program`.
pub const MAX_CONSTS: usize = 32;

/// Register VM opcode lowered from hot AI/MD script blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Load constant pool entry `imm` into `dst`.
    LoadConst {
        /// Destination register index (`0..16`).
        dst: u8,
        /// Constant pool index (`0..MAX_CONSTS`).
        imm: u16,
    },
    /// Read entity's frozen blackboard key into `dst`.
    LoadBlackboard {
        /// Destination register index.
        dst: u8,
        /// Blackboard key ID.
        key: u32,
    },
    /// Emit a deferred blackboard write for `key` from `src` (visible after barrier commit).
    StoreBlackboard {
        /// Blackboard key ID.
        key: u32,
        /// Source register index.
        src: u8,
    },
    /// `dst = lhs + rhs`.
    Add {
        /// Destination register index.
        dst: u8,
        /// Left operand register index.
        lhs: u8,
        /// Right operand register index.
        rhs: u8,
    },
    /// `dst = lhs - rhs`.
    Sub {
        /// Destination register index.
        dst: u8,
        /// Left operand register index.
        lhs: u8,
        /// Right operand register index.
        rhs: u8,
    },
    /// `dst = lhs * rhs`.
    Mul {
        /// Destination register index.
        dst: u8,
        /// Left operand register index.
        lhs: u8,
        /// Right operand register index.
        rhs: u8,
    },
    /// `dst = Bool(lhs < rhs)`.
    CmpLt {
        /// Destination register index.
        dst: u8,
        /// Left operand register index.
        lhs: u8,
        /// Right operand register index.
        rhs: u8,
    },
    /// `dst = Bool(lhs == rhs)`.
    CmpEq {
        /// Destination register index.
        dst: u8,
        /// Left operand register index.
        lhs: u8,
        /// Right operand register index.
        rhs: u8,
    },
    /// Unconditional jump to instruction `target`.
    Jump {
        /// Absolute bytecode instruction index.
        target: u16,
    },
    /// Conditional jump to `target` when `cond` is falsy.
    JumpIfFalse {
        /// Condition register index.
        cond: u8,
        /// Absolute bytecode instruction index.
        target: u16,
    },
    /// Query distance from the executing entity to the entity RID in `other_reg` against the frozen snapshot.
    QueryDistance {
        /// Destination register receiving `Val::Float(distance)` or `Val::Null`.
        dst: u8,
        /// Register holding the target `Val::EntityRid`.
        other_reg: u8,
    },
    /// Query nearest matching ship within `range_reg` meters in the entity's sector (`<find_ship>`).
    FindShip {
        /// Destination register receiving `Val::EntityRid(rid)` or `Val::Null`.
        dst: u8,
        /// Register holding maximum search distance in meters (`Val::Float` or `Val::Int`).
        range_reg: u8,
        /// Entity category bitmask (`0` matches all ships).
        mask: u32,
    },
    /// Query best matching trade offer for `(ware_id, is_buy)` meeting `min_amount_reg` (`<find_trade_offer>`).
    FindTradeOffer {
        /// Destination register receiving `Val::EntityRid(offer_rid)` or `Val::Null`.
        dst: u8,
        /// Dense ware identifier.
        ware_id: u16,
        /// Offer side (`0` = sell, `1` = buy).
        is_buy: u8,
        /// Register holding minimum ware amount (`Val::Int`).
        min_amount_reg: u8,
    },
    /// Emit a deferred `IssueOrder` effect using order tag in `order_reg` and target RID in `target_reg`.
    SetOrder {
        /// Register holding `Val::OrderTag` (or non-negative `Val::Int`).
        order_reg: u8,
        /// Register holding `Val::EntityRid` (or `Val::Null` for no target).
        target_reg: u8,
    },
    /// Emit a deferred `SignalEntity` effect to `target_reg` carrying `signal_id` and `payload_reg`.
    SignalObject {
        /// Register holding target `Val::EntityRid`.
        target_reg: u8,
        /// Signal identifier.
        signal_id: u32,
        /// Register holding payload `Val`.
        payload_reg: u8,
    },
    /// Suspend execution for `ticks_reg` ticks (emits `ScheduleWake` and yields).
    WaitTicks {
        /// Register holding `Val::Int` ticks to wait.
        ticks_reg: u8,
    },
    /// Draw a per-entity deterministic random integer keyed on `(tick, entity_rid, pc, salt)`.
    DrawRng {
        /// Destination register receiving non-negative `Val::Int`.
        dst: u8,
        /// Per-site salt distinguishing multiple draws.
        salt: u32,
    },
    /// Hand this entity's unported or modded script back to X4's native VM at the serial tail of the pass.
    FallbackNative {
        /// Reason code identifying the unported opcode or mod extension.
        reason: u16,
    },
    /// Yield cleanly for the remainder of the current tick.
    Yield,
}

/// Borrowed view of a compiled program independent of its const-generic capacity.
#[derive(Clone, Copy, Debug)]
pub struct ProgramRef<'a> {
    /// Instruction stream.
    pub ops: &'a [Op],
    /// Constant table.
    pub consts: &'a [Val],
}

impl<'a> ProgramRef<'a> {
    /// Read constant `index`, returning `Val::Null` if out of bounds.
    pub const fn const_at(&self, index: u16) -> Val {
        if (index as usize) < self.consts.len() { self.consts[index as usize] } else { Val::Null }
    }
}

/// Fixed-capacity compiled register bytecode program (`no_std`, zero allocation).
#[derive(Clone, Copy, Debug)]
pub struct Program<const CODE: usize> {
    /// Instruction storage.
    ops: [Op; CODE],
    /// Number of populated instructions.
    len: usize,
    /// Constant pool storage.
    consts: [Val; MAX_CONSTS],
    /// Number of populated constants.
    const_len: usize,
}

impl<const CODE: usize> Program<CODE> {
    /// Create an empty program.
    pub const fn new() -> Self {
        Self { ops: [Op::Yield; CODE], len: 0, consts: [Val::Null; MAX_CONSTS], const_len: 0 }
    }

    /// Append a constant and return its constant-pool index (`None` when full).
    pub fn push_const(&mut self, value: Val) -> Option<u16> {
        if self.const_len >= MAX_CONSTS {
            return None;
        }
        let idx = self.const_len as u16;
        self.consts[self.const_len] = value;
        self.const_len += 1;
        Some(idx)
    }

    /// Append an instruction and return its bytecode PC (`None` when full).
    pub fn push_op(&mut self, op: Op) -> Option<u16> {
        if self.len >= CODE {
            return None;
        }
        let pc = self.len as u16;
        self.ops[self.len] = op;
        self.len += 1;
        Some(pc)
    }

    /// Number of instructions in this program.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when the program contains no instructions.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Slice of populated instructions.
    pub fn code(&self) -> &[Op] {
        &self.ops[..self.len]
    }

    /// Read constant `index`, returning `Val::Null` if out of bounds.
    pub const fn const_at(&self, index: u16) -> Val {
        if (index as usize) < self.const_len { self.consts[index as usize] } else { Val::Null }
    }

    /// Borrow as an erased `ProgramRef` for shard execution.
    pub fn as_view(&self) -> ProgramRef<'_> {
        ProgramRef { ops: &self.ops[..self.len], consts: &self.consts[..self.const_len] }
    }
}

impl<const CODE: usize> Default for Program<CODE> {
    /// Default empty program.
    fn default() -> Self {
        Self::new()
    }
}
