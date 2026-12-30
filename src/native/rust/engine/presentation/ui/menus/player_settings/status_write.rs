//! The readable rows: PLAYER_SLOTS_STATE per slot (slot 1 X4's player's own values, slots 2..N their tables),
//! the PLAYER_SETTINGS status row, and a slot's theme IDs for the spawn check.
use x4::{Address, Row};

use super::c_api;
use super::state::{STATE, count};
use super::types::{
    AT_CLOTHING, AT_LEVEL, AT_PAINT, AT_RESERVE, AT_WAITS, AT_WARES, BLOCK, ID_MAX, KIND_APPLY, KIND_PRESENT,
    KIND_VIEW, PLAYER_SLOTS, REGIONS,
};
use super::world_read::{canonical, logo, player, theme_id, true_player_faction, u64_at, word_at};

/// A text or "-" when empty.
fn or_dash(text: &[u8]) -> &[u8] {
    if text.is_empty() { b"-" } else { text }
}

/// X4's player's own block: every region copied from where canonical finds it, the rest zero.
fn own_block() -> [u8; BLOCK] {
    let mut own = [0u8; BLOCK];
    for region in (0..REGIONS).map(c_api::region) {
        let from = canonical(region.at).expect("pss_canonical");
        c_api::read_bytes(from, &mut own[region.at..region.at + region.size]);
    }
    own
}

/// Readable, per slot (pss_state_text).
pub fn state_text(row: &mut Row<'_>) {
    row.word("");
    let mut k = 1usize;
    while k <= c_api::slot_count() as usize && k <= PLAYER_SLOTS && row.fits() {
        let (values, faction) = if k == 1 {
            if player().is_none() {
                row.append_text("").append_text("slot=1").word("none");
                k += 1;
                continue;
            }
            (own_block(), true_player_faction())
        } else {
            let slot = &STATE.slots[k];
            if slot.used.get() == 0 {
                row.uint("slot", k as u32).word("x");
                k += 1;
                continue;
            }
            (slot.values.get(), Address::new(slot.faction.get().value()))
        };
        let mut level_bytes = [0u8; 4];
        level_bytes.copy_from_slice(&values[AT_LEVEL..AT_LEVEL + 4]);
        let level = f32::from_le_bytes(level_bytes);
        let (mut paint, mut clothing, mut logo_file) = ([0u8; ID_MAX], [0u8; ID_MAX], [0u8; 96]);
        let paint_length = theme_id(word_at(&values, AT_PAINT), &mut paint);
        let clothing_length = theme_id(word_at(&values, AT_CLOTHING), &mut clothing);
        let (logo_length, personal) = logo(faction, &mut logo_file);
        row.append_text(if k > 1 { " " } else { "" })
            .append_text("slot=")
            .append_uint(k as u32)
            .key("wait")
            .append_uint(u32::from(values[AT_WAITS] != 0))
            .append_text("/")
            .append_uint(u32::from(values[AT_WAITS + 1] != 0))
            .flag("reserve", values[AT_RESERVE] != 0)
            .fixed("loadout", f64::from(level), 3)
            .u64(
                "illegal",
                u64_at(&values, AT_WARES + x4::data::ware_vector::proposed::PLAYER_ILLEGAL_WARES_SIZE),
            )
            .chars("paint", or_dash(&paint[..paint_length]))
            .chars("clothing", or_dash(&clothing[..clothing_length]))
            .key("logo")
            .append_chars(or_dash(&logo_file[..logo_length]))
            .append_text(if personal { "/personal" } else { "" });
        k += 1;
    }
}

/// Slot k's paint and clothing theme IDs into `paint` and `clothing` (their lengths; slot 1 X4's player's)
/// (pss_themes_of).
pub fn themes_of(k: usize, paint: &mut [u8], clothing: &mut [u8]) -> (usize, usize) {
    let (paint_at, clothing_at) = if k == 1 {
        (canonical(AT_PAINT), canonical(AT_CLOTHING))
    } else if k <= PLAYER_SLOTS && STATE.slots[k].used.get() != 0 {
        let values = c_api::slot_values(k);
        (Some(values.offset(AT_PAINT)), Some(values.offset(AT_CLOTHING)))
    } else {
        (None, None)
    };
    let paint_length = paint_at.map_or(0, |at| theme_id(at.load_plain::<Address>(), paint));
    let clothing_length = clothing_at.map_or(0, |at| theme_id(at.load_plain::<Address>(), clothing));
    (paint_length, clothing_length)
}

/// The PLAYER_SETTINGS status row (pss_status).
pub fn status(row: &mut Row<'_>) {
    let used = (2..=PLAYER_SLOTS).filter(|&k| STATE.slots[k].used.get() != 0).count() as u32;
    let filled = (2..=PLAYER_SLOTS).filter(|&k| STATE.slots[k].filled.get() != 0).count() as u32;
    let counters = &STATE.counters;
    let reads = |i: usize| {
        (count(&counters.reads_slot[i]), count(&counters.reads_player[i]), count(&counters.reads_stock[i]))
    };
    row.ctext("player_settings", STATE.stage.get())
        .ctext("why", STATE.why.get())
        .key("slots")
        .append_uint(used)
        .append_text("/")
        .append_uint(filled)
        .key("fills")
        .append_i64(count(&counters.fills))
        .append_text("/")
        .append_i64(count(&counters.fill_wares))
        .key("swaps")
        .append_i64(count(&counters.swaps[KIND_APPLY as usize]))
        .append_text("/")
        .append_i64(count(&counters.swaps[KIND_VIEW as usize]))
        .append_text("/")
        .append_i64(count(&counters.swaps[KIND_PRESENT as usize]))
        .key("refused")
        .append_i64(count(&counters.refused))
        .append_text("/")
        .append_ctext(STATE.refused_region.get())
        .i64("swap_refused", count(&counters.swap_refused))
        .key("reads");
    for (i, name) in ["paint:", ",clothing:", ",illegal:"].into_iter().enumerate() {
        let (slot, player, stock) = reads(i);
        row.append_text(name)
            .append_i64(slot)
            .append_text("/")
            .append_i64(player)
            .append_text("/")
            .append_i64(stock);
    }
    let own = STATE.own_id.get().map(|c| c as u8);
    let own_length = own.iter().position(|&c| c == 0).unwrap_or(own.len());
    row.i64("rewrites", count(&counters.rewrites))
        .i64("exchanged", count(&counters.exchanged))
        .chars("own", or_dash(&own[..own_length]))
        .int("installed", STATE.installed.get())
        .int("restored", STATE.restored.get());
}
