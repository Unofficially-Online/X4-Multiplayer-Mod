/* Weapons (pilot_fire + pilot_aim) and Protocol 5 early staging (pilot_early / ADAPT_WITH_PILOT)
 * on native Linux ELF64 (611726 & 634655): the Linux twin of players/slots/pilot_fire.h,
 * players/input/pilot_aim.h, and players/input/pilot_early.h.
 * Included by gate_linux.c after gate_pilot_present.h.
 *
 * Verified ELF64 611726 RVAs & layouts (translated via LX() / X4P() for 634655):
 *   U::Weapon vtable                       0x3c6a440 (Windows 0x2b68278)
 *   U::MissileLauncher vtable              0x3cfc888 (Windows 0x2b02988)
 *   U::MindlessShootController vtable      0x3b04000 (Windows 0x2b7cf68; trigger flag +0x91, Win +0xa0)
 *   U::PlayerShootController vtable        0x3b2fc38 (Windows 0x2b7d1a8; locked +0xa8)
 *   U::PlayerBombLauncherShootController   0x3b2fd68 (Windows 0x2b7d2c8)
 *   U::BasicShootController vtable         0x3b03ed0
 *   U::LargeTargetShootController vtable   0x3b2fe98
 *   U::MultipleShootController vtable      0x3b2fb08
 *   U::Weapon::Move                        0x1136120 (firing +0x2fd, last_shot +0x300, ctrl +0x308, mag +0x340)
 *   U::Weapon::SetShootController          0x11339b0
 *   U::Weapon::ClearShootController        0x1133830
 *   U::Ship weapon groups                  primary +0x628 (active +0x658), secondary +0x640 (active +0x65c)
 *   Mindless vtable slots (+1 Itanium shift vs Windows):
 *     slot 15 (+0x78) is_firing            0x110f8e0 (movzx eax, byte [rdi+0x91]; ret)
 *     slot 16 (+0x80) manual_aim?          0x1089f10 (xor eax, eax; ret)  [Player: 0x1247050]
 *     slot 17 (+0x88) is_player?           0x1089f10 (xor eax, eax; ret)  [Player: 0x1089ed0]
 *     slot 18 (+0x90) target               0x110f8d0 (xor eax, eax; ret)  [Player: 0x1246fb0]
 *     slot 19 (+0x98) target_via           0x110f880 (mov rax,[rdi]; jmp [rax+0x90])
 *     slot 22 (+0xb0) aim                  0x1257000                      [Player: 0x12576d0]
 *     slot 32 (+0x100) set_flag            0x110f900 (mov [rdi+0x91], sil; mov eax, 1; ret)
 *     slot 35 (+0x118) locked?             0x1089f10 (xor eax, eax; ret)  [Player: 0x110f960]
 *   GetAimAssistState                      0xa439c0 */

/* ========================================================================
 * Part 1: pilot_fire (per-slot Mindless controller lease & PFIRE_1 receipt)
 * ======================================================================== */

#define LX_PFIRE_STOP_REASON 112u
#define LX_PFIRE_DOMAIN 0x5046495245315631ULL /* "PFIRE1V1" */
#define LX_PFIRE_GUNS 16u

#define LX_PFIRE_WEAPON_VTABLE LX_WEAPON_VTABLE
#define LX_PFIRE_LAUNCHER_VTABLE 0x3cfc888u
#define LX_PFIRE_MINDLESS_VTABLE 0x3b04000u
#define LX_PFIRE_PLAYER_VTABLE 0x3b2fc38u
#define LX_PFIRE_BOMB_VTABLE 0x3b2fd68u
#define LX_PFIRE_BASIC_VTABLE 0x3b03ed0u
#define LX_PFIRE_LARGE_VTABLE 0x3b2fe98u
#define LX_PFIRE_MULTI_VTABLE 0x3b2fb08u

#define LX_PFIRE_WEAPON_MOVE_VA 0x1136120u
#define LX_PFIRE_SET_CTRL_VA 0x11339b0u
#define LX_PFIRE_CLEAR_CTRL_VA 0x1133830u
#define LX_PFIRE_IS_FIRING_VA 0x110f8e0u
#define LX_PFIRE_SET_FLAG_VA 0x110f900u

#define LX_PFIRE_FLAG 0x91u
#define LX_PFIRE_FIRING 0x2fdu
#define LX_PFIRE_LAST_SHOT 0x300u
#define LX_PFIRE_CONTROLLER 0x308u
#define LX_PFIRE_MAGAZINE 0x340u
#define LX_PFIRE_GROUPS 0x628u
#define LX_PFIRE_GROUPS2 0x640u
#define LX_PFIRE_ACTIVE 0x658u
#define LX_PFIRE_ACTIVE2 0x65cu

enum {
    LX_PFIRE_OFF = 0,
    LX_PFIRE_RECORD = 1,
    LX_PFIRE_SCRIPT = 2
};

typedef struct {
    unsigned char *object, *controller;
    uint64_t runtime;
    unsigned char flag, foreign;
} lx_pfire_gun;

typedef struct {
    unsigned count, leased, empty;
    int32_t group;
    lx_pfire_gun guns[LX_PFIRE_GUNS];
} lx_pfire_slot;

static lx_pfire_slot lx_pfire_slots[LX_PILOT_SLOTS];
static int lx_pfire_mode, lx_pfire_armed, lx_pfire_pins_checked, lx_pfire_released;
static unsigned lx_pfire_script_mask, lx_pfire_stock_mask, lx_pfire_frame_firing;
static uint64_t lx_pfire_frames, lx_pfire_tick, lx_pfire_triggered, lx_pfire_installs, lx_pfire_cleared;
static uint64_t lx_pfire_receipt_tick, lx_pfire_receipt, lx_pfire_guns_lost;
static volatile LONG64 lx_pfire_failures;
static const char *lx_pfire_stage = "off";

static uint64_t lx_paim_receipt_take(void);

static int lx_pfire_is(const unsigned char *object, uint32_t vtable_va) {
    uintptr_t vt = 0;
    return object && image && gate_read_local(object, &vt, 8) && vt == (uintptr_t)LX(vtable_va);
}

static const char *lx_pfire_class(const unsigned char *controller) {
    uintptr_t vt = 0;
    if (!controller) {
        return "none";
    }
    if (!image || !gate_read_local(controller, &vt, 8)) {
        return "unreadable";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_MINDLESS_VTABLE)) {
        return "mindless";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_PLAYER_VTABLE)) {
        return "player";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_BOMB_VTABLE)) {
        return "player_bomb";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_BASIC_VTABLE)) {
        return "basic";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_LARGE_VTABLE)) {
        return "large_target";
    }
    if (vt == (uintptr_t)LX(LX_PFIRE_MULTI_VTABLE)) {
        return "multiple";
    }
    return "other";
}

static void *lx_pfire_find(uint64_t runtime) {
    if (!runtime || !image) {
        return NULL;
    }
    void *map = world_component_map ? *world_component_map : NULL;
    if (!map && !gate_read_local(LX(LX_COMPONENT_MAP_VA), &map, 8)) {
        return NULL;
    }
    lxw_find_fn find = world_find ? world_find : (lxw_find_fn)(void *)LX(LX_FIND_VA);
    return map && find ? find(map, runtime, 4, 0) : NULL;
}

static int lx_pfire_under(unsigned char *component, const unsigned char *ship) {
    for (unsigned depth = 0; component && depth < 16u; depth++) {
        if (component == ship) {
            return 1;
        }
        unsigned char *parent = NULL;
        if (!gate_read_local(component + LX_COMP_PARENT, &parent, 8) || parent == component) {
            return 0;
        }
        component = parent;
    }
    return 0;
}

static unsigned lx_pfire_collect(unsigned char *ship, lx_pfire_gun out[LX_PFIRE_GUNS]) {
    unsigned char *groups[2] = {NULL, NULL}, *ids[2] = {NULL, NULL};
    uint32_t active = 0;
    unsigned n = 0;
    if (!ship || !gate_read_local(ship + LX_PFIRE_GROUPS, groups, 16) ||
        !gate_read_local(ship + LX_PFIRE_ACTIVE, &active, 4) || !groups[0] || groups[1] < groups[0] ||
        (size_t)(groups[1] - groups[0]) % 0x18u || active >= (size_t)(groups[1] - groups[0]) / 0x18u ||
        !gate_read_local(groups[0] + (size_t)active * 0x18u, ids, 16) || !ids[0] || ids[1] < ids[0] ||
        (size_t)(ids[1] - ids[0]) % 8u) {
        return 0;
    }
    for (unsigned char *at = ids[0]; at < ids[1] && n < LX_PFIRE_GUNS; at += 8) {
        uint64_t runtime = 0;
        unsigned char *gun = NULL;
        if (!gate_read_local(at, &runtime, 8) || !(gun = (unsigned char *)lx_pfire_find(runtime)) ||
            !lx_pfire_is(gun, LX_PFIRE_WEAPON_VTABLE) || !lx_pfire_under(gun, ship)) {
            continue;
        }
        unsigned dup = 0;
        while (dup < n && out[dup].runtime != runtime) {
            ++dup;
        }
        if (dup < n) {
            continue;
        }
        out[n].object = gun;
        out[n].runtime = runtime;
        out[n].controller = NULL;
        out[n].flag = 0;
        out[n].foreign = 0;
        ++n;
    }
    return n;
}

static int lx_pfire_pins(void) {
    if (!lx_pfire_pins_checked) {
        static const unsigned char p_wmove[8] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56};
        static const unsigned char p_setc[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};
        static const unsigned char p_clrc[8] = {0x55, 0x53, 0x48, 0x89, 0xfb, 0x48, 0x83, 0xec};
        static const unsigned char p_isf[8] = {0x0f, 0xb6, 0x87, 0x91, 0x00, 0x00, 0x00, 0xc3};
        static const unsigned char p_setf[8] = {0x40, 0x88, 0xb7, 0x91, 0x00, 0x00, 0x00, 0xb8};
        uintptr_t s15 = 0, s32 = 0;
        int ok = image != NULL &&
                 gate_read_local(LX(LX_PFIRE_MINDLESS_VTABLE) + 15u * 8u, &s15, 8) &&
                 s15 == (uintptr_t)x4_linux_va(LX_PFIRE_IS_FIRING_VA) &&
                 gate_read_local(LX(LX_PFIRE_MINDLESS_VTABLE) + 32u * 8u, &s32, 8) &&
                 s32 == (uintptr_t)x4_linux_va(LX_PFIRE_SET_FLAG_VA) &&
                 lx_pslot_code_pin(LX_PFIRE_WEAPON_MOVE_VA, 96u,
                                   "8681888b9ce5d21b03c8f98a52b785f16e9bd95d41374de94076978a24d641b8", p_wmove,
                                   sizeof(p_wmove)) &&
                 lx_pslot_code_pin(LX_PFIRE_SET_CTRL_VA, 72u,
                                   "818cb02f5f604f44cf2df96c348cb6929823cedd4ad55727e188eda72f7c459d", p_setc,
                                   sizeof(p_setc)) &&
                 lx_pslot_code_pin(LX_PFIRE_CLEAR_CTRL_VA, 96u,
                                   "ccbf292c38699149a3a9dd406c0a5a891c9a58b26dc73164fc19f03071c22078", p_clrc,
                                   sizeof(p_clrc)) &&
                 lx_pslot_code_pin(LX_PFIRE_IS_FIRING_VA, 8u,
                                   "9cb2601fd1a0eb282a12c776423374fe00bfdd8d668c42bcc543957b2f11ae8c", p_isf,
                                   sizeof(p_isf)) &&
                 lx_pslot_code_pin(LX_PFIRE_SET_FLAG_VA, 13u,
                                   "d5eb6781e79b98a43f146ce41b83b3a311440f7906c49502cb8896d5f5f20a34", p_setf,
                                   sizeof(p_setf));
        lx_pfire_pins_checked = ok ? 1 : -1;
    }
    return lx_pfire_pins_checked == 1;
}

static unsigned char lx_pfire_want_slot(unsigned slot, uint64_t tick) {
    if (tick < lx_pilot_start || tick > lx_pilot_stop || (lx_pilot_absent_mask & (1u << (slot - 1u)))) {
        return 0;
    }
    if (lx_pfire_mode == LX_PFIRE_SCRIPT) {
        if (lx_pfire_script_mask && !(lx_pfire_script_mask & (1u << (slot - 1u)))) {
            return 0;
        }
        return ((tick - lx_pilot_start) % 120u) < 30u ? 1u : 0u;
    }
    if (lx_pstk_armed && (lx_pstk_slot_mask & (1u << (slot - 1u)))) {
        return lx_pstk_fire_tick[slot - 1u] == tick && lx_pstk_fire_on[slot - 1u] ? 1u : 0u;
    }
    return lx_pilot_slots[slot - 1u].driving && (lx_pilot_slots[slot - 1u].record.buttons & 1u) ? 1u : 0u;
}

static int lx_pfire_before_release(void) {
    if (!lx_pfire_armed) {
        return 1;
    }
    uint64_t tick = stats.issued;
    lx_pfire_tick = tick;
    ++lx_pfire_frames;
    lx_pfire_stage = "live";
    for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
        if (lx_pfire_stock_mask & (1u << i)) {
            continue;
        }
        lx_pfire_slot *f = &lx_pfire_slots[i];
        unsigned char want = lx_pfire_want_slot(i + 1u, tick);
        if (!f->leased && lx_pilot_slots[i].resolved && lx_pilot_slots[i].object && tick >= lx_pilot_start &&
            tick <= lx_pilot_stop) {
            lx_pfire_gun found[LX_PFIRE_GUNS];
            unsigned n = lx_pfire_collect(lx_pilot_slots[i].object, found);
            if (n) {
                for (unsigned g = 0; g < n; g++) {
                    unsigned char *ctrl = NULL;
                    if (gate_read_local(found[g].object + LX_PFIRE_CONTROLLER, &ctrl, 8) &&
                        lx_pfire_is(ctrl, LX_PFIRE_MINDLESS_VTABLE)) {
                        found[g].controller = ctrl;
                    }
                }
                memcpy(f->guns, found, n * sizeof(*found));
                f->count = n;
                f->leased = 1;
                gate_read_local(lx_pilot_slots[i].object + LX_PFIRE_ACTIVE, &f->group, 4);
            } else {
                ++f->empty;
            }
        }
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            lx_pfire_gun *gun = &f->guns[g];
            unsigned char *ctrl = NULL;
            if (!gun->controller || !gate_read_local(gun->object + LX_PFIRE_CONTROLLER, &ctrl, 8) ||
                ctrl != gun->controller || !lx_pfire_is(ctrl, LX_PFIRE_MINDLESS_VTABLE)) {
                continue;
            }
            if (ctrl[LX_PFIRE_FLAG] != want) {
                ctrl[LX_PFIRE_FLAG] = want;
                if (want) {
                    ++lx_pfire_triggered;
                }
            }
            gun->flag = want;
        }
    }
    return 1;
}

static void lx_pfire_restore(void) {
    if (!lx_pfire_armed) {
        return;
    }
    for (unsigned i = 0; i < LX_PILOT_SLOTS; i++) {
        lx_pfire_slot *f = &lx_pfire_slots[i];
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            lx_pfire_gun *gun = &f->guns[g];
            unsigned char *ctrl = NULL;
            if (gun->flag && gun->controller &&
                gate_read_local(gun->object + LX_PFIRE_CONTROLLER, &ctrl, 8) && ctrl == gun->controller &&
                lx_pfire_is(ctrl, LX_PFIRE_MINDLESS_VTABLE)) {
                ctrl[LX_PFIRE_FLAG] = 0;
                ++lx_pfire_cleared;
            }
            gun->flag = 0;
        }
        f->leased = 0;
    }
    lx_pfire_released = 1;
    lx_pfire_armed = 0;
    lx_pfire_stage = "off";
}

static int lx_pfire_frame_text(char *out, size_t capacity) {
    uint64_t fold = 0;
    unsigned firing = 0;
    for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
        lx_pfire_slot *f = &lx_pfire_slots[i];
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            unsigned char active = 0;
            uint64_t bits = 0;
            uint32_t magazine = 0;
            if (!gate_read_local(f->guns[g].object + LX_PFIRE_FIRING, &active, 1) ||
                !gate_read_local(f->guns[g].object + LX_PFIRE_LAST_SHOT, &bits, 8) ||
                !gate_read_local(f->guns[g].object + LX_PFIRE_MAGAZINE, &magazine, 4)) {
                lx_pfire_stage = "receipt";
                InterlockedIncrement64(&lx_pfire_failures);
                return 0;
            }
            firing += active != 0;
            fold += lockstep_seed(LX_PFIRE_DOMAIN, stats.issued, lx_pilot_slots[i].saved, g, bits,
                                  ((uint64_t)active << 32) | magazine);
        }
    }
    fold += lx_paim_receipt_take();
    lx_pfire_receipt_tick = stats.issued;
    lx_pfire_receipt = fold;
    lx_pfire_frame_firing = firing;
    int n = snprintf(out, capacity, "PFIRE_1:%llu:%u:%016llx", (unsigned long long)stats.issued, firing,
                     (unsigned long long)fold);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lx_pfire_guns_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
        lx_pfire_slot *f = &lx_pfire_slots[i];
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            unsigned char active = 0, *controller = NULL;
            uint64_t bits = 0;
            uint32_t magazine = 0;
            if (!gate_read_local(f->guns[g].object + LX_PFIRE_FIRING, &active, 1) ||
                !gate_read_local(f->guns[g].object + LX_PFIRE_LAST_SHOT, &bits, 8) ||
                !gate_read_local(f->guns[g].object + LX_PFIRE_MAGAZINE, &magazine, 4) ||
                !gate_read_local(f->guns[g].object + LX_PFIRE_CONTROLLER, &controller, 8)) {
                continue;
            }
            int more = snprintf(out + n, capacity - (size_t)n, "%s%u:%u:%u:%016llx:%u:%s", n ? "," : "", i + 1u, g,
                                active, (unsigned long long)bits, magazine, lx_pfire_class(controller));
            if (more < 0 || (size_t)(n + more) >= capacity) {
                return n;
            }
            n += more;
        }
    }
    return n;
}

static int lx_pfire_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "mode=%s armed=%d pins=%d frames=%llu tick=%llu triggered=%llu installs=%llu cleared=%llu firing=%u "
            "receipt=%016llx guns_lost=%llu stage=%s failures=%lld",
            lx_pfire_mode == LX_PFIRE_RECORD   ? "record"
            : lx_pfire_mode == LX_PFIRE_SCRIPT ? "script"
                                               : "off",
            lx_pfire_armed, lx_pfire_pins_checked, (unsigned long long)lx_pfire_frames,
            (unsigned long long)lx_pfire_tick, (unsigned long long)lx_pfire_triggered,
            (unsigned long long)lx_pfire_installs, (unsigned long long)lx_pfire_cleared, lx_pfire_frame_firing,
            (unsigned long long)lx_pfire_receipt, (unsigned long long)lx_pfire_guns_lost, lx_pfire_stage,
            (long long)lx_pfire_failures);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ========================================================================
 * Part 2: pilot_aim (MindlessShootController vtable hooks & PAIM_RCP fold)
 * ======================================================================== */

#define LX_PAIM_FOLD_DOMAIN 0x5041494d5f524350ULL /* "PAIM_RCP" */
#define LX_PAIM_MANUAL_SLOT 16u                   /* +0x80 */
#define LX_PAIM_PLAYER_SLOT 17u                   /* +0x88 */
#define LX_PAIM_TARGET_SLOT 18u                   /* +0x90 */
#define LX_PAIM_VIA_SLOT 19u                      /* +0x98 */
#define LX_PAIM_AIM_SLOT 22u                      /* +0xb0 */
#define LX_PAIM_LOCK_SLOT 35u                     /* +0x118 */

#define LX_PAIM_MINDLESS_AIM_VA 0x1257000u
#define LX_PAIM_PLAYER_AIM_VA 0x12576d0u
#define LX_PAIM_PLAYER_MANUAL_VA 0x1247050u
#define LX_PAIM_PLAYER_LOCKED_VA 0x110f960u
#define LX_PAIM_TARGET_VIA_VA 0x110f880u
#define LX_PAIM_NO_TARGET_VA 0x110f8d0u
#define LX_PAIM_RET_ZERO_VA 0x1089f10u
#define LX_PAIM_RET_ONE_VA 0x1089ed0u
#define LX_PAIM_ASSIST_STATE_VA 0xa439c0u

#define LX_PAIM_ENTRIES 5u

typedef unsigned char (*lx_paim_bool_fn)(void *);
typedef void *(*lx_paim_target_fn)(void *, void *);
typedef unsigned char (*lx_paim_aim_fn)(void *, float *, float *, void *, void *, void *, float, float, unsigned char,
                                        unsigned char, unsigned char, unsigned char, unsigned char);

typedef struct {
    const void *controller;
    uint64_t tick;
    unsigned char locked;
} lx_paim_lock;

static int lx_paim_armed, lx_paim_assist_on, lx_paim_source_on, lx_paim_pins_checked;
static int lx_paim_entry_installed[LX_PAIM_ENTRIES];
static uint64_t lx_paim_entry_orig[LX_PAIM_ENTRIES], lx_paim_entry_patched[LX_PAIM_ENTRIES];
static const char *lx_paim_why = "-";
static lx_paim_lock lx_paim_locks[LX_PILOT_SLOTS][LX_PFIRE_GUNS];
static int lx_paim_script_on, lx_paim_script_fire;
static float lx_paim_script_point[3];
static volatile LONG64 lx_paim_calls, lx_paim_aimed, lx_paim_rest, lx_paim_other, lx_paim_manual_calls,
        lx_paim_manual_answers, lx_paim_lock_calls, lx_paim_lock_answers, lx_paim_fold_total, lx_paim_samples;
static uint64_t lx_paim_fold_accum;

static int lx_paim_find_gun(const void *controller, unsigned *slot_out, unsigned *gun_out) {
    if (!controller) {
        return 0;
    }
    for (unsigned s = 0; s < lx_pilot_slot_count && s < LX_PILOT_SLOTS; s++) {
        const lx_pfire_slot *f = &lx_pfire_slots[s];
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            if (f->guns[g].controller == controller) {
                *slot_out = s + 1u;
                *gun_out = g;
                return 1;
            }
        }
    }
    return 0;
}

static uint64_t lx_paim_receipt_take(void) {
    uint64_t v = lx_paim_fold_accum;
    lx_paim_fold_accum = 0;
    return v;
}

static int lx_paim_sample_capture(unsigned slot, float aim[3], unsigned char *steer) {
    (void)slot;
    if (!lx_paim_armed) {
        return 0;
    }
    if (lx_paim_script_on) {
        memcpy(aim, lx_paim_script_point, 12);
        *steer = (unsigned char)((lx_paim_script_on == 1 || lx_paim_script_on == 3 ? LX_PAIM_STEER_MANUAL : 0u) |
                                 (lx_paim_assist_on && lx_paim_script_on != 3 ? LX_PAIM_STEER_ASSIST : 0u));
        InterlockedIncrement64(&lx_paim_samples);
        return 1;
    }
    return 0;
}

static unsigned char lx_paim_manual_get(void *controller) {
    InterlockedIncrement64(&lx_paim_manual_calls);
    unsigned slot = 0, gun = 0;
    if (lx_paim_armed && lx_paim_find_gun(controller, &slot, &gun) && lx_pstk_aim_valid[slot - 1u] &&
        (lx_pstk_aim_steer[slot - 1u] & LX_PAIM_STEER_MANUAL)) {
        InterlockedIncrement64(&lx_paim_manual_answers);
        return 1u;
    }
    return 0u;
}

static void *lx_paim_target_get(void *controller, void *arg) {
    (void)controller;
    (void)arg;
    return NULL;
}

static void *lx_paim_via_get(void *controller, void *arg) {
    return lx_paim_target_get(controller, arg);
}

static unsigned char lx_paim_locked_get(void *controller) {
    InterlockedIncrement64(&lx_paim_lock_calls);
    unsigned slot = 0, gun = 0;
    if (lx_paim_armed && lx_paim_find_gun(controller, &slot, &gun)) {
        const lx_paim_lock *lk = &lx_paim_locks[slot - 1u][gun];
        if (lk->controller == controller && lk->locked && stats.issued >= lk->tick && stats.issued - lk->tick <= 2u) {
            InterlockedIncrement64(&lx_paim_lock_answers);
            return 1u;
        }
    }
    return 0u;
}

static unsigned char lx_paim_aim_hook(void *controller, float *out_aim, float *out_dir, void *gun_obj, void *a4,
                                      void *a5, float f0, float f1, unsigned char b0, unsigned char b1,
                                      unsigned char b2, unsigned char b3, unsigned char b4) {
    InterlockedIncrement64(&lx_paim_calls);
    unsigned slot = 0, gun = 0;
    if (lx_paim_armed && lx_paim_find_gun(controller, &slot, &gun)) {
        const unsigned idx = slot - 1u;
        if (lx_pstk_aim_valid[idx] && out_aim) {
            memcpy(out_aim, lx_pstk_aim_replay[idx], 12);
            unsigned char locked = (lx_pstk_aim_steer[idx] & LX_PAIM_STEER_ASSIST) && lx_paim_assist_on ? 1u : 0u;
            lx_paim_locks[idx][gun].controller = controller;
            lx_paim_locks[idx][gun].tick = stats.issued;
            lx_paim_locks[idx][gun].locked = locked;
            uint32_t ax = 0, ay = 0, az = 0;
            memcpy(&ax, &out_aim[0], 4);
            memcpy(&ay, &out_aim[1], 4);
            memcpy(&az, &out_aim[2], 4);
            lx_paim_fold_accum += lockstep_seed(LX_PAIM_FOLD_DOMAIN, stats.issued, ((uint64_t)slot << 8) | gun,
                                                ((uint64_t)ax << 32) | ay, ((uint64_t)az << 8) | locked, 0);
            InterlockedIncrement64(&lx_paim_fold_total);
            InterlockedIncrement64(&lx_paim_aimed);
            return 1u;
        }
        InterlockedIncrement64(&lx_paim_rest);
        return 0u;
    }
    InterlockedIncrement64(&lx_paim_other);
    lx_paim_aim_fn orig = (lx_paim_aim_fn)(void *)LX(LX_PAIM_MINDLESS_AIM_VA);
    return orig(controller, out_aim, out_dir, gun_obj, a4, a5, f0, f1, b0, b1, b2, b3, b4);
}

static const struct {
    unsigned slot;
    uint32_t orig_va;
} lx_paim_table[LX_PAIM_ENTRIES] = {
        {LX_PAIM_MANUAL_SLOT, LX_PAIM_RET_ZERO_VA},
        {LX_PAIM_TARGET_SLOT, LX_PAIM_NO_TARGET_VA},
        {LX_PAIM_VIA_SLOT, LX_PAIM_TARGET_VIA_VA},
        {LX_PAIM_AIM_SLOT, LX_PAIM_MINDLESS_AIM_VA},
        {LX_PAIM_LOCK_SLOT, LX_PAIM_RET_ZERO_VA},
};

static void *lx_paim_hook_for(unsigned i) {
    switch (i) {
        case 0:
            return (void *)lx_paim_manual_get;
        case 1:
            return (void *)lx_paim_target_get;
        case 2:
            return (void *)lx_paim_via_get;
        case 3:
            return (void *)lx_paim_aim_hook;
        case 4:
            return (void *)lx_paim_locked_get;
        default:
            return NULL;
    }
}

static int lx_paim_pins(void) {
    if (!lx_paim_pins_checked) {
        static const unsigned char p_maim[8] = {0x41, 0x57, 0x41, 0x56, 0x4d, 0x89, 0xce, 0x41};
        static const unsigned char p_paim[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x49, 0x89};
        static const unsigned char p_man[3] = {0x48, 0x8b, 0x05};
        static const unsigned char p_lock[8] = {0x0f, 0xb6, 0x87, 0xa8, 0x00, 0x00, 0x00, 0xc3};
        static const unsigned char p_via[6] = {0x48, 0x8b, 0x07, 0xff, 0xa0, 0x90};
        static const unsigned char p_zero[3] = {0x31, 0xc0, 0xc3};
        static const unsigned char p_one[6] = {0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3};
        int ok = image != NULL;
        for (unsigned i = 0; ok && i < LX_PAIM_ENTRIES; i++) {
            uintptr_t entry = 0;
            ok = gate_read_local(LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[i].slot * 8u, &entry, 8) &&
                 entry == (uintptr_t)x4_linux_va(lx_paim_table[i].orig_va);
        }
        /* Also verify PlayerShootController vtable slots 16, 22, 35. */
        if (ok) {
            uintptr_t pm = 0, pa = 0, pl = 0;
            ok = gate_read_local(LX(LX_PFIRE_PLAYER_VTABLE) + LX_PAIM_MANUAL_SLOT * 8u, &pm, 8) &&
                 pm == (uintptr_t)x4_linux_va(LX_PAIM_PLAYER_MANUAL_VA) &&
                 gate_read_local(LX(LX_PFIRE_PLAYER_VTABLE) + LX_PAIM_AIM_SLOT * 8u, &pa, 8) &&
                 pa == (uintptr_t)x4_linux_va(LX_PAIM_PLAYER_AIM_VA) &&
                 gate_read_local(LX(LX_PFIRE_PLAYER_VTABLE) + LX_PAIM_LOCK_SLOT * 8u, &pl, 8) &&
                 pl == (uintptr_t)x4_linux_va(LX_PAIM_PLAYER_LOCKED_VA);
        }
        ok = ok &&
             lx_pslot_code_pin(LX_PAIM_MINDLESS_AIM_VA, 88u,
                               "7e9c83f6079d8d1e8564f7a36547945b4ba2d970b821935818a8774cf43bfec2", p_maim,
                               sizeof(p_maim)) &&
             lx_pslot_code_pin(LX_PAIM_PLAYER_AIM_VA, 88u,
                               "a24a27de0cc74bcebd0031eee9b51ef37ff74e46faa259c7323b1fb96efbad1b", p_paim,
                               sizeof(p_paim)) &&
             lx_pslot_code_pin(LX_PAIM_PLAYER_MANUAL_VA, 38u,
                               "d4d81bfdf54ccd8e6a4ce79c271cf9e9c194a1cb7f8d5c49fbcc19b446b03bcb", p_man,
                               sizeof(p_man)) &&
             lx_pslot_code_pin(LX_PAIM_PLAYER_LOCKED_VA, 8u,
                               "df38752ebb5bf58c23c14a33ca398fac169e07c98c5ae2912986e2a1fd7c7822", p_lock,
                               sizeof(p_lock)) &&
             lx_pslot_code_pin(LX_PAIM_TARGET_VIA_VA, 9u,
                               "94f92f06a10ba12cba10a2affa289e6cb11c027338707f73c3c2853b15f0214f", p_via,
                               sizeof(p_via)) &&
             lx_pslot_code_pin(LX_PAIM_NO_TARGET_VA, 3u,
                               "251447ee91a9067dcd6ab96703133f617565974cd6c4819021760c4688c91abf", p_zero,
                               sizeof(p_zero)) &&
             lx_pslot_code_pin(LX_PAIM_RET_ZERO_VA, 3u,
                               "251447ee91a9067dcd6ab96703133f617565974cd6c4819021760c4688c91abf", p_zero,
                               sizeof(p_zero)) &&
             lx_pslot_code_pin(LX_PAIM_RET_ONE_VA, 6u,
                               "2db31f4e09597946e56e859813bfdad7046d457c32332c3a882654d1e3ffdf67", p_one,
                               sizeof(p_one)) &&
             lx_pslot_code_pin(LX_PAIM_ASSIST_STATE_VA, 72u,
                               "da84c10fffdd46db547fa0b1fef125a0c46bb634fa029a085adfcde916bf0761", NULL, 0);
        lx_paim_pins_checked = ok ? 1 : -1;
        if (!ok) {
            lx_paim_why = "pins";
        }
    }
    return lx_paim_pins_checked == 1;
}

static void lx_paim_restore(void);

static int lx_paim_install(void) {
    if (!image || !lx_paim_pins()) {
        return 0;
    }
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        if (lx_paim_entry_installed[i]) {
            continue;
        }
        unsigned char *slot_ptr = LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[i].slot * 8u;
        uint64_t orig = (uint64_t)x4_linux_va(lx_paim_table[i].orig_va);
        uint64_t patch = (uint64_t)(uintptr_t)lx_paim_hook_for(i);
        if (!gate_code_swap64(slot_ptr, orig, patch)) {
            lx_paim_restore();
            lx_paim_why = "vtable_swap";
            return 0;
        }
        lx_paim_entry_orig[i] = orig;
        lx_paim_entry_patched[i] = patch;
        lx_paim_entry_installed[i] = 1;
    }
    lx_paim_why = "-";
    return 1;
}

static int lx_paim_owned(void) {
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        if (!lx_paim_entry_installed[i]) {
            continue;
        }
        uint64_t cur = 0;
        memcpy(&cur, LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[i].slot * 8u, 8);
        if (cur != lx_paim_entry_patched[i]) {
            return 0;
        }
    }
    return 1;
}

static int lx_paim_any_installed(void) {
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        if (lx_paim_entry_installed[i]) {
            return 1;
        }
    }
    return 0;
}

static void lx_paim_restore(void) {
    for (unsigned i = LX_PAIM_ENTRIES; i > 0u; i--) {
        unsigned idx = i - 1u;
        if (lx_paim_entry_installed[idx]) {
            unsigned char *slot_ptr = LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[idx].slot * 8u;
            if (gate_code_swap64(slot_ptr, lx_paim_entry_patched[idx], lx_paim_entry_orig[idx])) {
                lx_paim_entry_installed[idx] = 0;
            }
        }
    }
    lx_paim_armed = 0;
    lx_paim_script_on = 0;
    lx_paim_script_fire = 0;
}

static int lx_paim_status(char *out, size_t cap) {
    char inst[LX_PAIM_ENTRIES + 1u];
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        inst[i] = lx_paim_entry_installed[i] ? '1' : '0';
    }
    inst[LX_PAIM_ENTRIES] = 0;
    int n = snprintf(
            out, cap,
            "armed=%d why=%s installed=%s assist_on=%d source=%d aim=%lld/%lld/%lld/%lld manual=%lld/%lld "
            "lock=%lld/%lld samples=%lld script=%d fold=%lld",
            lx_paim_armed, lx_paim_why, inst, lx_paim_assist_on, lx_paim_source_on, (long long)lx_paim_calls,
            (long long)lx_paim_aimed, (long long)lx_paim_rest, (long long)lx_paim_other,
            (long long)lx_paim_manual_calls, (long long)lx_paim_manual_answers, (long long)lx_paim_lock_calls,
            (long long)lx_paim_lock_answers, (long long)lx_paim_samples,
            lx_paim_script_on + 8 * lx_paim_script_fire, (long long)lx_paim_fold_total);
    return n > 0 && (size_t)n < cap ? n : 0;
}

/* ========================================================================
 * Part 3: pilot_early (ADAPT_WITH_PILOT: NGEARLY|5, NGDELAY|5, ledger)
 * ======================================================================== */

#define LX_PEARLY_ROWS 32u

typedef struct {
    uint64_t tick;
    uint32_t hash;
} lx_pearly_row;

static lx_pearly_row lx_pearly_rows[LX_PEARLY_ROWS];
static uint64_t lx_pearly_state, lx_pearly_staged, lx_pearly_ui, lx_pearly_checked, lx_pearly_unchecked,
        lx_pearly_same_step, lx_pearly_helds;
static const char *lx_pearly_why = "-";
static int (*lx_pilot_quiet_of)(uint64_t);
static unsigned (*lx_pilot_delay_of)(uint64_t);
static uint64_t lx_pilot_drop_tick[LX_PILOT_SLOTS];

static int lx_pearly_configure(int on) {
    if (used) {
        return lx_pilot_early == (on != 0);
    }
    lx_pilot_early = on != 0;
    memset(lx_pearly_rows, 0, sizeof(lx_pearly_rows));
    lx_pearly_state = lx_pearly_staged = lx_pearly_ui = lx_pearly_checked = lx_pearly_unchecked =
            lx_pearly_same_step = lx_pearly_helds = 0;
    lx_pearly_why = "-";
    return 1;
}

static int lx_pearly_ready(void) {
    const unsigned all =
            lx_pilot_slot_count ? (lx_pilot_slot_count >= 32u ? ~0u : (1u << lx_pilot_slot_count) - 1u) : 0u;
    return all && lx_pstk_armed && (lx_pstk_slot_mask & all) == all;
}

static int lx_pearly_ledger_at(uint64_t tick, uint32_t *out) {
    const lx_pearly_row *r = &lx_pearly_rows[tick % LX_PEARLY_ROWS];
    if (!lx_pilot_early || !tick || r->tick != tick) {
        return 0;
    }
    *out = r->hash;
    return 1;
}

static void lx_pearly_note(uint64_t tick) {
    if (!lx_pilot_early) {
        return;
    }
    uint64_t row[2u + LX_PILOT_SLOTS];
    unsigned n = 0;
    row[n++] = tick;
    row[n++] = 0; /* uirep_frame_hash (Slice 2D-4) */
    for (unsigned k = 1u; k <= LX_PILOT_SLOTS; k++) {
        row[n++] = !(lx_pstk_slot_mask & (1u << (k - 1u))) ? 0
                   : k == 1u                               ? lx_pstk_frame_hash
                   : lx_pstk_slot_frames[k - 1u].tick == tick ? lx_pstk_slot_frames[k - 1u].hash
                                                              : 0;
    }
    lx_pearly_state =
            lx_pstk_fnv((const unsigned char *)row, n * sizeof(*row), lx_pearly_state ^ LX_PSTK_DOMAIN);
    lx_pearly_row *r = &lx_pearly_rows[tick % LX_PEARLY_ROWS];
    r->tick = tick;
    r->hash = (uint32_t)(lx_pearly_state ^ (lx_pearly_state >> 32));
}

static void lx_pearly_delay(uint64_t tick) {
    lx_pilot_held = 0;
    if (!lx_pilot_delay_of) {
        return;
    }
    if (adapt_source_set) {
        if (adapt_source < tick && tick - adapt_source <= LX_PILOT_DELAY_MAX) {
            lx_pilot_delay = (unsigned)(tick - adapt_source);
        }
    } else if (tick >= lx_pstk_first_apply) {
        lx_pilot_held = 1;
        ++lx_pearly_helds;
    }
}

static int lx_pearly_fail(const char **why, const char *name) {
    lx_pearly_why = name;
    *why = name;
    return 0;
}

static int lx_pearly_stage(uint64_t tick, const char **why) {
    if (!lx_pilot_early || !wire_adaptive || !tick) {
        return 1;
    }
    for (unsigned i = 0; i < wire_clients && i < GATE_CLIENTS_MAX; i++) {
        unsigned char b[256];
        unsigned n = 0;
        const char *hex = blob_inputs[i];
        size_t len = strlen(hex);
        if (!len) {
            continue;
        }
        if (!lx_pstk_unhex(hex, len, b, sizeof(b), &n)) {
            return lx_pearly_fail(why, "early_blob");
        }
        if (n < 2u || b[0] != 0x4du || b[1] != 1u) {
            continue;
        }
        for (unsigned at = 2u; at < n;) {
            if (n - at < 2u) {
                return lx_pearly_fail(why, "early_blob");
            }
            unsigned kind = b[at], size = b[at + 1u];
            at += 2u;
            if (!size || size > n - at) {
                return lx_pearly_fail(why, "early_blob");
            }
            const unsigned char *p = b + at;
            at += size;
            if (kind != 0x53u) {
                continue;
            }
            if (size < 4u) {
                return lx_pearly_fail(why, "early_blob");
            }
            uint16_t cap16 = (uint16_t)(p[2] | ((uint16_t)p[3] << 8));
            if (!adapt_source_set || cap16 != (uint16_t)adapt_source) {
                return lx_pearly_fail(why, "early_source");
            }
            lx_pstk_record r;
            uint32_t mine = 0;
            if (!lx_pstk_decode(p, size, &r)) {
                return lx_pearly_fail(why, "early_refused");
            }
            if (r.has_ledger && lx_pearly_ledger_at(adapt_source, &mine)) {
                if (mine != r.ledger) {
                    return lx_pearly_fail(why, "early_ledger");
                }
                ++lx_pearly_checked;
            } else {
                ++lx_pearly_unchecked;
            }
            if (!lx_pstk_stage(i + 1u, p, size, tick - 1u)) {
                return lx_pearly_fail(why, "early_refused");
            }
            ++lx_pearly_staged;
            if (adapt_source + lx_pilot_delay == tick) {
                ++lx_pearly_same_step;
            }
        }
    }
    return 1;
}

static int lx_pearly_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "on=%d delay=%u lookahead=%u staged=%llu ui=%llu same_step=%llu checked=%llu unchecked=%llu follows=%d "
            "held=%llu why=%s",
            lx_pilot_early, lx_pilot_delay, wire_lookahead, (unsigned long long)lx_pearly_staged,
            (unsigned long long)lx_pearly_ui, (unsigned long long)lx_pearly_same_step,
            (unsigned long long)lx_pearly_checked, (unsigned long long)lx_pearly_unchecked,
            lx_pilot_delay_of != NULL, (unsigned long long)lx_pearly_helds, lx_pearly_why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* Helpers expected by core/net/adaptive.h when ADAPT_WITH_PILOT is defined. */
static int lx_pilot_config_valid(unsigned count, unsigned source, unsigned delay, uint64_t start, uint64_t stop,
                                 unsigned suppress) {
    return count >= 1u && count <= LX_PILOT_SLOTS &&
           (source == LX_PILOT_SOURCE_WIRE || source == LX_PILOT_SOURCE_SCRIPT) &&
           delay >= (lx_pilot_early ? 1u : LX_PILOT_DELAY_MIN) && delay <= LX_PILOT_DELAY_MAX &&
           start >= LX_PILOT_SUPPRESS_LEAD + 1u && stop >= start && stop <= LX_PILOT_TICK_MAX &&
           (suppress == 0u || suppress == 1u);
}

static int lx_pilot_delay_covers(unsigned source, unsigned delay, unsigned lookahead) {
    if (source != LX_PILOT_SOURCE_WIRE) {
        return 1;
    }
    return lx_pilot_early ? delay >= lookahead + 1u : delay > lookahead + 1u;
}

static void lx_pilot_drop_note(unsigned mask, uint64_t source) {
    for (unsigned i = 0; i < LX_PILOT_SLOTS; i++) {
        if ((mask & (1u << i)) && !lx_pilot_drop_tick[i]) {
            lx_pilot_drop_tick[i] = source;
            lx_pilot_absent_mask |= 1u << i;
        }
    }
}

static unsigned char *lx_pilot_slot_ship_of(unsigned slot) {
    if (slot < 1u || slot > lx_pilot_slot_count || !lx_pilot_slots[slot - 1u].resolved) {
        return NULL;
    }
    return lx_pilot_slots[slot - 1u].object;
}

/* Unified per-tick pilot pass (called from lxp_path_release or gate_tick):
 * runs pilot_death -> pilot_join -> pilot_early -> pilot_inputs -> pilot_slots -> ui_replay -> pilot_stock -> pilot_fire! */
static int lx_pilot_play_pass(void) {
    if (!lx_pilot_armed && !lx_pstk_armed && !lx_pfire_armed) {
        return 1;
    }
    uint64_t tick = stats.issued;
    if (!lx_pdeath_pass(tick)) {
        return 0;
    }
    lx_pjoin_pass(tick);
    lx_pearly_delay(tick);
    const char *why = "-";
    if (lx_pstk_armed && !lx_pearly_stage(tick, &why)) {
        lx_pstk_arm_why = why;
        lx_pstk_stage_name = why;
        return 0;
    }
    if (lx_pilot_armed && !lx_pilot_before_release()) {
        return 0;
    }
    if (lx_pslot_armed && !lx_pslot_pass(tick, lx_pilot_start, lx_pilot_stop, lx_pilot_slot_ship_of)) {
        return 0;
    }
    if (!lx_uirep_pass(tick)) {
        return 0;
    }
    if (lx_pstk_armed && !lx_pstk_frame(tick, &why)) {
        lx_pstk_arm_why = why;
        lx_pstk_stage_name = why;
        return 0;
    }
    lx_pearly_note(tick);
    if (lx_pfire_armed && !lx_pfire_before_release()) {
        return 0;
    }
    return 1;
}

/* ---- Lua surface for pilot_fire, pilot_aim, and pilot_early ---- */

static int lua_pilot_fire(lua_State *L) {
    size_t len = 0;
    const char *mode = p_lua_tolstring(L, 1, &len);
    int kind = mode && !strcmp(mode, "record")   ? LX_PFIRE_RECORD
               : mode && !strcmp(mode, "script") ? LX_PFIRE_SCRIPT
                                                 : LX_PFIRE_OFF;
    double slots = p_lua_tonumber(L, 2);
    int ok = kind && isfinite(slots) && slots >= 0.0 && slots < (double)(1u << LX_PILOT_SLOTS) &&
             floor(slots) == slots && accept_ui() && stats.active && lx_pilot_armed && !stats.issued &&
             lx_pfire_pins();
    if (ok) {
        if (lx_pfire_armed) {
            ok = lx_pfire_mode == kind && lx_pfire_script_mask == (unsigned)slots;
        } else {
            memset(lx_pfire_slots, 0, sizeof(lx_pfire_slots));
            lx_pfire_mode = kind;
            lx_pfire_script_mask = (unsigned)slots;
            lx_pfire_armed = 1;
            lx_pfire_released = 0;
            lx_pfire_stage = "armed";
        }
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_fire_stock(lua_State *L) {
    double mask = p_lua_tonumber(L, 1);
    int ok = accept_ui() && isfinite(mask) && mask >= 0.0 && mask < (double)(1u << LX_PILOT_SLOTS) &&
             floor(mask) == mask;
    if (ok) {
        lx_pfire_stock_mask = (unsigned)mask;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_fire_frame(lua_State *L) {
    char out[96];
    int n = accept_ui() && lx_pfire_armed && stats.active ? lx_pfire_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_fire_guns(lua_State *L) {
    char out[1024];
    int n = accept_ui() && lx_pfire_armed ? lx_pfire_guns_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_fire_status(lua_State *L) {
    char out[512];
    int n = lx_pfire_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_aim(lua_State *L) {
    double on = p_lua_tonumber(L, 1), assist = p_lua_tonumber(L, 2), source = p_lua_tonumber(L, 3);
    int ok = 0;
    lx_paim_why = "arguments";
    if (accept_ui() && on == 1.0 && stats.active && lx_pfire_armed && lx_pfire_mode == LX_PFIRE_RECORD) {
        if (lx_paim_armed) {
            ok = lx_paim_assist_on == (assist == 1.0);
            lx_paim_why = ok ? "-" : "mismatch";
        } else if (lx_paim_install()) {
            lx_paim_assist_on = assist == 1.0;
            lx_paim_source_on = source == 1.0;
            lx_paim_armed = 1;
            ok = 1;
        }
    } else if (!stats.active || !lx_pfire_armed) {
        lx_paim_why = "state";
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    p_lua_pushlstring(L, lx_paim_why, strlen(lx_paim_why));
    return 2;
}

static int lua_pilot_aim_script(lua_State *L) {
    double on = p_lua_tonumber(L, 1), x = p_lua_tonumber(L, 2), y = p_lua_tonumber(L, 3),
           z = p_lua_tonumber(L, 4), fire = p_lua_tonumber(L, 5);
    int ok = accept_ui() && lx_paim_armed &&
             (on == 0.0 || ((on == 1.0 || on == 2.0 || on == 3.0) && isfinite(x) && isfinite(y) && isfinite(z)));
    if (ok) {
        lx_paim_script_on = (int)on;
        lx_paim_script_fire = lx_paim_script_on && fire == 1.0;
        lx_paim_script_point[0] = (float)x;
        lx_paim_script_point[1] = (float)y;
        lx_paim_script_point[2] = (float)z;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_aim_status(lua_State *L) {
    char out[512];
    int n = lx_paim_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_early(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, (on == 0.0 || on == 1.0) && lx_pearly_configure(on == 1.0) ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_early_status(lua_State *L) {
    char out[512];
    int n = lx_pearly_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
