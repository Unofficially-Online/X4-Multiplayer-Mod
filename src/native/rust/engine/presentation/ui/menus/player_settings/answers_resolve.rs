//! X4's three readers answered per owner faction (paint theme, clothing theme, ware illegal) and the getters'
//! faction ID argument: X4 calls these through the entry stubs, on any thread; the same world gives the same
//! answer everywhere.
use x4::c::Opaque;
use x4::{Address, data, image, os};

use super::c_api;
use super::state::{STATE, bump};
use super::types::{AT_CLOTHING, AT_PAINT, AT_WARES, AVAIL_TRAMP_AT, AvailThemesFn, KIND_APPLY};
use super::world_read::{
    canonical, is_player, live, load_pointer, slot_of, true_player_faction, vector_holds, wares_hold,
};

/// An X4 pointer argument as an address.
fn address_of(pointer: Opaque) -> Address {
    Address::new(pointer.value())
}

/// An address as X4's pointer.
fn opaque_of(address: Address) -> Opaque {
    Opaque::of_value(address.value())
}

/// 0x6d83b0's whole body: the paint theme `object` gets for `faction` (pss_paint_for).
pub extern "C" fn paint_for(object: Opaque, faction: Opaque) -> Opaque {
    let (object, faction) = (address_of(object), address_of(faction));
    let counters = &STATE.counters;
    let k = slot_of(faction);
    if k != 0 {
        bump(&counters.reads_slot[0]);
        let theme = load_pointer(live(k, AT_PAINT));
        if !theme.is_null() {
            return opaque_of(theme);
        }
    } else if is_player(faction) {
        let own = canonical(AT_PAINT);
        if STATE.swap.slot.get() != 0 {
            bump(&counters.reads_player[0]);
        } else {
            bump(&counters.reads_stock[0]);
        }
        if let Some(own) = own {
            let theme = load_pointer(own);
            if !theme.is_null() {
                return opaque_of(theme);
            }
        }
    } else {
        bump(&counters.reads_stock[0]);
    }
    let properties = c_api::macro_properties(load_pointer(object.offset(data::component::MACRO)));
    opaque_of(load_pointer(properties.offset(data::macro_properties::proposed::DEFAULT_PAINT_THEME)))
}

/// 0x6bf530's choice: 0 X4's own path, 1 the NPC macro's default theme, else the theme (pss_clothing_for).
pub extern "C" fn clothing_for(_npc: Opaque, faction: Opaque) -> usize {
    let faction = address_of(faction);
    let counters = &STATE.counters;
    let k = if STATE.armed.get() != 0 { slot_of(faction) } else { 0 };
    if k != 0 {
        bump(&counters.reads_slot[1]);
        let theme = load_pointer(live(k, AT_CLOTHING));
        return if theme.is_null() { 1 } else { theme.value() };
    }
    if STATE.swap.slot.get() != 0 && is_player(faction) {
        let own = canonical(AT_CLOTHING);
        bump(&counters.reads_player[1]);
        let theme = own.map_or(Address::new(0), load_pointer);
        return if theme.is_null() { 1 } else { theme.value() };
    }
    bump(&counters.reads_stock[1]);
    0
}

/// 0x8fa710's whole body: `ware` is illegal to `faction`, unless a licence of `holder` makes it legal
/// (pss_illegal_to).
pub extern "C" fn illegal_to(ware: Opaque, faction: Opaque, holder: Opaque) -> u64 {
    let (ware, faction_at, holder_at) = (address_of(ware), address_of(faction), address_of(holder));
    let counters = &STATE.counters;
    let illegal = if faction_at.is_null() {
        let list = data::ware::proposed::ILLEGAL_FACTIONS
            + data::ware_faction_vector::proposed::ILLEGAL_FACTIONS_SIZE;
        !load_pointer(ware.offset(list)).is_null()
    } else {
        let k = slot_of(faction_at);
        if k != 0 {
            bump(&counters.reads_slot[2]);
            wares_hold(live(k, AT_WARES), ware)
        } else if is_player(faction_at) {
            let own = canonical(AT_WARES);
            if STATE.swap.slot.get() != 0 {
                bump(&counters.reads_player[2]);
            } else {
                bump(&counters.reads_stock[2]);
            }
            own.is_some_and(|own| wares_hold(own, ware))
        } else {
            bump(&counters.reads_stock[2]);
            vector_holds(
                ware.offset(data::ware::proposed::ILLEGAL_FACTIONS),
                u64::from(data::ware_faction_vector::proposed::ILLEGAL_FACTIONS_INLINE_CAPACITY),
                data::ware_faction_vector::proposed::ILLEGAL_FACTIONS_CAPACITY,
                data::ware_faction_vector::proposed::ILLEGAL_FACTIONS_SIZE,
                faction_at,
            )
        }
    };
    let flags = ware.offset(data::ware::proposed::FLAGS).load_plain::<u8>();
    if flags & 2 == 0 && !illegal {
        return 0;
    }
    let licence = ware.offset(data::ware::proposed::LICENCE_TYPE).load_plain::<u32>();
    if licence == 0 || holder_at.is_null() {
        return 1;
    }
    if c_api::has_licence(holder_at, licence, faction_at) != 0 { 0 } else { 1 }
}

/// The getters by faction ID: "player" in a menu of this client's slot (the view or the presentation open on the
/// UI thread) is this slot's faction (pss_faction_arg). While the presentation has exchanged the two factions' names
/// (faction present) "player" already is this slot's faction and its own ID names player 1's: the argument stays.
pub extern "C" fn faction_argument(id: Opaque) -> Opaque {
    let swap = &STATE.swap;
    if STATE.armed.get() == 0
        || id.is_null()
        || swap.slot.get() == 0
        || u32::from(swap.kind.at(0)) == KIND_APPLY
        || STATE.own_id.at(0) == 0
        || os::thread_id() != c_api::ui_thread()
    {
        return id;
    }
    let mut head = [0u8; 7];
    if !address_of(id).read_into(&mut head) || head != *b"player\0" {
        return id;
    }
    if c_api::faction_presentation_open() != 0 {
        bump(&STATE.counters.exchanged);
        return id;
    }
    bump(&STATE.counters.rewrites);
    c_api::own_id_pointer()
}

/// Theme lookup faction aliasing: X4's paint themes (libraries/themes.xml and DLCs/mods) only carry a
/// `<group faction="player"/>` entry and fall back to error_theme (paintmod_0015). A slot's own company
/// faction (x4lan_player2..N) therefore aliases to the canonical player faction when querying a theme's group map
/// (pss_theme_faction).
pub extern "C" fn theme_faction(faction: Opaque) -> Opaque {
    let faction_at = address_of(faction);
    if slot_of(faction_at) != 0 { opaque_of(true_player_faction()) } else { faction }
}

/// 0x6d82e0's whole body: apply object's default paint mod for faction, resolving slot k's chosen theme with
/// canonical player group lookup so x4lan_player2..N ships get their chosen paint instead of error_theme
/// (pss_repaint).
pub extern "C" fn repaint(object: Opaque, faction: Opaque) {
    let theme = paint_for(object, faction);
    if theme.is_null() {
        return;
    }
    let paint_mod = c_api::theme_paint_mod(address_of(theme), address_of(theme_faction(faction)));
    if !paint_mod.is_null() {
        let object = address_of(object);
        object.offset(data::component::proposed::PAINT_MOD).store_plain(paint_mod);
        object.offset(data::component::proposed::PAINT_MOD_DEFAULT).store_plain(1u8);
    }
}

/// 0xe444c0's faction choice for Theme::IsAvailable(theme, bp, faction, is_permit):
/// 0 leaves r8 untouched (stock path: Player 1, NPCs, NULL), 1 rejects hidden themes (return false immediately),
/// else returns canonical player faction pointer to substitute for r8 (pss_theme_avail_faction).
pub extern "C" fn theme_avail_faction(theme: Opaque, faction: Opaque) -> usize {
    let faction_at = address_of(faction);
    if slot_of(faction_at) == 0 {
        return 0;
    }
    if faction_at == c_api::player_faction()
        && c_api::has_tag(
            address_of(theme).offset(data::theme::proposed::TAGS),
            image::address(data::tags::proposed::global::TAG_HIDDEN.rva),
        ) != 0
    {
        return 1;
    }
    true_player_faction().value()
}

/// 0x187490's whole body: GetAvailablePaintThemes(UIPaintTheme *result, uint32_t resultlen). Calls X4's original
/// body via its trampoline (or test fake), then fixes each entry's Icon ware ID for x4lan_player2..N where X4's
/// inline theme->faction_map lookup fell back to error_theme (pss_avail_themes).
pub extern "C" fn avail_themes(result: Opaque, resultlen: u32) -> u32 {
    let count = match STATE.functions.get().avail_themes_orig {
        Some(orig) => orig(address_of(result).as_c().cast(), resultlen),
        None => {
            let tramp =
                c_api::page_offset(AVAIL_TRAMP_AT).as_c_fn::<AvailThemesFn>().expect("pss_avail_tramp");
            tramp(result, resultlen)
        }
    };
    if count == 0 || result.is_null() || STATE.armed.get() == 0 || slot_of(c_api::player_faction()) == 0 {
        return count;
    }
    let base = address_of(result);
    let limit = count.min(resultlen);
    for i in 0..limit {
        let entry = base.offset(0x20 * i as usize);
        let id = load_pointer(entry);
        if id.is_null() {
            continue;
        }
        let mut first = [0u8; 1];
        if !id.read_into(&mut first) || first[0] == 0 {
            continue;
        }
        let mut paint_mod = [0u8; 0x20];
        if c_api::paint_theme_mod(id, c"player".as_ptr(), paint_mod.as_mut_ptr()) != 0 {
            let mut ware_bytes = [0u8; 8];
            ware_bytes.copy_from_slice(&paint_mod[0x10..0x18]);
            let ware = u64::from_le_bytes(ware_bytes);
            if ware != 0 {
                entry.offset(0x18).store_plain(ware);
            }
        }
    }
    count
}
