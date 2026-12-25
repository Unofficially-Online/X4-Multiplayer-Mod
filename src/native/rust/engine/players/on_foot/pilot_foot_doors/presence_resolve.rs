//! The wrapper X4's four calls land in: X4's answer, else whether a walking slot's player stands at the trigger,
//! kept for the rest of that tick's walk of the trigger.
use x4::Address;
use x4::c::Opaque;
use x4::c::c_int;
use x4::data::positional;

use super::c_api;
use super::state::STATE;
use super::types::LAST_SLOT;

/// X4's bool is the low byte of rax.
const LOW_BYTE: u64 = 0xff;
/// A trigger's motion: three ints at this offset, the direction first and the progress last.
const TRIGGER_MOTION: usize = 0x10;
/// The motion's direction while the door closes.
const CLOSING: i32 = 3;

/// Pure decision helper for `parts_unloaded`: true when the component's part animations (+0x208) are NULL or
/// point to an empty `{begin == end}` sequence vector, failing open on null components or unreadable memory.
fn parts_unloaded_with<P, B>(component: Opaque, read_ptr: P, read_bounds: B) -> bool
where
    P: FnOnce(Address) -> Option<usize>,
    B: FnOnce(Address) -> Option<[usize; 2]>,
{
    if component.value() == 0 {
        return false;
    }
    let Some(parts_raw) = read_ptr(Address::new(component.value()).offset(positional::ANIMATIONS)) else {
        return false;
    };
    if parts_raw == 0 {
        return true;
    }
    read_bounds(Address::new(parts_raw)).is_some_and(|bounds| bounds[0] == bounds[1])
}

/// True when the component's part animations (+0x208) are not loaded yet (NULL or empty `{begin, end}`),
/// matching GetPartInstance (0x7559b0). Returning present=1 before Positional::InitPartAnimations runs
/// (attention < 7, e.g. Xenon PE teleport arrival) causes UpdateTriggers (0x73a0f0) to latch
/// trigger->state = 2 (open) without playing an animation, sealing the doors once parts instantiate closed
/// at attention >= 7.
fn parts_unloaded(component: Opaque) -> bool {
    parts_unloaded_with(component, Address::read::<usize>, Address::read::<[usize; 2]>)
}

/// Whether a walking slot's player stands at that trigger; the answer is kept for the tick (pfdoor_slots_at).
fn slots_at(component: Opaque, trigger_at: Opaque) -> bool {
    let last = &STATE.last;
    let (component_at, at) = (Address::new(component.value()), Address::new(trigger_at.value()));
    if last.valid.get() != 0
        && last.component.get() == component_at
        && last.trigger.get() == at
        && last.tick.get() == c_api::issued()
    {
        return last.present.get() != 0;
    }
    let mut present = false;
    let mut k = 2;
    while k <= LAST_SLOT && !present {
        let player = c_api::walker_of(k);
        k += 1;
        if player.is_null() {
            continue;
        }
        c_api::count_slot_asks();
        if c_api::slot_at(player, component, trigger_at) != 0 {
            present = true;
        }
    }
    last.component.set(component_at);
    last.trigger.set(at);
    last.tick.set(c_api::issued());
    last.present.set(c_int::from(present));
    last.valid.set(1);
    if present {
        c_api::count_opened();
    }
    present
}

/// X4's four calls land here: X4's answer, else whether a walking slot stands there (pfdoor_present). No entity:
/// the ask of `c_kept_nobody.h`, where X4 found nobody.
pub fn present(unused: Opaque, entity: Opaque, component: Opaque, trigger_at: Opaque) -> u64 {
    let answer = if entity.value() == 0 { 0 } else { c_api::native(unused, entity, component, trigger_at) };
    // a booth a second player's press locked stays closed until its carry (pilot_foot_transport)
    if c_api::installed() != 0 && c_api::door_held(component, trigger_at) != 0 {
        c_api::count_door_hit();
        let motion = Address::new(trigger_at.value()).offset(TRIGGER_MOTION).read::<[i32; 3]>();
        if motion.is_some_and(|m| m[0] == CLOSING && m[2] > 0) {
            c_api::count_door_closing();
        }
        return answer & !LOW_BYTE;
    }
    c_api::count_asks();
    if c_api::installed() != 0 && entity.value() != 0 {
        let player = Address::new(entity.value());
        if player == c_api::first_player() {
            c_api::why_own(player, component, trigger_at, c_int::from(answer & LOW_BYTE != 0));
        }
    }
    if c_api::installed() == 0 {
        return answer;
    }
    if parts_unloaded(component) {
        return answer & !LOW_BYTE;
    }
    let result = if answer & LOW_BYTE == 0 && slots_at(component, trigger_at) {
        (answer & !LOW_BYTE) | 1
    } else {
        answer
    };
    // X4LS_DOOR_TRACE: a yes for the entry itself
    if c_api::entry_on() != 0 && result & LOW_BYTE != 0 {
        c_api::entry_yes(trigger_at);
    }
    result
}

#[cfg(test)]
mod tests {
    use x4::Address;
    use x4::c::Opaque;
    use x4::data::positional;

    use super::parts_unloaded_with;

    #[test]
    fn null_component_fails_open() {
        assert!(!parts_unloaded_with(
            Opaque::of_value(0),
            |_| panic!("must not read"),
            |_| panic!("must not read")
        ));
    }

    #[test]
    fn unreadable_animations_slot_fails_open() {
        assert!(!parts_unloaded_with(
            Opaque::of_value(0x1000),
            |addr| {
                assert_eq!(addr, Address::new(0x1000 + positional::ANIMATIONS));
                None
            },
            |_| panic!("must not read bounds"),
        ));
    }

    #[test]
    fn null_animations_pointer_is_unloaded() {
        assert!(parts_unloaded_with(
            Opaque::of_value(0x1000),
            |addr| {
                assert_eq!(addr, Address::new(0x1000 + positional::ANIMATIONS));
                Some(0)
            },
            |_| panic!("must not read null bounds"),
        ));
    }

    #[test]
    fn unreadable_bounds_fails_open() {
        assert!(!parts_unloaded_with(
            Opaque::of_value(0x1000),
            |_| Some(0x3000),
            |addr| {
                assert_eq!(addr, Address::new(0x3000));
                None
            },
        ));
    }

    #[test]
    fn empty_animations_vector_is_unloaded() {
        assert!(parts_unloaded_with(
            Opaque::of_value(0x1000),
            |_| Some(0x3000),
            |addr| {
                assert_eq!(addr, Address::new(0x3000));
                Some([0x2000, 0x2000])
            },
        ));
    }

    #[test]
    fn populated_animations_vector_is_loaded() {
        assert!(!parts_unloaded_with(
            Opaque::of_value(0x1000),
            |_| Some(0x3000),
            |addr| {
                assert_eq!(addr, Address::new(0x3000));
                Some([0x1000, 0x1040])
            },
        ));
    }
}
