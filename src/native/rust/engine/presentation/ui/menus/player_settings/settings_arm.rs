//! Arming, on the UI thread before the first tick, after gate.ui_faction: the pins checked, X4's functions taken
//! from the image, every entry still X4's, the state cleared; the hooks go in at the replay's first pass.
use x4::c::Opaque;
use x4::{CText, Row, os};

use super::c_api::{self, Functions};
use super::hooks_verify::{Entry, entry_of};
use super::pins_verify::pins;
use super::state::{STATE, clear};
use super::tables_write::refresh;
use super::types::{BLOCK, HOOKS};

/// The reason arming refused; always false (pss_refuse).
fn refuse(why: CText) -> bool {
    STATE.arm_why.set(why);
    false
}

/// Arms with X4's functions in place: true, or false and why (pss_arm_using).
pub fn arm_using() -> bool {
    if STATE.armed.get() != 0 {
        return true;
    }
    if c_api::faction_armed() == 0 {
        return refuse(CText::of(c"needs_ui_faction"));
    }
    if !STATE.functions.get().complete() {
        return refuse(CText::of(c"functions"));
    }
    if (0..HOOKS).any(|hook| entry_of(hook) != Entry::X4) {
        return refuse(CText::of(c"entry_changed"));
    }
    for slot in &STATE.slots {
        slot.values.set([0; BLOCK]);
        slot.faction.set(Opaque::NULL);
        slot.used.set(0);
        slot.filled.set(0);
    }
    STATE.own_id.set_at(0, 0);
    let swap = &STATE.swap;
    swap.slot.set(0);
    swap.depth.set(0);
    swap.player.set(x4::Address::new(0));
    swap.cover_on.set(0);
    swap.present_on.set(0);
    STATE.done.set(0);
    STATE.installed.set(0);
    STATE.restored.set(1);
    let counters = &STATE.counters;
    counters
        .swaps
        .iter()
        .chain(&counters.reads_slot)
        .chain(&counters.reads_player)
        .chain(&counters.reads_stock)
        .for_each(clear);
    for counter in [
        &counters.refused,
        &counters.rewrites,
        &counters.exchanged,
        &counters.fills,
        &counters.fill_wares,
        &counters.swap_refused,
    ] {
        clear(counter);
    }
    STATE.stage.set(CText::of(c"armed"));
    STATE.why.set(CText::of(c"-"));
    STATE.arm_why.set(CText::of(c"-"));
    STATE.refused_region.set(CText::of(c"-"));
    STATE.armed.set(1);
    c_api::set_present_hook(1);
    refresh();
    true
}

/// gate.player_settings(): the pins checked and X4's functions set, then the arming above (pss_arm).
pub fn arm() -> bool {
    if STATE.armed.get() != 0 {
        return arm_using();
    }
    if c_api::issued() != 0 {
        return refuse(CText::of(c"after_first_tick"));
    }
    if os::thread_id() != c_api::ui_thread() {
        return refuse(CText::of(c"thread"));
    }
    if !pins() {
        let rva = c_api::pin_failed_rva();
        STATE.pin_why.with_mut(|text| {
            Row::begin(text).append_text("pins_player_settings:").append_hex(rva);
        });
        return refuse(c_api::pin_why_text());
    }
    STATE.functions.set(Functions::from_image());
    arm_using()
}

/// The reason text "pins_player_settings:<rva>" (also the Lua surface's).
pub fn pins_reason(rva: u32, out: &mut [u8]) -> usize {
    let mut row = Row::begin(out);
    row.append_text("pins_player_settings:").append_hex(rva);
    row.len()
}

/// The arming refusal's reason as bytes.
pub fn arm_why() -> &'static [u8] {
    STATE.arm_why.get().bytes().unwrap_or_default()
}
