//! Refuse incompatible saves before R1. Resolve the carried gun IDs against this client's objects.
use x4::Address;
use x4::data::{component, weapon::SHOOT_CONTROLLER};

use super::Checked;
use super::c_api;
use super::state::STATE;
use super::types::{
    AT_POST, DOCKED, FireSlot, GUNS, Gun, HIT_RING_SIZE, SEATED, SLOTS, STAGED_MAX, START_TRAVEL, VERSION,
    WALKING,
};

/// Check the session's enabled modules and reject a death or suit transition in any slot.
fn settings_check() -> Checked {
    if c_api::rx_version.get() != VERSION {
        return Err(c"m5_version");
    }
    if c_api::rx_armed.get() != super::armed()
        || (c_api::death_armed() != 0
            && (c_api::rx_delay.get() != c_api::death_delay()
                || c_api::rx_suit.get() as i32 != c_api::death_suit()))
    {
        return Err(c"modules_armed");
    }
    if c_api::rx_dead.get() != 0 {
        return Err(c"death_at_T");
    }
    for i in 0..SLOTS {
        if c_api::alive(i) == 0 || c_api::lost(i) != 0 || c_api::in_suit(i) != 0 || c_api::suit_tick(i) != 0 {
            return Err(c"death_at_T");
        }
    }
    Ok(())
}

/// Mark changed ships only after a guarded read confirms the ID on the object found here.
fn ships_check() -> Checked {
    c_api::ship_adopt.set(0);
    let mut i = 0;
    while i < c_api::slot_count() && i < SLOTS {
        if c_api::runtime(i) != c_api::slot_runtime(i) {
            if c_api::runtime(i) == 0 || c_api::find_ready() == 0 {
                return Err(c"slot_ship_missing");
            }
            let ship = c_api::ship_find(c_api::runtime(i)).component().ok_or(c"slot_ship_missing")?;
            let id = ship.get(component::RUNTIME_ID).ok_or(c"slot_ship_missing")?;
            if id != c_api::runtime(i) {
                return Err(c"slot_ship_missing");
            }
            c_api::ship_adopt.set(c_api::ship_adopt.get() | (1 << i));
        }
        i += 1;
    }
    Ok(())
}

/// A nonempty post starts with a lower-case letter and ends inside the fixed field.
fn post_check(i: usize) -> Checked {
    let field = c_api::post(i);
    let end = field.iter().position(|&byte| byte == 0).ok_or(c"post_name")?;
    if end == 0 {
        return Ok(());
    }
    if !field[0].is_ascii_lowercase()
        || !field[..end].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        return Err(c"post_name");
    }
    if c_api::post_index(i) == 0 {
        return Err(c"post_unknown");
    }
    Ok(())
}

/// Validate every seat before considering any of the pending starts.
fn seats_check() -> Checked {
    if c_api::rx_missiles.get() != 0 {
        return Err(c"missiles_at_T");
    }
    if !matches!(c_api::rx_foot.get(), SEATED | AT_POST | WALKING | DOCKED) || c_api::rx_walking.get() != 0 {
        return Err(c"foot_at_T");
    }
    for i in 1..SLOTS {
        post_check(i)?;
    }
    for i in 1..SLOTS {
        if c_api::start_kind(i) > START_TRAVEL || c_api::start_post_last(i) != 0 {
            return Err(c"start_kind");
        }
    }
    Ok(())
}

/// Find the gun even for a foreign lease. A readable null controller still goes through pfire_is.
fn gun_bind(i: usize, g: usize) -> Result<Gun, &'static core::ffi::CStr> {
    let object = c_api::gun_find(c_api::lease(i).runtime[g]);
    if c_api::lease(i).foreign[g] != 0 {
        return Err(c"fire_foreign");
    }
    if object.is_null() {
        return Err(c"fire_gun");
    }
    let controller = object.offset(SHOOT_CONTROLLER).read::<Address>().ok_or(c"fire_gun")?;
    if c_api::is_mindless(controller) == 0 {
        return Err(c"fire_controller");
    }
    Ok(Gun {
        object,
        controller,
        runtime: c_api::lease(i).runtime[g],
        flag: c_api::lease(i).flag[g],
        ..Gun::ZERO
    })
}

/// Bind leases in slot and gun order. A refusal leaves earlier bindings staged but unapplied.
fn leases_check() -> Checked {
    STATE.fire.fill(FireSlot::ZERO);
    let mut i = 0;
    while c_api::fire_armed() != 0 && i < SLOTS {
        let wire = c_api::lease(i);
        if wire.count as usize > GUNS || (wire.count != 0 && wire.leased == 0) {
            return Err(c"fire_count");
        }
        STATE.fire.set_at(
            i,
            FireSlot {
                leased: wire.leased,
                count: wire.count,
                empty: wire.empty,
                group: wire.group,
                ..FireSlot::ZERO
            },
        );
        let mut g = 0;
        while g < c_api::lease(i).count as usize {
            let gun = gun_bind(i, g)?;
            STATE.fire.with_mut(|slots| slots[i].guns[g] = gun);
            g += 1;
        }
        i += 1;
    }
    Ok(())
}

/// Make room for both sources of claims before publishing the posts and starts for R1.
pub fn check() -> Checked {
    settings_check()?;
    ships_check()?;
    seats_check()?;
    leases_check()?;
    let forgotten = c_api::hits_forgotten() != 0;
    for i in 0..HIT_RING_SIZE {
        if !forgotten
            && STATE.count.at(i) != 0
            && c_api::hit_tick(i) == STATE.tick.at(i)
            && STATE.count.at(i).wrapping_add(c_api::hit_count(i)) as usize > STAGED_MAX
        {
            return Err(c"hit_ring");
        }
    }
    for k in 2..=SLOTS {
        c_api::post_restore(k);
    }
    for k in 2..=SLOTS {
        c_api::start_restore(k);
    }
    Ok(())
}
