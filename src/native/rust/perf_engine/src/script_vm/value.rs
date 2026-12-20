//! Copy-on-write / value-typed script values, per-entity register file, and per-entity blackboard.
//! Zero global refcount lists and zero expression locks: every value is `Copy` and lives inline.
use x4::lockstep;

/// Number of general-purpose registers per script execution context.
pub const REG_COUNT: usize = 16;

/// Maximum key/value entries stored in one entity's blackboard.
pub const BB_CAP: usize = 32;

/// Immutable inline script value (`Copy`, zero heap allocation, zero global refcounting).
#[derive(Clone, Copy, Debug)]
pub enum Val {
    /// Empty / unset script value.
    Null,
    /// Boolean flag.
    Bool(bool),
    /// Signed 64-bit integer.
    Int(i64),
    /// IEEE-754 double-precision floating-point number.
    Float(f64),
    /// Deterministic runtime entity identifier.
    EntityRid(u64),
    /// Deterministic sector identifier.
    SectorId(u32),
    /// Compact ware identifier.
    WareId(u16),
    /// AI order tag identifier.
    OrderTag(u32),
}

impl PartialEq for Val {
    /// Exact bit-level equality (floats compared by IEEE-754 bit pattern for determinism).
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a.to_bits() == b.to_bits(),
            (Self::EntityRid(a), Self::EntityRid(b)) => a == b,
            (Self::SectorId(a), Self::SectorId(b)) => a == b,
            (Self::WareId(a), Self::WareId(b)) => a == b,
            (Self::OrderTag(a), Self::OrderTag(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Val {}

impl Val {
    /// Script truthiness used by conditional branches (`Null`, `false`, `0`, `0.0`, and zero IDs are falsy).
    pub const fn is_truthy(self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => b,
            Self::Int(v) => v != 0,
            Self::Float(v) => v != 0.0 && !v.is_nan(),
            Self::EntityRid(id) => id != 0,
            Self::SectorId(id) => id != 0,
            Self::WareId(id) => id != 0,
            Self::OrderTag(id) => id != 0,
        }
    }

    /// Extract a numeric value as `f64`, widening integers cleanly.
    pub const fn as_f64(self) -> Option<f64> {
        match self {
            Self::Float(v) => Some(v),
            Self::Int(v) => Some(v as f64),
            _ => None,
        }
    }

    /// Extract an integer value directly.
    pub const fn as_i64(self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(v),
            _ => None,
        }
    }

    /// Extract an entity runtime ID.
    pub const fn as_entity(self) -> Option<u64> {
        match self {
            Self::EntityRid(id) => Some(id),
            _ => None,
        }
    }

    /// Extract an order tag identifier.
    pub const fn as_order(self) -> Option<u32> {
        match self {
            Self::OrderTag(tag) => Some(tag),
            Self::Int(v) if v >= 0 && v <= u32::MAX as i64 => Some(v as u32),
            _ => None,
        }
    }

    /// Deterministic addition for integers and IEEE-754 doubles (non-numeric yields `Null`).
    pub fn eval_add(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Self::Int(a.wrapping_add(b)),
            (Self::Float(a), Self::Float(b)) => Self::Float(a + b),
            (Self::Float(a), Self::Int(b)) => Self::Float(a + b as f64),
            (Self::Int(a), Self::Float(b)) => Self::Float(a as f64 + b),
            _ => Self::Null,
        }
    }

    /// Deterministic subtraction for integers and IEEE-754 doubles (non-numeric yields `Null`).
    pub fn eval_sub(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Self::Int(a.wrapping_sub(b)),
            (Self::Float(a), Self::Float(b)) => Self::Float(a - b),
            (Self::Float(a), Self::Int(b)) => Self::Float(a - b as f64),
            (Self::Int(a), Self::Float(b)) => Self::Float(a as f64 - b),
            _ => Self::Null,
        }
    }

    /// Deterministic multiplication for integers and IEEE-754 doubles (non-numeric yields `Null`).
    pub fn eval_mul(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Self::Int(a.wrapping_mul(b)),
            (Self::Float(a), Self::Float(b)) => Self::Float(a * b),
            (Self::Float(a), Self::Int(b)) => Self::Float(a * b as f64),
            (Self::Int(a), Self::Float(b)) => Self::Float(a as f64 * b),
            _ => Self::Null,
        }
    }

    /// Script less-than comparison (`Null` or incompatible types evaluate to `false`).
    pub fn cmp_lt(self, rhs: Self) -> Self {
        let less = match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => a < b,
            (Self::Float(a), Self::Float(b)) => a < b,
            (Self::Float(a), Self::Int(b)) => a < b as f64,
            (Self::Int(a), Self::Float(b)) => (a as f64) < b,
            _ => false,
        };
        Self::Bool(less)
    }

    /// Script equality comparison (numeric `Int`/`Float` compare by value; tagged IDs compare strictly).
    pub fn cmp_eq(self, rhs: Self) -> Self {
        let same = match (self, rhs) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Float(a), Self::Int(b)) => a == b as f64,
            (Self::Int(a), Self::Float(b)) => a as f64 == b,
            (Self::EntityRid(a), Self::EntityRid(b)) => a == b,
            (Self::SectorId(a), Self::SectorId(b)) => a == b,
            (Self::WareId(a), Self::WareId(b)) => a == b,
            (Self::OrderTag(a), Self::OrderTag(b)) => a == b,
            _ => false,
        };
        Self::Bool(same)
    }

    /// Canonical 64-bit digest of this value's tag and payload bits.
    pub const fn digest(self) -> u64 {
        let (tag, payload): (u64, u64) = match self {
            Self::Null => (0, 0),
            Self::Bool(b) => (1, if b { 1 } else { 0 }),
            Self::Int(v) => (2, v as u64),
            Self::Float(v) => (3, v.to_bits()),
            Self::EntityRid(id) => (4, id),
            Self::SectorId(id) => (5, id as u64),
            Self::WareId(id) => (6, id as u64),
            Self::OrderTag(id) => (7, id as u64),
        };
        lockstep::mix(lockstep::mix(tag.wrapping_mul(0x9e37_79b9_7f4a_7c15)) ^ payload)
    }
}

/// Fixed per-entity register file (`[Val; 16]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegFile {
    /// Inline register storage.
    regs: [Val; REG_COUNT],
}

impl RegFile {
    /// Create a register file initialized to `Val::Null`.
    pub const fn new() -> Self {
        Self { regs: [Val::Null; REG_COUNT] }
    }

    /// Read register `index` (out-of-range indices read as `Val::Null`).
    pub const fn get(&self, index: u8) -> Val {
        if (index as usize) < REG_COUNT { self.regs[index as usize] } else { Val::Null }
    }

    /// Write register `index` (out-of-range writes are ignored safely).
    pub fn set(&mut self, index: u8, value: Val) {
        if let Some(slot) = self.regs.get_mut(index as usize) {
            *slot = value;
        }
    }

    /// Borrow all 16 registers as a fixed slice.
    pub const fn as_slice(&self) -> &[Val; REG_COUNT] {
        &self.regs
    }
}

impl Default for RegFile {
    /// Default register file filled with `Val::Null`.
    fn default() -> Self {
        Self::new()
    }
}

/// Per-entity fixed-capacity blackboard (`[(u32, Val); 32]`), kept canonically sorted by key ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blackboard {
    /// Sorted `(key_id, value)` pairs; slots `len..BB_CAP` hold `(0, Val::Null)`.
    entries: [(u32, Val); BB_CAP],
    /// Number of active entries.
    len: usize,
}

impl Blackboard {
    /// Create an empty blackboard.
    pub const fn new() -> Self {
        Self { entries: [(0, Val::Null); BB_CAP], len: 0 }
    }

    /// Number of active blackboard keys.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when no keys are stored.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Active `(key_id, value)` entries in ascending key order.
    pub fn entries(&self) -> &[(u32, Val)] {
        &self.entries[..self.len]
    }

    /// Look up `key` by binary search; returns `Val::Null` if absent.
    pub fn get(&self, key: u32) -> Val {
        match self.entries[..self.len].binary_search_by_key(&key, |&(k, _)| k) {
            Ok(idx) => self.entries[idx].1,
            Err(_) => Val::Null,
        }
    }

    /// Insert or overwrite `key` maintaining sorted key order; returns false if full.
    pub fn set(&mut self, key: u32, value: Val) -> bool {
        match self.entries[..self.len].binary_search_by_key(&key, |&(k, _)| k) {
            Ok(idx) => {
                self.entries[idx].1 = value;
                true
            }
            Err(pos) => {
                if self.len >= BB_CAP {
                    return false;
                }
                let mut i = self.len;
                while i > pos {
                    self.entries[i] = self.entries[i - 1];
                    i -= 1;
                }
                self.entries[pos] = (key, value);
                self.len += 1;
                true
            }
        }
    }

    /// Canonical 64-bit digest over all active `(key, value)` pairs.
    pub fn digest(&self) -> u64 {
        let mut h = lockstep::mix(self.len as u64);
        for &(k, v) in self.entries() {
            h = lockstep::mix(h ^ u64::from(k));
            h = lockstep::mix(h ^ v.digest());
        }
        h
    }
}

impl Default for Blackboard {
    /// Default empty blackboard.
    fn default() -> Self {
        Self::new()
    }
}
