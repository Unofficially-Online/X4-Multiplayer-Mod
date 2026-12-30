//! What the C unit sees of player settings while C code still reads it (tools/dev/rust_shell.py), and what the
//! module asks of C: the tables and pin seams the tests read (player_settings/c_shared.h), the near page's
//! search (player_settings/c_kept.h), X4's three functions through pss_fn (tests fill fakes), the neighbours'
//! faction scopes, and plain memory copies of C's memcpy / memcmp / memset.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::patch::CodePage;
use x4::{Address, CText, Row, data};

use super::receipt_write::{entity_own, frame_text};
use super::scopes_write::{
    apply_enter, apply_leave, enter, present_hook, slot_paint_theme, slot_ready, view_enter, view_leave,
};
use super::state::{STATE, SlotTable};
use super::stubs_encode::stub;
use super::types::*;
use super::{
    hooks_install, hooks_restore, hooks_verify, lua_export, pins_verify, settings_arm, status_write,
};
use super::{tables_write, world_read};

/// C's pss_fns: X4's functions the module calls, as C declares them (filled at arming from the image; C tests
/// fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// (macro) -> its properties.
    pub macro_props: Option<extern "C" fn(*mut c_void) -> *mut u8>,
    /// U::FactionClass::HasLicence(holder, type, faction).
    pub has_licence: Option<extern "C" fn(*mut c_void, u32, *mut c_void) -> u8>,
    /// The ware vector's push_back(vector, &ware).
    pub push_back: Option<extern "C" fn(*mut c_void, *const *mut c_void)>,
    /// Theme::GetPaintMod(theme, faction) -> PaintMod*.
    pub theme_paint_mod: Option<extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    /// TagSet::HasTag(tags, &tag) -> bool.
    pub has_tag: Option<extern "C" fn(*mut c_void, *mut c_void) -> u8>,
    /// GetPaintThemeMod(themeid, factionid, UIPaintMod*) -> bool.
    pub paint_theme_mod: Option<extern "C" fn(*const c_char, *const c_char, *mut c_void) -> u8>,
    /// GetAvailablePaintThemes original (NULL -> page trampoline; tests set fake).
    pub avail_themes_orig: Option<extern "C" fn(*mut u8, u32) -> u32>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        macro_props: None,
        has_licence: None,
        push_back: None,
        theme_paint_mod: None,
        has_tag: None,
        paint_theme_mod: None,
        avail_themes_orig: None,
    };

    /// The running image's functions (pss_use_image).
    pub fn from_image() -> Self {
        Self {
            macro_props: Some(data::r#macro::proposed::function::PROPERTIES.as_c_fn()),
            has_licence: Some(data::faction::proposed::function::HAS_LICENCE.as_c_fn()),
            push_back: Some(data::small_vector::proposed::function::PUSH_BACK.as_c_fn()),
            theme_paint_mod: Some(data::theme::proposed::function::GET_PAINT_MOD.as_c_fn()),
            has_tag: Some(data::tags::proposed::function::HAS_CB170.as_c_fn()),
            paint_theme_mod: Some(data::lua::proposed::function::GET_PAINT_THEME_MOD.as_c_fn()),
            avail_themes_orig: None,
        }
    }

    /// Every function is there (pss_arm_using's check, in C's order).
    pub fn complete(&self) -> bool {
        self.macro_props.is_some()
            && self.has_licence.is_some()
            && self.push_back.is_some()
            && self.theme_paint_mod.is_some()
            && self.has_tag.is_some()
            && self.paint_theme_mod.is_some()
    }
}

/// X4's properties of `macro_` (pss_fn.macro_props).
pub fn macro_properties(macro_: Address) -> Address {
    let properties = STATE.functions.get().macro_props.expect("pss_fn.macro_props");
    Address::new(properties(macro_.as_c().cast()) as usize)
}

/// X4's answer whether `holder` holds a licence of `kind` for `faction` (pss_fn.has_licence).
pub fn has_licence(holder: Address, kind: u32, faction: Address) -> u8 {
    let has_licence = STATE.functions.get().has_licence.expect("pss_fn.has_licence");
    has_licence(holder.as_c().cast(), kind, faction.as_c().cast())
}

/// X4's push_back of `ware` onto the ware vector at `vector` (pss_fn.push_back).
pub fn push_back(vector: Address, ware: Address) {
    let push_back = STATE.functions.get().push_back.expect("pss_fn.push_back");
    let ware: *mut c_void = ware.as_c().cast();
    push_back(vector.as_c().cast(), &raw const ware);
}

/// X4's Theme::GetPaintMod(theme, faction) (pss_fn.theme_paint_mod).
pub fn theme_paint_mod(theme: Address, faction: Address) -> Address {
    let f = STATE.functions.get().theme_paint_mod.expect("pss_fn.theme_paint_mod");
    Address::new(f(theme.as_c().cast(), faction.as_c().cast()) as usize)
}

/// X4's TagSet::HasTag(tags, tag) (pss_fn.has_tag).
pub fn has_tag(tags: Address, tag: Address) -> u8 {
    let f = STATE.functions.get().has_tag.expect("pss_fn.has_tag");
    f(tags.as_c().cast(), tag.as_c().cast())
}

/// X4's GetPaintThemeMod(themeid, factionid, out) (pss_fn.paint_theme_mod).
pub fn paint_theme_mod(theme_id: Address, faction_id: *const c_char, out: *mut u8) -> u8 {
    let f = STATE.functions.get().paint_theme_mod.expect("pss_fn.paint_theme_mod");
    f(theme_id.as_c().cast_const().cast(), faction_id, out.cast())
}

/// pss_slot_paint_theme's C shape.
fn slot_paint_theme_c(slot: c_uint, out: *mut *mut c_void) -> c_int {
    let Some(theme) = slot_paint_theme(slot) else {
        return 0;
    };
    Word::from_c(out).expect("pss_slot_paint_theme out").set(theme.as_c().cast());
    1
}

/// The address of slot k's block in the table.
pub fn slot_values(k: usize) -> Address {
    Address::new(field_pointer::<[u8; BLOCK], _>(&STATE.slots[k].values) as usize)
}

/// The address of block offset `at` of the saved bytes.
pub fn saved_at(at: usize) -> Address {
    Address::new(field_pointer::<[u8; BLOCK], _>(&STATE.swap.saved) as usize + at)
}

/// This client's slot faction's ID as X4's `const char *` (pss_own_id).
pub fn own_id_pointer() -> Opaque {
    Opaque::of_value(field_pointer::<[c_char; ID_MAX + 1], _>(&STATE.own_id) as usize)
}

/// The arming refusal text that pss_arm wrote for a pin.
pub fn pin_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; 40], _>(&STATE.pin_why).cast())
}

/// The stubs' page, None before it is found.
pub fn page() -> Option<CodePage<PAGE>> {
    CodePage::from_c(STATE.page.get().as_c())
}

/// The page's address plus `offset` (C's `pss_page + offset`, also with no page).
pub fn page_offset(offset: u32) -> Address {
    STATE.page.get().offset(offset as usize)
}

/// Region `r` of the C table pss_regions.
pub fn region(r: u32) -> Region {
    Region { offset: region_offset(r) as usize, size: region_size(r) as usize, at: region_at(r) as usize }
}

/// A getter whose faction ID argument is rewritten (the C table pss_args).
#[derive(Clone, Copy)]
pub struct Getter {
    /// Its entry, a 9.00 RVA.
    pub rva: u32,
    /// The argument comes in rdx (else rcx).
    pub argument_in_rdx: bool,
    /// The entry's first instructions, copied into the stub.
    pub prologue: [u8; 8],
    /// How many of those bytes.
    pub prologue_length: usize,
}

/// Getter `i` of pss_args.
pub fn getter(i: u32) -> Getter {
    let mut prologue = [0u8; 8];
    memory_copy(prologue.as_mut_ptr(), arg_bytes(i), prologue.len());
    Getter {
        rva: arg_rva(i),
        argument_in_rdx: arg_register(i) != 0,
        prologue,
        prologue_length: arg_prologue(i) as usize,
    }
}

/// Hook `hook`'s first five bytes as X4 has them (pss_hook_orig's bytes).
pub fn hook_original(hook: u32) -> [u8; ENTRY_BYTES] {
    let mut bytes = [0u8; ENTRY_BYTES];
    memory_copy(bytes.as_mut_ptr(), hook_original_at(hook), ENTRY_BYTES);
    bytes
}

/// C's memcpy of `size` bytes from `from` to `to`.
pub fn copy(to: Address, from: Address, size: usize) {
    memory_copy(to.as_c(), from.as_c(), size);
}

/// C's memcpy of `out.len()` bytes from `from` into `out`.
pub fn read_bytes(from: Address, out: &mut [u8]) {
    memory_copy(out.as_mut_ptr(), from.as_c(), out.len());
}

/// C's memcmp of `size` bytes: equal.
pub fn same(a: Address, b: Address, size: usize) -> bool {
    memory_compare(a.as_c(), b.as_c(), size) == 0
}

/// C's memset of `size` bytes to zero.
pub fn zero(to: Address, size: usize) {
    memory_zero(to.as_c(), size);
}

/// pss_entity_own's C shape: the three flags and the level into the caller's out values.
fn entity_own_c(flags: *mut u8, loadout: *mut u32) -> c_int {
    let Some((own, level)) = entity_own() else {
        return 0;
    };
    for (i, value) in own.into_iter().enumerate() {
        Word::from_c(flags.wrapping_add(i)).expect("pss_entity_own flags").set(value);
    }
    Word::from_c(loadout).expect("pss_entity_own loadout").set(level);
    1
}

/// A row of the old (out, capacity) shape over a Rust row writer.
fn row_c(out: *mut c_char, capacity: usize, write: fn(&mut Row<'_>)) -> c_int {
    row(out, capacity, write)
}

x4::c_api! {
    module "presentation/ui/menus/player_settings" prefix x4pss;
    state {
        pss_fn: Functions = STATE.functions;
        pss_slots: [SlotTable; 9] = STATE.slots;
        pss_armed: c_int = STATE.armed;
        pss_installed: c_int = STATE.installed;
        pss_pins_checked: c_int = STATE.pins_checked;
        pss_restored: c_int = STATE.restored;
        pss_done: c_uint = STATE.done;
        pss_page: Address = STATE.page;
        pss_stage: CText = STATE.stage;
        pss_why: CText = STATE.why;
        pss_arm_why: CText = STATE.arm_why;
        pss_refused_region: CText = STATE.refused_region;
        pss_own_id: [c_char; 65] = STATE.own_id;
        pss_swap_slot: Volatile<c_uint> = STATE.swap.slot;
        pss_swap_depth: c_uint = STATE.swap.depth;
        pss_present_on: c_uint = STATE.swap.present_on;
        pss_swaps: [Volatile<i64>; 4] = STATE.counters.swaps;
        pss_refused: Volatile<i64> = STATE.counters.refused;
        pss_rewrites: Volatile<i64> = STATE.counters.rewrites;
        pss_exchanged: Volatile<i64> = STATE.counters.exchanged;
        pss_fills: Volatile<i64> = STATE.counters.fills;
        pss_fill_wares: Volatile<i64> = STATE.counters.fill_wares;
    }
    functions {
        fn pss_pins() -> c_int = flag(pins_verify::pins());
        fn pss_arm_using() -> c_int = flag(settings_arm::arm_using());
        fn pss_pass(tick: u64) -> c_int = flag(hooks_install::pass(tick));
        fn pss_restore() = hooks_restore::restore();
        fn pss_slot_ready(slot: c_uint) -> c_int = flag(slot_ready(slot));
        fn pss_slot_paint_theme(slot: c_uint, out: *mut *mut c_void) -> c_int = slot_paint_theme_c(slot, out);
        fn pss_swap_enter(slot: c_uint, kind: c_uint, cover: c_int) -> c_int = flag(enter(slot, kind, cover != 0));
        fn pss_apply_enter(slot: c_uint) -> c_int = flag(apply_enter(slot));
        fn pss_apply_leave(commit: c_int) -> c_int = flag(apply_leave(commit != 0));
        fn pss_view_enter(slot: c_uint) -> c_int = flag(view_enter(slot));
        fn pss_view_leave() -> c_int = flag(view_leave());
        fn pss_present_hook(enter_scope: c_int) = present_hook(enter_scope != 0);
        fn pss_frame_text(out: *mut c_char, capacity: usize) -> c_int = row_c(out, capacity, frame_text);
        fn pss_entity_own(flags: *mut u8, loadout: *mut u32) -> c_int = entity_own_c(flags, loadout);
        fn pss_state_text(out: *mut c_char, capacity: usize) -> c_int = row_c(out, capacity, status_write::state_text);
        fn pss_status(out: *mut c_char, capacity: usize) -> c_int = row_c(out, capacity, status_write::status);
        fn pss_refresh() = tables_write::refresh();
        fn pss_fill(k: c_uint) -> c_int = flag(tables_write::fill(k as usize));
        fn pss_intact() -> c_int = flag(hooks_verify::intact());
        fn pss_hook_rva(hook: c_uint) -> c_uint = hooks_verify::hook_rva(hook);
        fn pss_hook_orig(hook: c_uint) -> *const u8 = hook_original_at(hook);
        fn pss_vec_has(vector: *const u8, inline_capacity: c_uint, capacity_at: c_uint, size_at: c_uint, value: *const c_void) -> c_int = flag(world_read::vector_holds(Address::new(vector as usize), u64::from(inline_capacity), capacity_at as usize, size_at as usize, Address::new(value as usize)));
        fn pss_vec_size(vector: *const u8) -> u64 = world_read::vector_size(Address::new(vector as usize));
        fn pss_write_stub(page: *mut u8, hook: c_uint) = memory_copy(page, stub(hook).as_ptr(), STUB as usize);
        fn pss_unwind() -> c_int = flag(hooks_install::unwind());
    }
    lua {
        lua_player_settings_pins = lua_export::player_settings_pins;
        lua_player_settings = lua_export::player_settings;
        lua_player_settings_faction = lua_export::player_settings_faction;
        lua_player_settings_state = lua_export::player_settings_state;
        lua_player_settings_status = lua_export::player_settings_status;
        lua_player_settings_themes = lua_export::player_settings_themes;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn image_base() -> Address = "pnat_base";
        fn player() -> Address = "pnat_player()";
        fn pilot_stop() -> u64 = "(uint64_t)pilot_stop";
        fn slot_count() -> c_uint = "(unsigned)pilot_slot_count";
        fn slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn player_faction() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn faction_presentation_open() -> c_int = "(int)(fpres_open != 0)";
        fn faction_presentation_canonical() -> Address = "(unsigned char *)fpres_canonical";
        fn faction_simulation_slot() -> c_int = "(int)(fpres_sim_slot != 0)";
        fn faction_simulation_saved() -> Address = "(unsigned char *)fpres_sim_saved";
        fn trade_scope_open() -> c_int = "(int)(uitrade_scope_open != 0)";
        fn trade_scope_saved() -> Address = "(unsigned char *)uitrade_scope_saved";
        fn faction_view_open() -> c_int = "(int)(uifac_view_open != 0)";
        fn faction_view_saved() -> Address = "(unsigned char *)uifac_view_saved";
        fn faction_armed() -> c_int = "(int)(uifac_armed != 0)";
        fn presented_slot() -> c_uint = "(unsigned)pres_slot";
        fn set_present_hook(on: c_int) = "(void)(pres_settings_hook = on ? pss_present_hook : NULL)";
        fn async_fail(why: CText) = "uirep_async_fail(why)";
        fn alloc_page() -> Address = "pss_alloc_page()";
        fn pin_count() -> c_uint = "pss_pin_count";
        fn pin_holds(i: c_uint) -> c_int = "hash_ok(X4P(pss_pin_tab[i].rva), pss_pin_tab[i].size, pss_pin_tab[i].sha)";
        fn pin_rva(i: c_uint) -> c_uint = "pss_pin_tab[i].rva";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn region_offset(r: c_uint) -> c_uint = "pss_regions[r].offset";
        fn region_size(r: c_uint) -> c_uint = "pss_regions[r].size";
        fn region_at(r: c_uint) -> c_uint = "pss_regions[r].at";
        fn region_name(r: c_uint) -> CText = "pss_regions[r].name";
        fn arg_rva(i: c_uint) -> c_uint = "pss_args[i].rva";
        fn arg_register(i: c_uint) -> c_uint = "(unsigned)pss_args[i].arg";
        fn arg_prologue(i: c_uint) -> c_uint = "(unsigned)pss_args[i].prologue";
        fn arg_bytes(i: c_uint) -> *const u8 = "pss_args[i].bytes";
        fn hook_original_at(hook: c_uint) -> *const u8 = "(hook == PSS_H_PAINT ? pss_paint_orig : hook == PSS_H_THEME_MOD ? pss_theme_mod_orig : hook == PSS_H_AVAIL_THEMES ? pss_avail_themes_orig : hook >= PSS_H_ARG0 ? pss_args[hook - PSS_H_ARG0].bytes : pss_mov_rbx)";
        fn memory_copy(to: *mut u8, from: *const u8, size: usize) = "(void)memcpy(to, from, size)";
        fn memory_compare(a: *const u8, b: *const u8, size: usize) -> c_int = "memcmp(a, b, size)";
        fn memory_zero(to: *mut u8, size: usize) = "(void)memset(to, 0, size)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PSS_BLOCK = BLOCK;
        PSS_AT_PAINT = AT_PAINT;
        PSS_AT_CLOTHING = AT_CLOTHING;
        PSS_AT_LEVEL = AT_LEVEL;
        PSS_AT_WAITS = AT_WAITS;
        PSS_AT_WARES = AT_WARES;
        PSS_AT_RESERVE = AT_RESERVE;
        PSS_REGIONS = REGIONS;
        PSS_R_WARES = REGION_WARES;
        PSS_ARGS = ARGS;
        PSS_H_PAINT = HOOK_PAINT;
        PSS_H_CLOTHING = HOOK_CLOTHING;
        PSS_H_ILLEGAL = HOOK_ILLEGAL;
        PSS_H_REPAINT = HOOK_REPAINT;
        PSS_H_THEME_MOD = HOOK_THEME_MOD;
        PSS_H_THEME_AVAIL = HOOK_THEME_AVAIL;
        PSS_H_AVAIL_THEMES = HOOK_AVAIL_THEMES;
        PSS_H_ARG0 = HOOK_ARG0;
        PSS_HOOKS = HOOKS;
        PSS_STUB = STUB;
        PSS_AVAIL_TRAMP_AT = AVAIL_TRAMP_AT;
        PSS_AVAIL_TRAMP_LEN = AVAIL_TRAMP_LEN;
        PSS_PAGE = PAGE;
        PSS_DEPTH = DEPTH;
        PSS_ID_MAX = ID_MAX;
        PSS_K_APPLY = KIND_APPLY;
        PSS_K_VIEW = KIND_VIEW;
        PSS_K_PRESENT = KIND_PRESENT;
        PSS_COVER = data::entity::COVER;
        PSS_PLAYER_VTABLE = data::player::global::VTABLE.rva;
        PSS_OWNER_SLOT = data::entity::slot::GET_OWNER.0;
        PSS_OWNER_FN = data::entity::proposed::rva::GET_OWNER;
        PSS_PAINT_FN = data::component::proposed::function::PAINT_THEME_FOR_FACTION.rva;
        PSS_REPAINT_FN = data::component::proposed::function::REPAINT_DEFAULT_PAINT_MOD.rva;
        PSS_THEME_MOD_FN = data::theme::proposed::function::GET_PAINT_MOD.rva;
        PSS_THEME_AVAIL_FN = data::theme::proposed::function::IS_AVAILABLE.rva;
        PSS_AVAIL_THEMES_FN = data::lua::proposed::function::GET_AVAILABLE_PAINT_THEMES.rva;
        PSS_PAINT_THEME_MOD_FN = data::lua::proposed::function::GET_PAINT_THEME_MOD.rva;
        PSS_HAS_TAG_FN = data::tags::proposed::function::HAS_CB170.rva;
        PSS_TAG_HIDDEN = data::tags::proposed::global::TAG_HIDDEN.rva;
        PSS_OBJECT_PAINT = data::component::proposed::PAINT_MOD;
        PSS_OBJECT_PAINT_DEFAULT = data::component::proposed::PAINT_MOD_DEFAULT;
        PSS_THEME_TAGS = data::theme::proposed::TAGS;
        PSS_CLOTHING_FN = data::npc::proposed::function::CLOTHING_THEME_FOR_FACTION.rva;
        PSS_CLOTHING_GO = data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_THEME_PATH.rva;
        PSS_CLOTHING_DEFAULT = data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_DEFAULT_PATH.rva;
        PSS_CLOTHING_STOCK = data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_AFTER_ENTRY.rva;
        PSS_ILLEGAL_FN = data::ware::proposed::function::IS_ILLEGAL_TO.rva;
        PSS_MACRO_PROPS = data::r#macro::proposed::function::PROPERTIES.rva;
        PSS_HAS_LICENCE = data::faction::proposed::function::HAS_LICENCE.rva;
        PSS_PUSH_BACK = data::small_vector::proposed::function::PUSH_BACK.rva;
        PSS_THEME_ID = data::theme::proposed::ID;
        PSS_FACTION_DATA = data::faction::proposed::DATA;
        PSS_LOGO_FILE = data::faction_data::proposed::LOGO_FILE;
        PSS_LOGO_PERSONAL = data::faction_data::proposed::LOGO_PERSONAL;
        PSS_WARE_LIST = data::ware::proposed::ILLEGAL_FACTIONS;
        PSS_WARE_FLAGS = data::ware::proposed::FLAGS;
        PSS_WARE_LICENCE = data::ware::proposed::LICENCE_TYPE;
    }
    layouts {
        type pss_fns = Functions {
            macro_props: macro_props,
            has_licence: has_licence,
            push_back: push_back,
            theme_paint_mod: theme_paint_mod,
            has_tag: has_tag,
            paint_theme_mod: paint_theme_mod,
            avail_themes_orig: avail_themes_orig,
        };
        type pss_slot_t = SlotTable { values: values, faction: faction, used: used, filled: filled };
    }
    c_includes {
        "presentation/ui/menus/player_settings/c_kept.h";
    }
}
