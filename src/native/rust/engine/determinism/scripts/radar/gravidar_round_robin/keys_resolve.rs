//! Saved sector IDs come first. Unsaved sectors can use validated macro names and a parent key.
use x4::data::{component, r#macro};
use x4::{Address, image};

use super::c_api as c;
use super::state::{add, hash_word, table};
use super::types::{BASIS, PRIME, STRIDE};

/// The upper half of the key space is reserved for fallback IDs.
const FALLBACK: u64 = 1 << 63;
/// The name buffer includes its terminator.
const NAME_BYTES: usize = 96;

/// Validate the macro vtable and its name getter before reading the inline or heap string.
fn read_name(object: Address, out: &mut [u8; NAME_BYTES]) -> Option<()> {
    let object_macro = object.offset(component::MACRO).read::<Address>()?;
    if object_macro.is_null() {
        return None;
    }
    let vtable = object_macro.read::<Address>()?;
    if vtable != image::address(r#macro::global::VTABLE.rva)
        || vtable.offset(r#macro::slot::NAME.offset()).read::<Address>()?
            != image::address(r#macro::proposed::rva::NAME_GETTER)
    {
        return None;
    }
    let length = object_macro.offset(r#macro::NAME_LENGTH).read::<usize>()?;
    if !(1..NAME_BYTES).contains(&length) {
        return None;
    }
    let capacity = object_macro.offset(r#macro::NAME_CAPACITY).read::<usize>()?;
    if capacity < length {
        return None;
    }
    let mut data = object_macro.offset(r#macro::NAME);
    if capacity >= 16 {
        data = data.read::<Address>()?;
        if data.is_null() {
            return None;
        }
    }
    if !data.read_into(&mut out[..=length]) || out[length] != 0 {
        return None;
    }
    out[..length].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_').then_some(())
}

/// Hash only bytes preceding the terminator.
fn text_hash(text: &[u8]) -> u64 {
    text.iter().take_while(|&&b| b != 0).fold(BASIS, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(PRIME))
}

/// Build a key without using a runtime ID as identity. Failed attempts also contribute to diagnostics.
fn fallback(sector: Address, runtime: u64, note: &mut usize) -> Option<u64> {
    let mut name = [0; NAME_BYTES];
    name[0] = b'?';
    let mut ok = read_name(sector, &mut name).is_some();
    let mut vtable = 0usize;
    sector.read_slice(core::slice::from_mut(&mut vtable));
    let mut parent_runtime = 0u64;
    let mut parent_key = 0;
    if ok
        && let Some(parent) = sector.offset(component::PARENT.offset).read::<Address>()
        && !parent.is_null()
        && parent.offset(component::RUNTIME_ID.offset).read_slice(core::slice::from_mut(&mut parent_runtime))
        && parent_runtime != 0
    {
        parent_key = c::lookup(parent_runtime);
        if parent_key >= FALLBACK {
            ok = false;
        } else if parent_key == 0 {
            let mut parent_name = [0; NAME_BYTES];
            if read_name(parent, &mut parent_name).is_some() {
                parent_key = FALLBACK | text_hash(&parent_name);
            }
        }
    }
    let key = ok.then(|| FALLBACK | (hash_word(text_hash(&name), parent_key) & 0x3fff_ffff_ffff_ffff));
    if c::order_fallback.get().wrapping_add(c::order_unmapped.get()) < 8 && *note < 1024 {
        let vt =
            if vtable >= image::base() as usize { image::rva900_of(Address::new(vtable)) } else { vtable };
        let added = c::write_note(
            *note,
            runtime,
            vt as u64,
            name.as_ptr().cast(),
            parent_runtime,
            parent_key,
            key.unwrap_or(0),
        );
        if added > 0 {
            *note = (*note + added as usize).min(1023);
        }
    }
    key
}

/// Record the intermediate lookup result even if the plan fails on this slot.
fn resolve(index: usize, sector: Address, note: &mut usize) -> Option<()> {
    let keys = table(&c::keys);
    if sector.is_null() {
        keys.set_at(index, u64::MAX);
        return Some(());
    }
    let runtime = sector.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0)?;
    let key = c::lookup(runtime);
    keys.set_at(index, key);
    if key >= FALLBACK {
        return None;
    }
    if key == 0 {
        keys.set_at(index, fallback(sector, runtime, note)?);
        add(&c::order_fallback, 1);
    }
    Some(())
}

/// Fill the permutation from new positions to old positions. Repeated empty slots are allowed. Equal keys refuse,
/// but the permutation is whole then, too.
pub fn plan(begin: Address, count: usize) -> Result<(), PlanError> {
    let mut note = 0;
    c::order_fallback.set(0);
    c::order_unmapped.set(0);
    c::clear_note();
    let perm = table(&c::perm);
    for index in 0..count {
        let sector = begin.offset(index * STRIDE).load_plain::<Address>();
        perm.set_at(index, index as u32);
        if resolve(index, sector, &mut note).is_none() {
            add(&c::order_unmapped, 1);
            return Err(PlanError::Unreadable);
        }
    }
    let keys = table(&c::keys);
    let left = table(&c::left_out);
    // Entries left out of the round go behind all others.
    let key = |slot: u32| (left.at(slot as usize), keys.at(slot as usize));
    perm.with_mut(|slots| {
        let slots = &mut slots[..count];
        for index in 1..count {
            let old = slots[index];
            let mut pos = index;
            while pos > 0 && key(slots[pos - 1]) > key(old) {
                slots[pos] = slots[pos - 1];
                pos -= 1;
            }
            slots[pos] = old;
        }
        if slots
            .windows(2)
            .any(|pair| key(pair[0]) == key(pair[1]) && matches!(key(pair[0]), (0, k) if k != u64::MAX))
        {
            add(&c::order_collisions, 1);
            return Err(PlanError::Collision);
        }
        Ok(())
    })
}

/// The caller reports the reason only after leaving the list lock.
pub enum PlanError {
    /// The sector list could not supply a key.
    Unreadable,
    /// Two sectors have the same key other than the unmapped sentinel.
    Collision,
}
