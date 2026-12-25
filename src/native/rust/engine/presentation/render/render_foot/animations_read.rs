//! Read the animation controls for a valid trace figure. Missing controls leave no gaps.
use x4::{Address, image};

use super::types::{ANIMS, Person};
use super::{c_api, x4_needs as engine};

/// Resolve a handle only inside the asset manager's reported type and index limits.
fn asset(handle: u64) -> Option<Address> {
    let (kind, index) = engine::asset_key(handle)?;
    let manager = c_api::non_null(image::address(engine::ASSETS))?;
    if index as u64 >= c_api::word(engine::limit(kind))? {
        return None;
    }
    let table = c_api::non_null(engine::table(manager, kind))?;
    c_api::non_null(table.offset(index * engine::ASSET_ENTRY))
}

/// Find the first key at least one, then recheck it. A failed final key read takes the default.
fn character(state: Address) -> Option<u64> {
    let header = state.offset(engine::MAP);
    let mut found = header;
    let mut node = c_api::pointer(header.offset(engine::ROOT))?;
    for _ in 0..64 {
        if node.is_null() {
            break;
        }
        let child = if c_api::key(node.offset(engine::KEY))? >= 1 {
            found = node;
            engine::LEFT
        } else {
            engine::RIGHT
        };
        node = c_api::pointer(node.offset(child))?;
    }
    if found != header && c_api::key(found.offset(engine::KEY)).is_some_and(|key| key <= 1) {
        return c_api::word(found.offset(engine::VALUE));
    }
    c_api::word(image::address(engine::DEFAULT))
}

/// Read the pointer even for an empty list, where NULL is valid.
fn controls(npc: Address) -> Option<(Address, Address, u32)> {
    let state = c_api::non_null(npc.offset(engine::BODY).offset(engine::STATE))?;
    let instance = asset(character(state)?)?;
    let holder = c_api::non_null(instance.offset(engine::HOLDER))?;
    let list = c_api::non_null(holder.offset(engine::CONTROLS))?;
    let array = c_api::pointer(engine::array(list))?;
    let count = c_api::count(engine::count(list))?;
    (count == 0 || !array.is_null()).then_some((state, array, count))
}

/// A missing current motion does not prevent recording the other controls.
fn current(state: Address) -> Option<Address> {
    let motion = asset(c_api::word(state.offset(engine::MOTION_HANDLE))?)?;
    c_api::pointer(motion.offset(engine::MOTION_DATA))
}

/// Sample both fields or skip this animation.
fn animation(at: Address) -> Option<(Address, f32)> {
    let control = c_api::non_null(at)?;
    let data = c_api::pointer(control.offset(engine::CONTROL_MOTION))?;
    let elapsed = c_api::real(control.offset(engine::ELAPSED))?;
    Some((data, elapsed))
}

/// Collect up to four readable controls and tag the last matching motion.
pub fn read(npc: Address, person: &Person) {
    person.anims.set(0);
    person.current.set(u8::MAX);
    c_api::bump_anim_reads();
    crate::perf::pipe_anim::door();
    let Some((state, array, count)) = controls(npc) else {
        c_api::bump_anim_fail();
        return;
    };
    let active = current(state).unwrap_or(Address::NULL);
    for i in 0..count {
        if usize::from(person.anims.get()) >= ANIMS {
            break;
        }
        let Some((data, elapsed)) = animation(engine::control(array, i)) else {
            continue;
        };
        if !data.is_null() && data == active {
            person.current.set(person.anims.get());
        }
        person.motion.set_at(usize::from(person.anims.get()), (data.value() >> 4) as u16);
        person.elapsed.set_at(usize::from(person.anims.get()), elapsed);
        person.anims.set(person.anims.get() + 1);
    }
}
