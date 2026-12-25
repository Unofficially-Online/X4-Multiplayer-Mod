//! Reads a ship's stored shield without X4's lazy getter (which writes) and writes it as census text; in the
//! canonical form the text is what a getter call at the capture time would leave.
use x4::data::{destructible, shield_group, shield_modifiers, shield_recharge_source};
use x4::{Address, image};

use super::c_api::{sample_address, sample_factors, sample_u32, sample_u64};
use super::full_compute::{Shield, full_at};
use super::state::STATE;
use super::text_write::Text;

/// A std::vector's end pointer is the word after its begin pointer (the C++ library's layout, not an X4 fact).
const VECTOR_END: usize = 8;
/// Bytes of one generator entry (a pointer).
const GENERATOR_BYTES: usize = 8;
/// Our bound on a group's generators (a sane vector, not an X4 limit).
const GENERATORS_MAX: usize = 4096;
/// The modifier factors without a modifiers object: 1.0f each, as bits.
const NO_MODIFIERS: [u32; 3] = [0x3f80_0000; 3];

/// The shield group's stored fields as raw bits, in the order the text prints them.
struct Fields {
    /// Stored value (double bits).
    value: u64,
    /// Time of the last change (double bits).
    changed: u64,
    /// Unmodified maximum (double bits).
    maximum: u64,
    /// Recharge delay (double bits).
    delay: u64,
    /// Recharge rate (float bits).
    rate: u32,
    /// Recharge factor (float bits).
    factor: u32,
    /// Generators of the group.
    generators: u64,
    /// The group has a modifiers object.
    has_modifiers: bool,
    /// The three modifier factors (float bits).
    modifiers: [u32; 3],
}

/// The u64 at `at`, or None when the read fails.
fn u64_at(at: Address) -> Option<u64> {
    let mut value = 0;
    sample_u64(at, &mut value).then_some(value)
}

/// The group's fields in C's read order; None when a read fails or the group is not what X4 keeps there.
fn fields_of(group: Address) -> Option<Fields> {
    let source = group.offset(shield_group::proposed::RECHARGE_SOURCE);
    let mut source_vtable = Address::NULL;
    if !sample_address(source, &mut source_vtable)
        || source_vtable != image::address(shield_recharge_source::global::VTABLE.rva)
    {
        return None;
    }
    let mut source_group = Address::NULL;
    if !sample_address(source.offset(shield_recharge_source::GROUP), &mut source_group)
        || source_group != group
    {
        return None;
    }
    let generators_at = group.offset(shield_group::proposed::GENERATORS);
    let begin = u64_at(generators_at)?;
    let end = u64_at(generators_at.offset(VECTOR_END))?;
    if end < begin
        || (end - begin) % GENERATOR_BYTES as u64 != 0
        || (end - begin) / GENERATOR_BYTES as u64 > GENERATORS_MAX as u64
    {
        return None;
    }
    let value = u64_at(group.offset(shield_group::proposed::VALUE))?;
    let changed = u64_at(group.offset(shield_group::proposed::CHANGED_TIME))?;
    let maximum = u64_at(group.offset(shield_group::proposed::MAXIMUM))?;
    let delay = u64_at(group.offset(shield_group::proposed::DELAY))?;
    let mut rate = 0;
    let mut factor = 0;
    if !sample_u32(group.offset(shield_group::proposed::RATE), &mut rate)
        || !sample_u32(group.offset(shield_group::proposed::FACTOR), &mut factor)
    {
        return None;
    }
    let mut modifiers_at = Address::NULL;
    if !sample_address(group.offset(shield_group::proposed::MODIFIERS), &mut modifiers_at) {
        return None;
    }
    let mut modifiers = NO_MODIFIERS;
    if !modifiers_at.is_null()
        && !sample_factors(modifiers_at.offset(shield_modifiers::proposed::FACTORS), &mut modifiers)
    {
        return None;
    }
    let generators = (end - begin) / GENERATOR_BYTES as u64;
    Some(Fields {
        value,
        changed,
        maximum,
        delay,
        rate,
        factor,
        generators,
        has_modifiers: !modifiers_at.is_null(),
        modifiers,
    })
}

impl Fields {
    /// The maximum when the shield is full at `now`.
    fn full_at(&self, now: f64) -> Option<f64> {
        let shield = Shield {
            value: f64::from_bits(self.value),
            changed: f64::from_bits(self.changed),
            maximum: f64::from_bits(self.maximum),
            delay: f64::from_bits(self.delay),
            rate: f32::from_bits(self.rate),
            factor: f32::from_bits(self.factor),
            generators: self.generators,
            modifiers: self.modifiers.map(f32::from_bits),
        };
        full_at(&shield, now)
    }
}

/// The shield of `object` as X4's getter would leave it at `now`, its value and the time of its last change: the same on
/// every PC, whoever looked at it. None without a shield, or when it cannot be read.
pub(crate) fn value_at(object: Address, now: f64) -> Option<(f64, f64)> {
    let group =
        object.offset(destructible::SHIELD_GROUP).read::<Address>().filter(|group| !group.is_null())?;
    let fields = fields_of(group)?;
    let stored = (f64::from_bits(fields.value), f64::from_bits(fields.changed));
    Some(fields.full_at(now).map_or(stored, |full| (full, 0.0)))
}

/// Turns the fields into what X4's getter would leave at `now`: value = maximum, time = 0 when full.
fn canonical_apply(fields: &mut Fields, now: f64) {
    if let Some(full) = fields.full_at(now) {
        let bits = full.to_bits();
        // A rewrite (an already canonical full shield is not one).
        if bits != fields.value || fields.changed != 0 {
            STATE.canonical_count.set(STATE.canonical_count.get().wrapping_add(1));
        }
        fields.value = bits;
        fields.changed = 0;
    }
}

/// The object's shield as text into the caller's 192-byte `out`: "none" without a group; false when unreadable
/// (out untouched). C faults on a NULL `out` when it writes; so does this.
pub fn shield_state(object: Address, out: Option<&mut [u8]>) -> bool {
    text_at(object, out, None)
}

/// The shield's text, stored or (with `now`) canonical. The reading time is an argument, not state: the census may
/// read beside the frame thread (perf/pipe_checks), whose actor sample reads shields at the same time.
fn text_at(object: Address, out: Option<&mut [u8]>, now: Option<f64>) -> bool {
    let mut group = Address::NULL;
    if !sample_address(object.offset(destructible::SHIELD_GROUP), &mut group) {
        return false;
    }
    if group.is_null() {
        Text::new(out.expect("shield_state out")).label("none");
        return true;
    }
    let Some(mut fields) = fields_of(group) else { return false };
    if let Some(now) = now {
        canonical_apply(&mut fields, now);
    }
    let mut text = Text::new(out.expect("shield_state out"));
    text.hex(fields.value, 16);
    text.hex(fields.changed, 16);
    text.hex(fields.maximum, 16);
    text.hex(fields.delay, 16);
    text.hex(u64::from(fields.rate), 8);
    text.hex(u64::from(fields.factor), 8);
    text.hex(fields.generators, 16);
    text.label(if fields.has_modifiers { "1" } else { "0" });
    for factor in fields.modifiers {
        text.hex(u64::from(factor), 8);
    }
    true
}

/// The shield as the canonical census reads it: as a getter call at `now` would leave it; without `now` the
/// stored state. False when the group's recharge source link is not X4's.
pub fn shield_state_at(object: Address, out: Option<&mut [u8]>, now: Option<f64>) -> bool {
    let Some(now) = now else { return shield_state(object, out) };
    let mut group = Address::NULL;
    if !sample_address(object.offset(destructible::SHIELD_GROUP), &mut group) {
        return false;
    }
    if !group.is_null() {
        let mut source = Address::NULL;
        if !sample_address(group.offset(shield_group::proposed::RECHARGE_SOURCE_78), &mut source)
            || source != group.offset(shield_group::proposed::RECHARGE_SOURCE)
        {
            return false;
        }
    }
    text_at(object, out, Some(now))
}
