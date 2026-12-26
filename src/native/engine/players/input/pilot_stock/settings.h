/* Pilot stock, part: the control options the stock path reads: in every step's receipt, held at the session's
 * values (it moves to Rust; the names of the held settings: c_shared.h). */

/* ---- The options ---- */

/* Settings the stock path reads that are user options; the response curve is
 * sampled through its own evaluator (its points live on the heap). */
/* Option bytes: auto roll, stop ship in menus, aim assist (eight), collision avoidance, boost toggle, shoot
 * at the cursor. */
static uint32_t pstk_one_way_bits(uint32_t value) {
    float f;
    memcpy(&f, &value, 4);
    f = (f + 1.0f) * 0.5f;
    memcpy(&value, &f, 4);
    return value;
}
static const unsigned pstk_options[] = {0x2f4b9be, 0x2f4b9bf, 0x2f4b9c0, 0x2f4b9c1, 0x2f4b9c2,
                                        0x2f4b9c3, 0x2f4b9c4, 0x2f4b9c5, 0x2f4b9c6, 0x2f4b9c7,
                                        0x2f4b9cc, 0x38f52d7, 0x38f52d8};
/* With pstk_own_options: a player's own option, neither held nor in the receipt: the aim assist
 * words (X4's only simulation reader, the player aim, runs on the record's bits: pstk_aim),
 * "shoot at the cursor" (read by the capture on its own PC), and those a ship is flown by: auto roll,
 * collision avoidance, boost toggle, stop ship in menus (c_kept_flight.h). */
static int pstk_own_option(unsigned rva) {
    const unsigned assist = X4_RVA_OPTIONS_OPTION_AIM_ASSIST;
    return pstk_own_options &&
           ((rva >= assist && rva < assist + 8u) || rva == X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR ||
            rva == X4_RVA_OPTIONS_OPTION_AUTOROLL || rva == X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST ||
            rva == X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST || rva == X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS);
}
/* This PC's aim assist mode, the other aim assist word and "shoot at the cursor" (one byte each;
 * 0 unread) for the status row's own=. */
static void pstk_own_values(unsigned char values[3]) {
    const unsigned rvas[3] = {X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE, X4_RVA_OPTIONS_OPTION_AIM_ASSIST,
                              X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR};
    for (unsigned i = 0; i < 3; i++) {
        values[i] = 0;
        if (!pnat_base || !sample_read(X4B(pnat_base, rvas[i]), &values[i], 1)) {
            values[i] = 0;
        }
    }
}
/* Input object fields: inverted steering (two), yaw into roll (four). */
static const unsigned pstk_input_fields[] = {0x905b, 0x905c, 0x912c, 0x912d, 0x912e, 0x912f};
/* Input configuration fields (offset, size): the control settings, then aim assist angle and range. */
static const struct {
    unsigned offset, size;
} pstk_config_fields[] = {{0x68, 4}, {0x6c, 4}, {0x80, 8}, {0x88, 8},
                          {0x90, 4}, {0x94, 4}, {0xc8, 4}, {0x294, 4}};
/* X4's input object and its configuration. */
static int pstk_settings_objects(unsigned char *base, unsigned char **input, unsigned char **config) {
    *input = *config = NULL;
    return base && sample_read(X4B(base, 0x6cf1560), input, 8) && *input &&
           sample_read(X4B(base, 0x6cf1538), config, 8) && *config;
}

/* ---- Held at the session's values ---- */

_Static_assert(PSTK_COUNT(pstk_options) + PSTK_COUNT(pstk_input_fields) + PSTK_COUNT(pstk_config_fields) ==
                       PSTK_HELD,
               "PSTK_HELD: a held setting per option, input field and configuration field");
static unsigned char pstk_held_values[PSTK_HELD][8];
static int pstk_held_set;
static volatile LONG64 pstk_held_back; /* values put back */
static const char *pstk_held_last = "-"; /* the last one's name */
/* Canonical session byte for user-editable control options and input fields (verified in X4.exe 9.00 &
 * 634655: autoroll=1, stopshipinmenu=0 [FORCED], collisionassist=1, toggleboost2=0, invert_mouse_yaw=0,
 * invert_mouse_roll=1, yaw_into_roll=0). Aim assist and shoot-at-cursor are own options (pstk_own_option)
 * and configuration fields come from parameters.xml (mod-symmetric), so those keep their read values. */
static int pstk_canonical_byte(unsigned i, unsigned char *out) {
    if (i < PSTK_COUNT(pstk_options)) {
        switch (pstk_options[i]) {
        case X4_RVA_OPTIONS_OPTION_AUTOROLL:
        case X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST:
            *out = 1;
            return 1;
        case X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS:
        case X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST:
            *out = 0;
            return 1;
        default:
            return 0;
        }
    }
    i -= PSTK_COUNT(pstk_options);
    if (i < PSTK_COUNT(pstk_input_fields)) {
        *out = pstk_input_fields[i] == 0x905cu ? 1u : 0u;
        return 1;
    }
    return 0;
}
static unsigned pstk_held_field(unsigned char *base, unsigned char *input, unsigned char *config, unsigned i,
                                unsigned char **at) {
    if (i < PSTK_COUNT(pstk_options)) {
        *at = (unsigned char *)X4B(base, pstk_options[i]);
        return 1;
    }
    i -= PSTK_COUNT(pstk_options);
    if (i < PSTK_COUNT(pstk_input_fields)) {
        *at = input + pstk_input_fields[i];
        return 1;
    }
    i -= PSTK_COUNT(pstk_input_fields);
    *at = config + pstk_config_fields[i].offset;
    return pstk_config_fields[i].size;
}
static void pstk_settings_hold(unsigned char *base) {
    unsigned char *input, *config, *at, now[8];
    if (!pstk_settings_objects(base, &input, &config)) {
        return;
    }
    for (unsigned i = 0; i < PSTK_HELD; i++) {
        if (i < PSTK_COUNT(pstk_options) && pstk_own_option(pstk_options[i])) {
            continue;
        }
        const unsigned size = pstk_held_field(base, input, config, i, &at);
        if (!sample_read(at, now, size)) {
            if (!pstk_held_set) {
                return;
            }
            continue;
        }
        if (!pstk_held_set) {
            unsigned char canonical = 0;
            if (pstk_canonical_byte(i, &canonical)) {
                pstk_held_values[i][0] = canonical;
                if (now[0] != canonical) {
                    *at = canonical;
                }
            } else {
                memcpy(pstk_held_values[i], now, size);
            }
        } else if (memcmp(pstk_held_values[i], now, size)) {
            memcpy(at, pstk_held_values[i], size);
            pstk_held_last = pstk_held_names[i];
            InterlockedIncrement64(&pstk_held_back);
        }
    }
    pstk_held_set = 1;
}
/* X4's UI has run in this frame (pres_ui_move): what its options menu changed goes back before anything else
 * reads it. */
static void pstk_settings_after_ui(void) {
    if (pnat_is_live() && pnat_mode == PNAT_MODE_STOCK && pstk_held_set) {
        pstk_settings_hold(pnat_base);
    }
}
/* Test only (gate.pilot_settings_poke): turn held setting i over on this client, as a menu would; its name,
 * NULL past the last. */
static const char *pstk_settings_poke(unsigned i) {
    unsigned char *input, *config, *at;
    if (i >= PSTK_HELD || !pstk_held_set || !pnat_is_live() ||
        !pstk_settings_objects(pnat_base, &input, &config)) {
        return NULL;
    }
    pstk_held_field(pnat_base, input, config, i, &at);
    at[0] ^= 1;
    return pstk_held_names[i];
}

/* ---- The receipt's fingerprint ---- */

/* The receipt's fingerprint of the options and the response curve; 0 when one cannot be read. */
static uint64_t pstk_settings_using(unsigned char *base) {
    unsigned char *input, *config, bytes[64];
    unsigned n = 0;
    uint64_t h = 0xcbf29ce484222325ULL;
    for (unsigned i = 0; i < PSTK_COUNT(pstk_options); i++) {
        if (pstk_own_option(pstk_options[i])) {
            bytes[n++] = 0;
        } else if (!sample_read(X4B(base, pstk_options[i]), &bytes[n++], 1)) {
            return 0;
        }
    }
    if (!pstk_settings_objects(base, &input, &config)) {
        return 0;
    }
    for (unsigned i = 0; i < PSTK_COUNT(pstk_input_fields); i++) {
        if (!sample_read(input + pstk_input_fields[i], &bytes[n++], 1)) {
            return 0;
        }
    }
    h = pstk_fnv(bytes, n, h);
    for (unsigned i = 0; i < PSTK_COUNT(pstk_config_fields); i++) {
        if (!sample_read(config + pstk_config_fields[i].offset, bytes, pstk_config_fields[i].size)) {
            return 0;
        }
        h = pstk_fnv(bytes, pstk_config_fields[i].size, h);
    }
    static const float samples[] = {0.0f, 0.1f, 0.25f, 0.5f, 0.75f, 1.0f};
    for (unsigned i = 0; pstk_fn.curve && i < PSTK_COUNT(samples); i++) {
        float y = pstk_fn.curve(config + 8, samples[i]);
        h = pstk_fnv((const unsigned char *)&y, 4, h);
    }
    return h | 1u;
}
