/* Presentation scope (camera, HUD, UI, audio) on native Linux ELF64 (611726 & 634655):
 * the Linux twin of players/slots/pilot_present.h. Included by gate_linux.c after gate_pilot_stock.h.
 *
 * Client k (k >= 2) renders slot k's ship, cockpit, HUD, UI, and audio as "the player" around
 * presentation entries only, restoring every canonical P_1 and simulation byte before simulation runs.
 * Any simulation write attempted inside a presentation scope is discarded and counted.
 *
 * Verified ELF64 611726 RVAs & layouts (translated via LX() / X4P() for 634655):
 *   UI::CUIController XVbiHandler vtable 0x3ab4978, slot 2 (+0x10 = 0x3ab4988) -> 0xa77e90 (thunk -> 0xa758a0)
 *   XSfx::Base XVbiHandler vtable        0x3ba0918, slot 2 (+0x10 = 0x3ba0928) -> 0x1a61600 (XSfx::Base::Move)
 *   UniverseFrameUpdate camera refill    0xfeb96f (16B window 0xfeb960) -> 0x192a310(camera, bank_buf)
 *   UniverseFrameUpdate camera pick      0xfebdc7 (16B window 0xfebdc0) -> 0x1379aa0(player)
 *   Click request flag / handler         0x3db6b68 / 0x13723e0(player)
 *   View cache bank indices              main 0x3d8e2a4, render/MoveWorker 0x3d8e2a8
 *   Component view cache                 +0xe0 + bank * 0x80 (published parent pointer at +0)
 *   U::Universe camera / mode            +0x3e8 / +0x880
 *   GetPlayerOccupiedShipID              0xa44e40
 *   GetPlayerControlledShipID            0xc2d060
 *   GetPlayerZoneID                      0xbdf230 */

#define LX_PRES_STOP_REASON 162u
#define LX_PSND_STOP_REASON 221u

#define LX_PRES_UI_ENTRY_VA 0x3ab4988u /* UI::CUIController XVbiHandler slot 2 */
#define LX_PRES_UI_MOVE_THUNK_VA 0xa77e90u
#define LX_PRES_UI_MOVE_VA 0xa758a0u
#define LX_PRES_SOUND_ENTRY_VA 0x3ba0928u /* XSfx::Base XVbiHandler slot 2 */
#define LX_PRES_SOUND_MOVE_VA 0x1a61600u
#define LX_PRES_REFILL_SITE_VA 0xfeb940u
#define LX_PRES_REFILL_CALL_VA 0xfeb96fu
#define LX_PRES_REFILL_WORD_VA 0xfeb970u /* 8B aligned; rel32 at +0..+3 */
#define LX_PRES_REFILL_VA 0x192a310u
#define LX_PRES_PICK_SITE_VA 0xfebdb0u
#define LX_PRES_PICK_CALL_VA 0xfebdc7u
#define LX_PRES_PICK_WORD_VA 0xfebdc8u /* 8B aligned; rel32 at +0..+3 */
#define LX_PRES_PICK_VA 0x1379aa0u
#define LX_PRES_CLICK_ASKED_VA 0x3db6b68u
#define LX_PRES_CLICK_VA 0x13723e0u
#define LX_PRES_MAIN_INDEX_VA 0x3d8e2a4u
#define LX_PRES_VIEW_INDEX_VA 0x3d8e2a8u
#define LX_PRES_VIEW_CACHE 0xe0u
#define LX_PRES_VIEW_STRIDE 0x80u
#define LX_PRES_UNIVERSE_CAMERA 0x3e8u
#define LX_PRES_CAMERA_MODE 0x880u
#define LX_PRES_OCCUPIED_VA 0xa44e40u
#define LX_PRES_CONTROLLED_VA 0xc2d060u
#define LX_PRES_ZONE_VA 0xbdf230u

typedef void (*lx_pres_vbi_fn)(void *);
typedef void (*lx_pres_refill_fn)(void *, void *);
typedef void (*lx_pres_pick_fn)(void *);

/* ---- State ---- */

static int lx_pres_armed, lx_pres_active, lx_pres_paused, lx_pres_hud, lx_pres_walk_hud;
static int lx_pres_sound, lx_pres_pins_checked, lx_pres_sound_pins_checked, lx_pres_restored = 1;
static int lx_pres_ui_installed, lx_pres_sound_installed, lx_pres_refill_installed, lx_pres_pick_installed;
static volatile LONG lx_pres_open;
static unsigned lx_pres_slot;
static const char *lx_pres_stage = "off", *lx_pres_why = "-", *lx_pres_refused_region = "-";

static unsigned char lx_pres_saved[LX_VPL_BLOCK_MAX];
static unsigned char lx_pres_player_saved[0x40];
static unsigned char *lx_pres_parent_saved, *lx_pres_view_at, *lx_pres_view_parent_saved;
static unsigned char *lx_pres_main_at, *lx_pres_main_parent_saved;
static void *lx_pres_vector_saved[3];
static int32_t lx_pres_position_saved;
static uint64_t lx_pres_target_saved, lx_pres_local_target;
static int lx_pres_target_set;
static uint64_t *lx_pres_rng_ptr;
static uint64_t lx_pres_rng_word_saved;

static uint64_t lx_pres_ui_orig, lx_pres_ui_patched;
static uint64_t lx_pres_sound_orig, lx_pres_sound_patched;
static uint64_t lx_pres_refill_orig, lx_pres_refill_patched;
static uint64_t lx_pres_pick_orig, lx_pres_pick_patched;
static unsigned char *lx_pres_page;

static volatile LONG64 lx_pres_scopes, lx_pres_ui, lx_pres_render, lx_pres_sound_scopes, lx_pres_refills,
        lx_pres_picks, lx_pres_skipped, lx_pres_refused, lx_pres_refused_player, lx_pres_faults, lx_pres_rng_moved,
        lx_pres_walk_scopes, lx_pres_targets;

/* Test overrides */
static lx_pres_vbi_fn lx_pres_ui_override, lx_pres_sound_override;
static lx_pres_refill_fn lx_pres_refill_override;
static lx_pres_pick_fn lx_pres_pick_override;

static int lx_pres_is_open(void) {
    return InterlockedCompareExchange(&lx_pres_open, 0, 0) != 0;
}

static unsigned lx_pres_current_slot(void) {
    return lx_pres_slot;
}

/* ---- Pins ---- */

static int lx_pres_pins(void) {
    if (!lx_pres_pins_checked) {
        static const unsigned char p_ui_thunk[5] = {0x48, 0x83, 0xef, 0x08, 0xe9};
        static const unsigned char p_ui_move[8] = {0x55, 0x48, 0x8d, 0x47, 0x78, 0x48, 0x89, 0xe5};
        static const unsigned char p_refill[8] = {0x41, 0x57, 0x66, 0x0f, 0xef, 0xc0, 0x49, 0x89};
        static const unsigned char p_pick[3] = {0x48, 0x8b, 0x05};
        static const unsigned char p_occ[3] = {0x48, 0x8b, 0x15};
        int ok = image != NULL;
        /* Verify call targets for camera refill and pick on both 611726 and 634655. */
        if (ok) {
            int32_t rel = 0;
            const unsigned char *rc = LX(LX_PRES_REFILL_CALL_VA);
            memcpy(&rel, rc + 1, 4);
            ok = rc[0] == 0xe8 && (rc + 5 + rel) == LX(LX_PRES_REFILL_VA);
        }
        if (ok) {
            int32_t rel = 0;
            const unsigned char *pc = LX(LX_PRES_PICK_CALL_VA);
            memcpy(&rel, pc + 1, 4);
            ok = pc[0] == 0xe8 && (pc + 5 + rel) == LX(LX_PRES_PICK_VA);
        }
        if (ok) {
            uintptr_t ui_fn = 0;
            ok = gate_read_local(LX(LX_PRES_UI_ENTRY_VA), &ui_fn, 8) &&
                 ui_fn == (uintptr_t)x4_linux_va(LX_PRES_UI_MOVE_THUNK_VA);
        }
        ok = ok &&
             lx_pslot_code_pin(LX_PRES_UI_MOVE_THUNK_VA, 9u,
                               "8d6e8f1ea5249f34d12a611b986020299ebc777dd52ba0dcc10d438071374726", p_ui_thunk,
                               sizeof(p_ui_thunk)) &&
             lx_pslot_code_pin(LX_PRES_UI_MOVE_VA, 64u,
                               "dffc10c8c93a66ad1dc586970756ad5c75a709506ae35ead5fb959649fe728ef", p_ui_move,
                               sizeof(p_ui_move)) &&
             lx_pslot_code_pin(LX_PRES_REFILL_SITE_VA, 56u,
                               "426250b8ffa8a3fa8d694c84834f02739097ac738f3cb2f483e2668be7d610ae", NULL, 0) &&
             lx_pslot_code_pin(LX_PRES_REFILL_VA, 64u,
                               "e83e8e0d7c15a1effbb3802c587faad7dc6ee640a6508e1f1c01424b72bc3741", p_refill,
                               sizeof(p_refill)) &&
             lx_pslot_code_pin(LX_PRES_PICK_SITE_VA, 64u,
                               "9cc1fc529921a79c23a8e969cafb4c656ea0e36e84029b70ed11be70df4bc174", NULL, 0) &&
             lx_pslot_code_pin(LX_PRES_PICK_VA, 64u,
                               "5f1019f9e28993a2bcd12de4f626091fa23e1999012a474f8c06ba3e2773ad1e", p_pick,
                               sizeof(p_pick)) &&
             lx_pslot_code_pin(LX_PRES_CLICK_VA, 64u,
                               "87cb3fe135f965fdfb0f80403ea2419390a5aaefc1246960dd118bf94449a7f2", p_pick,
                               sizeof(p_pick)) &&
             lx_pslot_code_pin(LX_PRES_OCCUPIED_VA, 72u,
                               "ed5680b270c55e9f2613be288b017056443f64f3d4a71376ef560ec7ba5b371a", p_occ,
                               sizeof(p_occ)) &&
             lx_pslot_code_pin(LX_PRES_CONTROLLED_VA, 72u,
                               "1a48b65f6f7c0bd150d058c3f5c3d6f5badb58a614227ff0c87aa87df9aaf7d6", p_occ,
                               sizeof(p_occ)) &&
             lx_pslot_code_pin(LX_PRES_ZONE_VA, 72u,
                               "261a5dfce876e18036e5464223371c11802aa4f7931ad701c8fd3cd3b2bd64e1", p_occ,
                               sizeof(p_occ));
        lx_pres_pins_checked = ok ? 1 : -1;
        if (!ok) {
            lx_pres_why = "present_pins";
        }
    }
    return lx_pres_pins_checked == 1;
}

static int lx_pres_sound_pins(void) {
    if (!lx_pres_sound_pins_checked) {
        static const unsigned char p_snd[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};
        uintptr_t snd_fn = 0;
        int ok = image != NULL && gate_read_local(LX(LX_PRES_SOUND_ENTRY_VA), &snd_fn, 8) &&
                 snd_fn == (uintptr_t)x4_linux_va(LX_PRES_SOUND_MOVE_VA) &&
                 lx_pslot_code_pin(LX_PRES_SOUND_MOVE_VA, 64u,
                                   "9445d7c0ea840d961efc8935a88d5e08f04925867194236b1d95ce156f6781ef", p_snd,
                                   sizeof(p_snd));
        lx_pres_sound_pins_checked = ok ? 1 : -1;
    }
    return lx_pres_sound_pins_checked == 1;
}

/* ---- Presentation scope: enter and leave (zero simulation mutation) ---- */

static int lx_pres_enter(void) {
    if (!lx_pres_active || lx_pres_paused || lx_pres_slot < 2u || lx_pres_slot > LX_VPL_SLOTS_MAX) {
        return 0;
    }
    lx_pslot_slot *s = &lx_pslots[lx_pres_slot];
    unsigned char *universe = NULL, *now = NULL, *p1 = lx_pslot_p1;
    uint32_t bank = 0;
    if (InterlockedCompareExchange(&lx_pres_open, 0, 0) || lx_pslot_active_scope || !s->seated || !s->player ||
        !s->store.valid || !image || !lx_vpl_reentry_clear() ||
        !gate_read_local(LX(LX_UNIVERSE_VA), &universe, 8) || !universe ||
        !gate_read_local(universe + LX_PLAYER_SINGLETON, &now, 8) || !now ||
        (p1 && now != p1) || !gate_read_local(LX(LX_PRES_VIEW_INDEX_VA), &bank, 4) || bank > 1u) {
        InterlockedIncrement64(&lx_pres_skipped);
        return 0;
    }
    if (!p1) {
        p1 = now;
        lx_pslot_p1 = p1;
    }
    /* Hold simulation thread RNG word so presentation never advances the simulation stream. */
    lx_pres_rng_ptr = gate_tls_rng(gate_tls_self());
    lx_pres_rng_word_saved = lx_pres_rng_ptr ? *lx_pres_rng_ptr : 0;

    /* Swap SIM + DEVICE player bank and P_1 SIM fields with slot k's read-only snapshot. */
    unsigned n = 0, p = 0;
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (r->base == LX_VPL_BASE_PLAYER) {
            if (r->cls == LX_VPL_SIM && p + r->size <= sizeof(lx_pres_player_saved)) {
                memcpy(lx_pres_player_saved + p, p1 + r->offset, r->size);
                memcpy(p1 + r->offset, s->player + r->offset, r->size);
                p += r->size;
            }
            continue;
        }
        if (!(LX_PSLOT_CLASSES & (1u << r->cls))) {
            continue;
        }
        if (r->cls != LX_VPL_LOCAL && n + r->size <= s->store.length) {
            memcpy(lx_pres_saved + n, LX(r->offset), r->size);
            memcpy(LX(r->offset), s->store.data + n, r->size);
        }
        n += r->size;
    }
    /* Upward identity pointers on P_1 (never mutating any child table). */
    memcpy(&lx_pres_position_saved, p1 + LX_PLAYER_POSITION, 4);
    memcpy(p1 + LX_PLAYER_POSITION, s->player + LX_PLAYER_POSITION, 4);
    memcpy(&lx_pres_target_saved, p1 + LX_PLAYER_SOFT_TARGET, 8);
    if (lx_pres_target_set) {
        memcpy(p1 + LX_PLAYER_SOFT_TARGET, &lx_pres_local_target, 8);
    } else {
        memcpy(p1 + LX_PLAYER_SOFT_TARGET, s->player + LX_PLAYER_SOFT_TARGET, 8);
    }
    memcpy(lx_pres_vector_saved, p1 + LX_PLAYER_VECTOR, sizeof(lx_pres_vector_saved));
    if (lx_pres_walk_hud && s->walking) {
        void *none[3] = {&s->vector[0], &s->vector[0], &s->vector[0]};
        memcpy(p1 + LX_PLAYER_VECTOR, none, sizeof(none));
        InterlockedIncrement64(&lx_pres_walk_scopes);
    } else {
        memcpy(p1 + LX_PLAYER_VECTOR, s->player + LX_PLAYER_VECTOR, sizeof(lx_pres_vector_saved));
    }
    unsigned char *room = s->room ? s->room : s->ship;
    lx_pres_parent_saved = *(unsigned char *volatile *)(p1 + LX_COMP_PARENT);
    *(unsigned char *volatile *)(p1 + LX_COMP_PARENT) = room;

    lx_pres_view_at = p1 + LX_PRES_VIEW_CACHE + bank * LX_PRES_VIEW_STRIDE;
    lx_pres_view_parent_saved = *(unsigned char *volatile *)lx_pres_view_at;
    *(unsigned char *volatile *)lx_pres_view_at = room;

    lx_pres_main_at = NULL;
    uint32_t other = bank;
    if (gate_read_local(LX(LX_PRES_MAIN_INDEX_VA), &other, 4) && other <= 1u && other != bank) {
        lx_pres_main_at = p1 + LX_PRES_VIEW_CACHE + other * LX_PRES_VIEW_STRIDE;
        lx_pres_main_parent_saved = *(unsigned char *volatile *)lx_pres_main_at;
        *(unsigned char *volatile *)lx_pres_main_at = room;
    }

    InterlockedExchange(&lx_pres_open, 1);
    InterlockedIncrement64(&lx_pres_scopes);
    return 1;
}

static void lx_pres_leave(void) {
    if (!InterlockedCompareExchange(&lx_pres_open, 0, 0)) {
        return;
    }
    lx_pslot_slot *s = &lx_pslots[lx_pres_slot];
    unsigned char *p1 = lx_pslot_p1;
    unsigned char *room = s->room ? s->room : s->ship;

    if (lx_pres_main_at) {
        if (*(unsigned char *volatile *)lx_pres_main_at == room) {
            *(unsigned char *volatile *)lx_pres_main_at = lx_pres_main_parent_saved;
        }
        lx_pres_main_at = NULL;
    }
    *(unsigned char *volatile *)lx_pres_view_at = lx_pres_view_parent_saved;
    *(unsigned char *volatile *)(p1 + LX_COMP_PARENT) = lx_pres_parent_saved;
    memcpy(p1 + LX_PLAYER_VECTOR, lx_pres_vector_saved, sizeof(lx_pres_vector_saved));
    memcpy(p1 + LX_PLAYER_POSITION, &lx_pres_position_saved, 4);

    uint64_t cur_target = 0, was_target = 0;
    memcpy(&cur_target, p1 + LX_PLAYER_SOFT_TARGET, 8);
    if (lx_pres_target_set) {
        was_target = lx_pres_local_target;
    } else {
        memcpy(&was_target, s->player + LX_PLAYER_SOFT_TARGET, 8);
    }
    if (cur_target != was_target) {
        lx_pres_local_target = cur_target;
        lx_pres_target_set = 1;
        InterlockedIncrement64(&lx_pres_targets);
    }
    memcpy(p1 + LX_PLAYER_SOFT_TARGET, &lx_pres_target_saved, 8);

    /* Discard & count any SIM write made inside presentation, restoring every original P_1 byte. */
    unsigned n = 0, p = 0;
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (r->base == LX_VPL_BASE_PLAYER) {
            if (r->cls == LX_VPL_SIM && p + r->size <= sizeof(lx_pres_player_saved)) {
                if (memcmp(p1 + r->offset, s->player + r->offset, r->size) != 0) {
                    InterlockedIncrement64(&lx_pres_refused_player);
                    lx_pres_refused_region = r->name;
                }
                memcpy(p1 + r->offset, lx_pres_player_saved + p, r->size);
                p += r->size;
            }
            continue;
        }
        if (!(LX_PSLOT_CLASSES & (1u << r->cls))) {
            continue;
        }
        if (r->cls != LX_VPL_LOCAL && n + r->size <= s->store.length) {
            if (r->cls == LX_VPL_SIM && memcmp(LX(r->offset), s->store.data + n, r->size) != 0) {
                InterlockedIncrement64(&lx_pres_refused);
                lx_pres_refused_region = r->name;
            }
            memcpy(LX(r->offset), lx_pres_saved + n, r->size);
        }
        n += r->size;
    }
    if (lx_pres_rng_ptr && *lx_pres_rng_ptr != lx_pres_rng_word_saved) {
        InterlockedIncrement64(&lx_pres_rng_moved);
        *lx_pres_rng_ptr = lx_pres_rng_word_saved;
    }
    InterlockedExchange(&lx_pres_open, 0);
}

/* ---- Hook wrappers ---- */

static void lx_pres_ui_move_hook(void *self) {
    lx_pres_vbi_fn orig =
            lx_pres_ui_override ? lx_pres_ui_override : (lx_pres_vbi_fn)(void *)LX(LX_PRES_UI_MOVE_THUNK_VA);
    lx_uirep_ui_enter();
    int entered = lx_pres_enter();
    if (entered) {
        InterlockedIncrement64(&lx_pres_ui);
    }
    orig(self);
    if (entered) {
        lx_pres_leave();
    }
    lx_uirep_ui_leave();
}

static void lx_pres_sound_move_hook(void *self) {
    lx_pres_vbi_fn orig =
            lx_pres_sound_override ? lx_pres_sound_override : (lx_pres_vbi_fn)(void *)LX(LX_PRES_SOUND_MOVE_VA);
    int entered = lx_pres_enter();
    if (entered) {
        InterlockedIncrement64(&lx_pres_sound_scopes);
    }
    orig(self);
    if (entered) {
        lx_pres_leave();
    }
}

static void lx_pres_refill_hook(void *camera, void *bank_buf) {
    lx_pres_refill_fn orig =
            lx_pres_refill_override ? lx_pres_refill_override : (lx_pres_refill_fn)(void *)LX(LX_PRES_REFILL_VA);
    int entered = lx_pres_enter();
    if (entered) {
        InterlockedIncrement64(&lx_pres_refills);
    }
    orig(camera, bank_buf);
    if (entered) {
        lx_pres_leave();
    }
}

static void lx_pres_pick_hook(void *player) {
    lx_pres_pick_fn orig =
            lx_pres_pick_override ? lx_pres_pick_override : (lx_pres_pick_fn)(void *)LX(LX_PRES_PICK_VA);
    int entered = lx_pres_enter();
    if (entered) {
        InterlockedIncrement64(&lx_pres_picks);
    }
    orig(player);
    if (entered) {
        lx_pres_leave();
    }
}

/* ---- Install, ownership check, and restore ---- */

static void lx_pres_restore(void);

static int lx_pres_install(void) {
    if (!image || !lx_pres_pins()) {
        return 0;
    }
    if (lx_pres_sound && !lx_pres_sound_pins()) {
        lx_pres_why = "sound_pins";
        return 0;
    }
    if (!lx_pres_page) {
        unsigned char *p = gate_near_page(LX(LX_PRES_REFILL_CALL_VA));
        if (!p) {
            lx_pres_why = "near_page";
            return 0;
        }
        memset(p, 0xcc, GATE_PAGE);
        void *t_refill = (void *)lx_pres_refill_hook;
        p[0] = 0xff;
        p[1] = 0x25;
        memset(p + 2, 0, 4);
        memcpy(p + 6, &t_refill, 8);
        void *t_pick = (void *)lx_pres_pick_hook;
        p[0x20] = 0xff;
        p[0x21] = 0x25;
        memset(p + 0x22, 0, 4);
        memcpy(p + 0x26, &t_pick, 8);
        if (mprotect(p, GATE_PAGE, PROT_READ | PROT_EXEC)) {
            munmap(p, GATE_PAGE);
            lx_pres_why = "mprotect";
            return 0;
        }
        lx_pres_page = p;
    }
    /* 1. UI::CUIController::Move vtable entry */
    if (!lx_pres_ui_installed) {
        uint64_t orig = (uint64_t)x4_linux_va(LX_PRES_UI_MOVE_THUNK_VA);
        uint64_t patch = (uint64_t)(uintptr_t)lx_pres_ui_move_hook;
        if (!gate_code_swap64(LX(LX_PRES_UI_ENTRY_VA), orig, patch)) {
            lx_pres_why = "ui_swap";
            return 0;
        }
        lx_pres_ui_orig = orig;
        lx_pres_ui_patched = patch;
        lx_pres_ui_installed = 1;
    }
    /* 2. Camera refill call site (rel32 at 8-byte aligned LX_PRES_REFILL_WORD_VA) */
    if (!lx_pres_refill_installed) {
        intptr_t dist = (intptr_t)lx_pres_page - (intptr_t)(LX(LX_PRES_REFILL_CALL_VA) + 5);
        if (dist < INT32_MIN || dist > INT32_MAX) {
            lx_pres_restore();
            lx_pres_why = "refill_dist";
            return 0;
        }
        memcpy(&lx_pres_refill_orig, LX(LX_PRES_REFILL_WORD_VA), 8);
        lx_pres_refill_patched = lx_pres_refill_orig;
        int32_t rel = (int32_t)dist;
        memcpy(&lx_pres_refill_patched, &rel, 4);
        if (!gate_code_swap64(LX(LX_PRES_REFILL_WORD_VA), lx_pres_refill_orig, lx_pres_refill_patched)) {
            lx_pres_restore();
            lx_pres_why = "refill_swap";
            return 0;
        }
        lx_pres_refill_installed = 1;
    }
    /* 3. Camera pick call site (rel32 at 8-byte aligned LX_PRES_PICK_WORD_VA) */
    if (!lx_pres_pick_installed) {
        intptr_t dist = (intptr_t)(lx_pres_page + 0x20u) - (intptr_t)(LX(LX_PRES_PICK_CALL_VA) + 5);
        if (dist < INT32_MIN || dist > INT32_MAX) {
            lx_pres_restore();
            lx_pres_why = "pick_dist";
            return 0;
        }
        memcpy(&lx_pres_pick_orig, LX(LX_PRES_PICK_WORD_VA), 8);
        lx_pres_pick_patched = lx_pres_pick_orig;
        int32_t rel = (int32_t)dist;
        memcpy(&lx_pres_pick_patched, &rel, 4);
        if (!gate_code_swap64(LX(LX_PRES_PICK_WORD_VA), lx_pres_pick_orig, lx_pres_pick_patched)) {
            lx_pres_restore();
            lx_pres_why = "pick_swap";
            return 0;
        }
        lx_pres_pick_installed = 1;
    }
    /* 4. Optional XSfx::Base::Move vtable entry */
    if (lx_pres_sound && !lx_pres_sound_installed) {
        uint64_t orig = (uint64_t)x4_linux_va(LX_PRES_SOUND_MOVE_VA);
        uint64_t patch = (uint64_t)(uintptr_t)lx_pres_sound_move_hook;
        if (!gate_code_swap64(LX(LX_PRES_SOUND_ENTRY_VA), orig, patch)) {
            lx_pres_restore();
            lx_pres_why = "sound_swap";
            return 0;
        }
        lx_pres_sound_orig = orig;
        lx_pres_sound_patched = patch;
        lx_pres_sound_installed = 1;
    }
    lx_pres_restored = 0;
    lx_pres_active = 1;
    lx_pres_stage = "live";
    return 1;
}

static int lx_pres_owned(void) {
    if (lx_pres_ui_installed) {
        uint64_t cur = 0;
        memcpy(&cur, LX(LX_PRES_UI_ENTRY_VA), 8);
        if (cur != lx_pres_ui_patched) {
            return 0;
        }
    }
    if (lx_pres_sound_installed) {
        uint64_t cur = 0;
        memcpy(&cur, LX(LX_PRES_SOUND_ENTRY_VA), 8);
        if (cur != lx_pres_sound_patched) {
            return 0;
        }
    }
    if (lx_pres_refill_installed) {
        uint64_t cur = 0;
        memcpy(&cur, LX(LX_PRES_REFILL_WORD_VA), 8);
        if (cur != lx_pres_refill_patched) {
            return 0;
        }
    }
    if (lx_pres_pick_installed) {
        uint64_t cur = 0;
        memcpy(&cur, LX(LX_PRES_PICK_WORD_VA), 8);
        if (cur != lx_pres_pick_patched) {
            return 0;
        }
    }
    return 1;
}

static void lx_pres_restore(void) {
    lx_pres_active = 0;
    lx_pres_paused = 0;
    if (lx_pres_sound_installed &&
        gate_code_swap64(LX(LX_PRES_SOUND_ENTRY_VA), lx_pres_sound_patched, lx_pres_sound_orig)) {
        lx_pres_sound_installed = 0;
    }
    if (lx_pres_pick_installed &&
        gate_code_swap64(LX(LX_PRES_PICK_WORD_VA), lx_pres_pick_patched, lx_pres_pick_orig)) {
        lx_pres_pick_installed = 0;
    }
    if (lx_pres_refill_installed &&
        gate_code_swap64(LX(LX_PRES_REFILL_WORD_VA), lx_pres_refill_patched, lx_pres_refill_orig)) {
        lx_pres_refill_installed = 0;
    }
    if (lx_pres_ui_installed &&
        gate_code_swap64(LX(LX_PRES_UI_ENTRY_VA), lx_pres_ui_patched, lx_pres_ui_orig)) {
        lx_pres_ui_installed = 0;
    }
    lx_pres_restored =
            !lx_pres_ui_installed && !lx_pres_sound_installed && !lx_pres_refill_installed && !lx_pres_pick_installed;
    lx_pres_armed = 0;
    lx_pres_stage = lx_pres_restored ? "off" : "restore_refused";
}

/* ---- Status & Lua surface ---- */

static int lx_pres_camera_mode(void) {
    int mode = -1;
    unsigned char *universe = NULL, *camera = NULL;
    if (image && gate_read_local(LX(LX_UNIVERSE_VA), &universe, 8) && universe &&
        gate_read_local(universe + LX_PRES_UNIVERSE_CAMERA, &camera, 8) && camera) {
        gate_read_local(camera + LX_PRES_CAMERA_MODE, &mode, 4);
    }
    return mode;
}

static int lx_pres_status(char *out, size_t capacity) {
    int mode = lx_pres_camera_mode();
    int n = snprintf(
            out, capacity,
            "present=%s present_why=%s present_slot=%u scopes=%lld ui=%lld render=%lld refills=%lld picks=%lld "
            "skipped=%lld refused=%lld/%lld/%s targets=%lld/%llx faults=%lld camera_mode=%d hud=%d rng_moved=%lld "
            "walk_hud=%d/%lld sound=%d/%d/%lld present_restored=%d",
            lx_pres_stage, lx_pres_why, lx_pres_slot, (long long)lx_pres_scopes, (long long)lx_pres_ui,
            (long long)lx_pres_render, (long long)lx_pres_refills, (long long)lx_pres_picks,
            (long long)lx_pres_skipped, (long long)lx_pres_refused, (long long)lx_pres_refused_player,
            lx_pres_refused_region, (long long)lx_pres_targets, (unsigned long long)lx_pres_local_target,
            (long long)lx_pres_faults, mode, lx_pres_hud, (long long)lx_pres_rng_moved, lx_pres_walk_hud,
            (long long)lx_pres_walk_scopes, lx_pres_sound, lx_pres_sound_installed, (long long)lx_pres_sound_scopes,
            lx_pres_restored);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_pilot_present(lua_State *L) {
    double hud = p_lua_tonumber(L, 1);
    lx_pstk_arm_why = "arguments";
    if (hud != 0.0 && hud != 1.0) {
        p_lua_pushnumber(L, 0.0);
        p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
        return 2;
    }
    int ok = 0;
    if (!accept_ui() || !stats.active || !lx_pstk_armed) {
        lx_pstk_arm_why = "state";
    } else if (lx_pres_armed) {
        ok = lx_pres_hud == (int)hud;
        lx_pstk_arm_why = ok ? "-" : "mismatch";
    } else if (stats.slot <= 1u) {
        /* Slot 1 presents natively as X4's own player; record arming only. */
        lx_pres_slot = 1u;
        lx_pres_hud = (int)hud;
        lx_pres_armed = 1;
        lx_pres_stage = "slot1";
        lx_pres_why = "-";
        lx_pstk_arm_why = "-";
        ok = 1;
    } else if (!lx_pres_pins()) {
        lx_pstk_arm_why = lx_pres_why;
    } else {
        lx_pres_slot = stats.slot;
        lx_pres_hud = (int)hud;
        lx_pres_armed = 1;
        lx_pres_stage = "armed";
        lx_pres_why = "-";
        ok = lx_pres_install();
        if (!ok) {
            lx_pres_armed = 0;
            lx_pstk_arm_why = lx_pres_why;
        } else {
            lx_pstk_arm_why = "-";
        }
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
    return 2;
}

static int lua_pilot_present_status(lua_State *L) {
    char out[512];
    int n = lx_pres_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_present_pause(lua_State *L) {
    int ok = accept_ui() && lx_pres_active && !lx_pres_paused;
    if (ok) {
        lx_pres_paused = 1;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_present_resume(lua_State *L) {
    int ok = accept_ui() && lx_pres_active && lx_pres_paused;
    if (ok) {
        lx_pres_paused = 0;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_present_walk_hud(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && (on == 0.0 || on == 1.0);
    if (ok) {
        lx_pres_walk_hud = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_present_sound(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && (on == 0.0 || on == 1.0);
    if (ok && lx_pres_armed) {
        ok = lx_pres_sound == (int)on;
    } else if (ok && on == 1.0) {
        ok = lx_pres_sound_pins();
    }
    if (ok) {
        lx_pres_sound = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_player_sound_status(lua_State *L) {
    char out[256];
    int n = snprintf(out, sizeof(out), "why=%s installed=%d sound=%d/%d/%lld", lx_pres_why,
                     lx_pres_sound_installed, lx_pres_sound, lx_pres_sound_installed,
                     (long long)lx_pres_sound_scopes);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
