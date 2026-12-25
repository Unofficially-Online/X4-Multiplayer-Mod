//! Projectile lookup is by runtime ID, but the entries' places can differ between clients. So whether a shot gets one
//! may depend on the number of shots in flight only: without a place near its home it looks on through the whole table.
use x4::data::{bullet, component};
use x4::{Address, image, lockstep};

use super::access_read;
use super::c_api::{self, ProjectileRef};
use super::types::*;

/// The shot has left the game: no claim can use its entry.
fn gone(entry: ProjectileRef) -> bool {
    access_read::find(entry.fields().runtime.get()) != entry.fields().object.get()
}

/// Pick an empty slot, else the first expired entry of a shot that is gone, else a younger one's near the home, else
/// one further on. None only when every entry is a shot in flight.
pub fn lookup(object: Address, runtime: u64, insert: bool, tick: u64) -> Option<ProjectileRef> {
    let home = lockstep::mix(runtime) as usize & (TABLE - 1);
    let mut victim = None;
    let window = PROBES + c_api::FAR.get() as usize;
    for n in 0..TABLE {
        if n == window && insert && victim.is_none() {
            victim = (0..n).map(|m| (m, c_api::entry((home + m) & (TABLE - 1)))).find(|(_, e)| gone(*e));
        }
        if n >= window && (!insert || victim.is_some()) {
            break;
        }
        let entry = c_api::entry((home + n) & (TABLE - 1));
        let fields = entry.fields();
        if fields.object.get() == object && fields.runtime.get() == runtime {
            return Some(entry);
        }
        if fields.object.get().is_null() {
            if !insert {
                return None;
            }
            victim = Some((n, entry));
            break;
        }
        let old = n >= window || fields.tick.get().wrapping_add(EVICT_TICKS) < tick;
        if insert && victim.is_none() && old && gone(entry) {
            victim = Some((n, entry));
        }
    }
    let (place, chosen) = victim?;
    if place >= window {
        c_api::FAR.set((place + 1 - PROBES) as u32);
    }
    chosen.clear();
    chosen.fields().object.set(object);
    chosen.fields().runtime.set(runtime);
    chosen.fields().tick.set(tick);
    Some(chosen)
}

/// Allocate the next zero-based ordinal for one shooter, resetting the table on a tick change.
fn next_ordinal(shooter: u64, tick: u64) -> Option<u32> {
    if c_api::ORDINAL_TICK.get() != tick {
        c_api::clear_ordinals();
        c_api::ORDINAL_TICK.set(tick);
    }
    let home = lockstep::mix(shooter) as usize & (ORDINALS - 1);
    for n in 0..ORDINALS {
        let entry = c_api::ordinal((home + n) & (ORDINALS - 1));
        if entry.shooter.get() == 0 {
            entry.shooter.set(shooter);
        }
        if entry.shooter.get() == shooter {
            let value = entry.count.get();
            entry.count.set(value.wrapping_add(1));
            return (value != u32::MAX).then_some(value);
        }
    }
    None
}

/// Assign a key only to a mapped single-hit projectile with an available shooter ordinal.
fn classify(entry: ProjectileRef, object: Address, tick: u64) {
    let mut shooter = Address::NULL;
    let source = object.offset(bullet::SOURCE_WEAPON);
    let mut flags = if x4::mem::read_into(source.as_c(), &mut shooter) {
        access_read::flags(object).map_or(UNMAPPED, |(flags, _)| flags)
    } else {
        UNMAPPED
    };
    // The gun has left the game: a joiner's load has none for the shot, so no client names it.
    if access_read::find(access_read::runtime(shooter)) != shooter {
        shooter = Address::NULL;
    }
    let portable = if shooter.is_null() { 0 } else { c_api::portable(access_read::runtime(shooter)) };
    entry.fields().shooter.set(portable);
    entry.fields().shooter_slot.set(access_read::slot_of(shooter));
    if entry.fields().shooter.get() == 0 {
        flags |= UNMAPPED;
    }
    if flags & (UNMAPPED | BEAM | PIERCE) == 0
        && let Some(ordinal) = next_ordinal(entry.fields().shooter.get(), tick)
    {
        entry.fields().ordinal.set(ordinal);
        entry.fields().key.set(c_api::projectile_key(tick, entry.fields().shooter.get(), ordinal));
        flags |= KEYED;
    }
    entry.fields().flags.set(flags);
    if flags & KEYED != 0 {
        c_api::count_keyed();
    } else {
        c_api::count_unkeyed();
    }
}

/// UpdateFlight supplies a live object. Its ID and vtable are deliberately plain reads.
pub fn identify(object: Address, tick: u64) -> Option<ProjectileRef> {
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    if runtime == 0 || object.load_plain::<Address>() != image::address(bullet::global::VTABLE.rva) {
        return None;
    }
    if let Some(entry) = lookup(object, runtime, false, tick) {
        return Some(entry);
    }
    let Some(entry) = lookup(object, runtime, true, tick) else {
        c_api::count_full();
        return None;
    };
    classify(entry, object, tick);
    Some(entry)
}

/// The first occupied entry with this portable key, independent of the runtime hash.
pub fn by_key(key: u64) -> Option<ProjectileRef> {
    if key == 0 {
        return None;
    }
    (0..TABLE).map(c_api::entry).find(|e| !e.fields().object.get().is_null() && e.fields().key.get() == key)
}
