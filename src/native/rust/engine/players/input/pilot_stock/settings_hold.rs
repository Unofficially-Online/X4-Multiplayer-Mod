//! The control options the stock path reads (C: pilot_stock/settings.h). Each is held at the session's value:
//! one turned over in X4's options menu is put back as soon as X4's UI has run (pres_ui_move) and before
//! every step's receipt and replay. Every step's receipt carries their fingerprint, with samples of the
//! steering response curve (its points live on the heap: sampled, not held). The names of the held settings
//! stay C (c_shared.h).
use core::sync::atomic::Ordering;

use x4::data::{game_parameters, input, input_config, options};
use x4::{Address, CText, image};

use super::c_api;
use super::record_encode::fnv;
use super::state::STATE;
use super::types::HELD;

/// Where a held setting lives.
#[derive(Clone, Copy)]
enum Place {
    /// An option byte: X4's global at this 9.00 RVA, relocated per build (C's X4B(base, rva)).
    Option(u32),
    /// A byte of X4's input object at this offset.
    Input(usize),
    /// A field of X4's input configuration (game_parameters) at this offset.
    Config(usize),
}

/// One held setting: its place and its length in bytes (8 at most).
#[derive(Clone, Copy)]
struct Held {
    /// Where it lives.
    place: Place,
    /// Its length in bytes: 1, 4 or 8.
    bytes: usize,
}

/// X4's input object and its configuration, as this step reads them.
#[derive(Clone, Copy)]
struct Objects {
    /// X4's input object (input.manager's value).
    input: Address,
    /// X4's input configuration (game_parameters' instance).
    config: Address,
}

/// An option byte's length.
const BYTE: u32 = 1;

/// An option word's length (X4's 4-byte aim assist values).
const WORD: u32 = 4;

/// The option globals held, each with its length in bytes; every byte is held on its own (C: pstk_options).
const OPTION_GROUPS: [(u32, u32); 7] = [
    (options::global::OPTION_AUTOROLL.rva, BYTE),
    (options::global::OPTION_STOP_SHIP_IN_MENUS.rva, BYTE),
    (options::global::OPTION_AIM_ASSIST.rva, WORD),
    (options::global::OPTION_AIM_ASSIST_MODE.rva, WORD),
    (options::global::OPTION_COLLISION_ASSIST.rva, BYTE),
    (options::global::OPTION_TOGGLE_BOOST.rva, BYTE),
    (options::global::OPTION_FORCE_SHOOT_AT_CURSOR.rva, BYTE),
];

/// A player's own option byte while `own` (pstk_own_options): the aim assist words, "shoot at the cursor" and those a
/// ship is flown by, neither held nor in the receipt (C: pstk_own_option, which says why).
const fn own_option(rva: u32, own: bool) -> bool {
    let assist = options::global::OPTION_AIM_ASSIST.rva;
    let force = options::global::OPTION_FORCE_SHOOT_AT_CURSOR.rva;
    let roll = options::global::OPTION_AUTOROLL.rva;
    let avoid = options::global::OPTION_COLLISION_ASSIST.rva;
    let boost = options::global::OPTION_TOGGLE_BOOST.rva;
    let menus = options::global::OPTION_STOP_SHIP_IN_MENUS.rva;
    let flight = rva == roll || rva == avoid || rva == boost || rva == menus;
    own && ((rva >= assist && rva < assist + 2 * WORD) || rva == force || flight)
}

/// The input object's fields held, each with its length in bytes; every byte is held on its own (C:
/// pstk_input_fields). Inverted steering is two bytes (one per axis), yaw into roll X4's int mode.
const INPUT_GROUPS: [(usize, usize); 2] = [
    (input::proposed::INVERTED_STEERING, 2 * size_of::<u8>()),
    (input::proposed::YAW_INTO_ROLL, size_of::<i32>()),
];

/// The input configuration's fields held whole, each with its type's length (C: pstk_config_fields): the
/// keyboard throttle's rate, the wheel's throttle step, yaw into roll's fade bounds by time and by
/// deflection, the aim assist's cone and range.
const CONFIG_FIELDS: [(usize, usize); 8] = [
    (input_config::proposed::SETTINGS, size_of::<f32>()),
    (input_config::proposed::WHEEL_STEP, size_of::<f32>()),
    (input_config::proposed::YAW_ROLL_FADE_START_TIME, size_of::<f64>()),
    (input_config::proposed::YAW_ROLL_FADE_END_TIME, size_of::<f64>()),
    (input_config::proposed::YAW_ROLL_FADE_START_DEFLECTION, size_of::<f32>()),
    (input_config::proposed::YAW_ROLL_FADE_END_DEFLECTION, size_of::<f32>()),
    (input_config::proposed::AIM_ASSIST_ANGLE, size_of::<f32>()),
    (input_config::proposed::AIM_ASSIST_RANGE, size_of::<f32>()),
];

/// The held settings in C's order: the option bytes, the input object's bytes, the configuration's fields.
const TABLE: [Held; HELD] = held_table();

/// Where the steering response curve is sampled (C's samples in pstk_settings_using).
const CURVE_SAMPLES: [f32; 6] = [0.0, 0.1, 0.25, 0.5, 0.75, 1.0];

/// FNV-1a 64's offset basis: the fingerprint's start.
const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

/// The held settings table from the groups, byte by byte where C holds bytes; exactly PSTK_HELD of them.
const fn held_table() -> [Held; HELD] {
    let mut table = [Held { place: Place::Input(0), bytes: 0 }; HELD];
    let mut n = 0;
    let mut group = 0;
    while group < OPTION_GROUPS.len() {
        let (rva, count) = OPTION_GROUPS[group];
        let mut byte: u32 = 0;
        while byte < count {
            table[n] = Held { place: Place::Option(rva + byte), bytes: 1 };
            n += 1;
            byte += 1;
        }
        group += 1;
    }
    group = 0;
    while group < INPUT_GROUPS.len() {
        let (offset, count) = INPUT_GROUPS[group];
        let mut byte = 0;
        while byte < count {
            table[n] = Held { place: Place::Input(offset + byte), bytes: 1 };
            n += 1;
            byte += 1;
        }
        group += 1;
    }
    let mut field = 0;
    while field < CONFIG_FIELDS.len() {
        let (offset, bytes) = CONFIG_FIELDS[field];
        table[n] = Held { place: Place::Config(offset), bytes };
        n += 1;
        field += 1;
    }
    assert!(n == HELD, "PSTK_HELD: a held setting per option byte, input byte and configuration field");
    table
}

impl Held {
    /// Its address in this step's X4 (C: pstk_held_field).
    fn at(self, base: Address, objects: Objects) -> Address {
        match self.place {
            Place::Option(rva) => image::address_in(base, rva),
            Place::Input(offset) => objects.input.offset(offset),
            Place::Config(offset) => objects.config.offset(offset),
        }
    }
}

/// The canonical session byte for each user-editable control option and input field (verified in X4.exe 9.00
/// & 634655: autoroll=1, stopshipinmenu=0 [FORCED], collisionassist=1, toggleboost2=0, invert_mouse_yaw=0,
/// invert_mouse_roll=1, yaw_into_roll=0). Aim assist and shoot-at-cursor are each player's own options
/// (`own_option`) and `CONFIG_FIELDS` come from `parameters.xml` (mod-symmetric), so those return `None`
/// and keep their read values (C: pstk_canonical_byte).
const fn canonical_value(place: Place) -> Option<u8> {
    match place {
        Place::Option(rva) => {
            if rva == options::global::OPTION_AUTOROLL.rva
                || rva == options::global::OPTION_COLLISION_ASSIST.rva
            {
                Some(1)
            } else if rva == options::global::OPTION_STOP_SHIP_IN_MENUS.rva
                || rva == options::global::OPTION_TOGGLE_BOOST.rva
            {
                Some(0)
            } else {
                None
            }
        }
        Place::Input(offset) => {
            if offset == input::proposed::INVERTED_STEERING + 1 {
                Some(1)
            } else {
                Some(0)
            }
        }
        Place::Config(_) => None,
    }
}

/// X4's input object and its configuration by the guarded sample read; None when either is unreadable or NULL
/// (C: pstk_settings_objects).
fn objects(base: Address) -> Option<Objects> {
    if base.is_null() {
        return None;
    }
    let mut input_object = Address::NULL;
    if !c_api::sample_address(image::address_in(base, input::global::MANAGER.rva), &mut input_object)
        || input_object.is_null()
    {
        return None;
    }
    let mut config = Address::NULL;
    if !c_api::sample_address(image::address_in(base, game_parameters::global::INSTANCE.rva), &mut config)
        || config.is_null()
    {
        return None;
    }
    Some(Objects { input: input_object, config })
}

/// The first `bytes` of `value` stored at `at` as C's memcpy into X4's data (no guard, as C's).
fn store_bytes(at: Address, value: &[u8; 8], bytes: usize) {
    match bytes {
        1 => at.store_plain(value[0]),
        4 => at.store_plain::<[u8; 4]>([value[0], value[1], value[2], value[3]]),
        8 => at.store_plain(*value),
        _ => unreachable!("a held setting is 1, 4 or 8 bytes"),
    }
}

/// Every setting read: the first time user-editable session options are reset to canonical defaults (in case
/// the player changed them in X4's Lobby/start menu before an in-place start) and game parameters are noted;
/// later a changed one is put back with its name noted (C: pstk_settings_hold; the first time an unreadable
/// one ends it, later it is passed over).
pub fn settings_hold(base: Address) {
    let Some(objects) = objects(base) else {
        return;
    };
    let set = STATE.held_set.get() != 0;
    let mut values = STATE.held_values.get();
    let own = STATE.own_options.get() != 0;
    for (i, held) in TABLE.iter().enumerate() {
        if matches!(held.place, Place::Option(rva) if own_option(rva, own)) {
            continue;
        }
        let at = held.at(base, objects);
        let mut now = [0u8; 8];
        if !c_api::sample_bytes(at, &mut now, held.bytes) {
            if !set {
                STATE.held_values.set(values);
                return;
            }
            continue;
        }
        if !set {
            if let Some(canonical) = canonical_value(held.place) {
                values[i][0] = canonical;
                if now[0] != canonical {
                    store_bytes(at, &values[i], 1);
                }
            } else {
                values[i][..held.bytes].copy_from_slice(&now[..held.bytes]);
            }
        } else if values[i][..held.bytes] != now[..held.bytes] {
            store_bytes(at, &values[i], held.bytes);
            STATE.held_last.set(c_api::held_name(i));
            STATE.held_back.fetch_add(1, Ordering::SeqCst);
        }
    }
    STATE.held_values.set(values);
    STATE.held_set.set(1);
}

/// X4's UI has run in this frame: what its options menu changed goes back before anything else reads it (C:
/// pstk_settings_after_ui; only in stock mode, once the values are noted).
pub fn settings_after_ui() {
    if c_api::stock_live() && STATE.held_set.get() != 0 {
        settings_hold(c_api::native_base());
    }
}

/// Test only (gate.pilot_settings_poke): turn held setting `i` over on this client, as a menu would; its
/// name, NULL past the last or before the values are noted (C: pstk_settings_poke).
pub fn settings_poke(i: u32) -> CText {
    let index = usize::try_from(i).expect("pstk_settings_poke: i");
    if index >= HELD || STATE.held_set.get() == 0 || !c_api::native_live() {
        return CText::NULL;
    }
    let Some(objects) = objects(c_api::native_base()) else {
        return CText::NULL;
    };
    let at = TABLE[index].at(c_api::native_base(), objects);
    at.store_plain(at.load_plain::<u8>() ^ 1);
    c_api::held_name(index)
}

/// The receipt's fingerprint of the options and the steering response curve; 0 when one cannot be read (C:
/// pstk_settings_using). The option and input bytes go in as one run, each configuration field on its own.
pub fn settings_using(base: Address) -> u64 {
    let mut bytes = [0u8; HELD];
    let mut n = 0;
    let own = STATE.own_options.get() != 0;
    for held in &TABLE {
        if let Place::Option(rva) = held.place {
            if own_option(rva, own) {
                bytes[n] = 0;
            } else if !c_api::sample_byte(image::address_in(base, rva), &mut bytes[n]) {
                return 0;
            }
            n += 1;
        }
    }
    let Some(objects) = objects(base) else {
        return 0;
    };
    for held in &TABLE {
        if let Place::Input(offset) = held.place {
            if !c_api::sample_byte(objects.input.offset(offset), &mut bytes[n]) {
                return 0;
            }
            n += 1;
        }
    }
    let mut h = fnv(&bytes[..n], FNV_START);
    for held in &TABLE {
        if let Place::Config(offset) = held.place {
            let mut field = [0u8; 8];
            if !c_api::sample_bytes(objects.config.offset(offset), &mut field, held.bytes) {
                return 0;
            }
            h = fnv(&field[..held.bytes], h);
        }
    }
    let curve = objects.config.offset(input_config::proposed::STEERING_CURVE);
    for x in CURVE_SAMPLES {
        if !c_api::curve_known() {
            break;
        }
        h = fnv(&c_api::curve(curve, x).to_ne_bytes(), h);
    }
    h | 1
}

/// This PC's aim assist mode, the other aim assist word and "shoot at the cursor" (each one byte;
/// 0 unread) for the status row's own= (C: pstk_own_values).
pub fn own_values() -> [u8; 3] {
    let mut values = [0u8; 3];
    let base = c_api::native_base();
    for (value, rva) in values.iter_mut().zip([
        options::global::OPTION_AIM_ASSIST_MODE.rva,
        options::global::OPTION_AIM_ASSIST.rva,
        options::global::OPTION_FORCE_SHOOT_AT_CURSOR.rva,
    ]) {
        if base.is_null() || !c_api::sample_byte(image::address_in(base, rva), value) {
            *value = 0;
        }
    }
    values
}

/// X4's range handler maps a one-way throttle onto the forward half of a two-way axis.
pub fn one_way_bits(value: u32) -> u32 {
    ((f32::from_bits(value) + 1.0) * 0.5).to_bits()
}

/// The own options are the eight aim assist bytes, "shoot at the cursor" and those a ship is flown by, and only with
/// the setting on.
#[test]
fn own_options_are_the_aim_assist_shoot_at_cursor_and_the_flight() {
    let options = TABLE.iter().filter_map(|held| match held.place {
        Place::Option(rva) => Some(rva),
        _ => None,
    });
    assert_eq!(options.clone().filter(|&rva| own_option(rva, true)).count(), 13);
    assert!(own_option(options::global::OPTION_AUTOROLL.rva, true));
    assert!(options.clone().all(|rva| !own_option(rva, false)));
    assert!(own_option(options::global::OPTION_TOGGLE_BOOST.rva, true));
    assert!(own_option(options::global::OPTION_STOP_SHIP_IN_MENUS.rva, true));
    assert!(own_option(options::global::OPTION_COLLISION_ASSIST.rva, true));
}

/// Full travel of a one-way lever covers only the forward half of the replay axis.
#[test]
fn one_way_lever_has_no_reverse_range() {
    for (raw, expected) in [(-1.0_f32, 0.0_f32), (-0.5, 0.25), (0.0, 0.5), (1.0, 1.0)] {
        assert_eq!(one_way_bits(raw.to_bits()), expected.to_bits());
    }
}

/// Every user-editable session flight option and input field has an explicit canonical byte matching X4 9.00 /
/// 634655 defaults (and X4-MP's forced stopshipinmenu=0); own options and game parameters stay unforced.
#[test]
fn canonical_values_match_x4_session_defaults() {
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_AUTOROLL.rva)), Some(1));
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_STOP_SHIP_IN_MENUS.rva)), Some(0));
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_COLLISION_ASSIST.rva)), Some(1));
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_TOGGLE_BOOST.rva)), Some(0));
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_AIM_ASSIST.rva)), None);
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_AIM_ASSIST_MODE.rva)), None);
    assert_eq!(canonical_value(Place::Option(options::global::OPTION_FORCE_SHOOT_AT_CURSOR.rva)), None);
    assert_eq!(canonical_value(Place::Input(input::proposed::INVERTED_STEERING)), Some(0));
    assert_eq!(canonical_value(Place::Input(input::proposed::INVERTED_STEERING + 1)), Some(1));
    for byte in 0..4 {
        assert_eq!(canonical_value(Place::Input(input::proposed::YAW_INTO_ROLL + byte)), Some(0));
    }
    for (offset, _) in CONFIG_FIELDS {
        assert_eq!(canonical_value(Place::Config(offset)), None);
    }
    let forced = TABLE.iter().filter(|h| canonical_value(h.place).is_some()).count();
    assert_eq!(forced, 10);
}
