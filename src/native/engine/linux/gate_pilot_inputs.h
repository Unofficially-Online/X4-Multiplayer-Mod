/* Human ship flight controls (pilot_inputs / Steering substitution / capture & replay) on native Linux ELF64
 * (611726 & 634655): the Linux twin of players/input/pilot_inputs.h and players/input/request_entry.h.
 * Included by gate_linux.c only, after gate_pilot_slots.h.
 *
 * Verified ELF64 611726 RVAs & SysV ABI signatures (translated via LX() / X4P() for 634655):
 *   Steering velocity request  0x13dffe0 (Windows 0xe5d380):
 *     SysV ABI: void request(void *self [rdi], int axis [esi], double value [xmm0], double epsilon [xmm1])
 *     Prologue (6 bytes relocated): 41 54 (push r12); 48 63 f6 (movsxd rsi, esi); 55 (push rbp)
 *     Angular calls (solver + 0x12c60; Windows 0x12cd0): ret 0x13eac00, 0x13eac22, 0x13eac47 (axes 0, 1, 2)
 *     Linear calls  (solver + 0x69e0;  Windows 0x6a00):  ret 0x13ec106, 0x13ec128, 0x13ec14d (axes 0, 1, 2)
 *   Agent layout:              owner +0xf10 (Win +0xef0), solver +0xfa0 (Win +0xf80), limits +0x364 (8 floats)
 *   NavigationController:      owner +0x20  (Win +0x28),  agent  +0x38  (Win +0x40)
 *   PlayerController controls:
 *     authority predicate      0x1658d60 (Windows 0xd8dd50)
 *     refresh contexts         0x165d860 (Windows 0xd9cc30)
 *     SPACE context callback   0x165d950 (Windows 0xd88710)
 *     processed channel getter 0x1663740 (Windows 0xd8e5b0; channels 0x6c..0x71)
 *     throttle setter          0x1657d30 (Windows 0xd88fe0)
 *     Action/State/Range hdlrs 0x166c2f0, 0x166c6f0, 0x1658280
 *     InputManager*            0x3daaaf8 (multimaps +0x63f0 action, +0x6430 state, +0x6470 range)
 *     Remove/AddContextReq     0x104f220, 0x1057750
 *     deactivation counter     0x3d8da64 (Windows 0x2f4b7e4)
 *     contexts byte            0x3d8daa9 (Windows 0x2f4b829)
 *     flight control byte      0x3d8daa8 (Windows 0x2f4b828)
 *     desired throttle f32     0x3d8d9e0 (Windows 0x2f4b760)
 *     triggers (4 bytes)       0x3e5b29c (Windows 0x38f0728)
 *   PlayerShootController:     vtable 0x3b2fc38, aim slot 22 0x12576d0 (Windows slot 21 0x7e8650) */

#define LX_PILOT_STOP_REASON 91u
#define LX_PILOT_RECORD_BYTES 28u
#define LX_PILOT_RECORD_VERSION 1u
#define LX_PILOT_SLOTS 8u
#define LX_PILOT_TICK_MAX 8388607u
#define LX_PILOT_RING 64u
#define LX_PILOT_LOCAL_RING 32u
#define LX_PILOT_DELAY_MIN 2u
#define LX_PILOT_DELAY_MAX 30u
#define LX_PILOT_SUPPRESS_LEAD 3u
#define LX_PILOT_DOMAIN 0x50494c4f54315631ULL

#define LX_PILOT_MODE_ASSIST 1u
#define LX_PILOT_MODE_BOOST 2u
#define LX_PILOT_MODE_TRAVEL 4u
#define LX_PILOT_MODE_TARGET_UNMAPPED 8u
#define LX_PILOT_MODE_REQUESTS 16u
#define LX_PILOT_MODE_KNOWN 31u

#define LX_PILOT_SOURCE_SCRIPT 1u
#define LX_PILOT_SOURCE_WIRE 2u

#define LX_REQUEST_VA 0x13dffe0u
#define LX_REQUEST_PROLOGUE 6u
#define LX_REQUEST_ANG_RET_0 0x13eac00u
#define LX_REQUEST_ANG_RET_1 0x13eac22u
#define LX_REQUEST_ANG_RET_2 0x13eac47u
#define LX_REQUEST_LIN_RET_0 0x13ec106u
#define LX_REQUEST_LIN_RET_1 0x13ec128u
#define LX_REQUEST_LIN_RET_2 0x13ec14du

#define LX_SOLVER_LINEAR 0x69e0u
#define LX_SOLVER_ANGULAR 0x12c60u
#define LX_AGENT_SOLVER 0xfa0u
#define LX_AGENT_LIMITS 0x364u

#define LX_PC_AUTHORITY_VA 0x1658d60u
#define LX_PC_REFRESH_VA 0x165d860u
#define LX_PC_SPACE_VA 0x165d950u
#define LX_PC_CHAN_GETTER_VA 0x1663740u
#define LX_PC_THROTTLE_VA 0x1657d30u
#define LX_PC_ACTION_HANDLER_VA 0x166c2f0u
#define LX_PC_STATE_HANDLER_VA 0x166c6f0u
#define LX_PC_RANGE_HANDLER_VA 0x1658280u
#define LX_INPUT_MANAGER_VA 0x3daaaf8u
#define LX_INPUT_MAP_ACTION 0x63f0u
#define LX_INPUT_MAP_STATE 0x6430u
#define LX_INPUT_MAP_RANGE 0x6470u
#define LX_INPUT_REM_CTX_VA 0x104f220u
#define LX_INPUT_ADD_CTX_VA 0x1057750u
#define LX_PC_COUNTER_VA 0x3d8da64u
#define LX_PC_CONTEXTS_VA 0x3d8daa9u
#define LX_PC_FLIGHT_VA 0x3d8daa8u
#define LX_PC_DESIRED_THROTTLE_VA 0x3d8d9e0u
#define LX_SHOOT_VTABLE 0x3b2fc38u
#define LX_SHOOT_AIM_VA 0x12576d0u

/* SysV ABI velocity request signature: self in rdi, axis in esi, value in xmm0, epsilon in xmm1. */
typedef void (*lx_request_fn)(void *self, int axis, double value, double epsilon);
typedef void (*lx_pilot_refresh_fn)(char);
typedef unsigned char (*lx_pilot_authority_fn)(void *);
typedef float (*lx_pilot_value_fn)(void *, unsigned);

typedef struct {
    unsigned char mode, buttons;
    uint16_t capture16;
    int16_t q[7]; /* Q15: x y z pitch yaw roll, throttle */
    uint64_t target;
} lx_pilot_record;

typedef struct {
    uint64_t saved, runtime;
    unsigned char *object, *agent, *solver;
    lx_pilot_record record;
    unsigned resolved, driving, player, reversed;
    const char *why;
    volatile LONG64 applied[2];
} lx_pilot_slot;

typedef struct {
    uint64_t tick;
    unsigned present;
    unsigned char bytes[LX_PILOT_SLOTS][LX_PILOT_RECORD_BYTES];
} lx_pilot_staged;

typedef struct {
    uint64_t capture, apply;
    unsigned used;
    unsigned char bytes[LX_PILOT_RECORD_BYTES];
} lx_pilot_local;

static lx_pilot_slot lx_pilot_slots[LX_PILOT_SLOTS];
static lx_pilot_staged lx_pilot_ring[LX_PILOT_RING];
static lx_pilot_local lx_pilot_locals[LX_PILOT_LOCAL_RING];
static unsigned lx_pilot_slot_count, lx_pilot_source, lx_pilot_delay, lx_pilot_suppress;
static uint64_t lx_pilot_start, lx_pilot_stop, lx_pilot_frame_tick;
static unsigned lx_pilot_open_mask, lx_pilot_absent_mask, lx_pilot_rejoin_mask;
static int lx_pilot_armed, lx_pilot_installed, lx_pilot_restored = 1, lx_pilot_pins_checked;
static int lx_pilot_controls_owned, lx_pilot_controls_present;
static volatile LONG lx_pilot_live, lx_pilot_entry_owner;
static volatile LONG64 lx_pilot_open, lx_pilot_calls, lx_pilot_applied, lx_pilot_frame_applied;
static volatile LONG64 lx_pilot_receipt, lx_pilot_frame_receipt, lx_pilot_captures, lx_pilot_bad_limits, lx_pilot_forced;
static uint64_t lx_pilot_frames, lx_pilot_request_orig, lx_pilot_request_patched;
static unsigned char *lx_pilot_page;
static const char *lx_pilot_stage = "off";

/* Test hooks */
static lx_request_fn lx_pilot_trampoline_override;

/* ---- 28-byte wire record codec (bit-for-bit identical to Windows pilot_inputs/record.h) ---- */

static int16_t lx_pilot_quantize(float value) {
    if (value > 1.0f) {
        value = 1.0f;
    }
    if (value < -1.0f) {
        value = -1.0f;
    }
    return (int16_t)lrintf(value * 32767.0f);
}

static float lx_pilot_axis(int16_t q) {
    return (float)q / 32767.0f;
}

static void lx_pilot_encode(const lx_pilot_record *r, unsigned char out[LX_PILOT_RECORD_BYTES]) {
    memset(out, 0, LX_PILOT_RECORD_BYTES);
    out[0] = LX_PILOT_RECORD_VERSION;
    out[1] = r->mode;
    out[2] = (unsigned char)r->capture16;
    out[3] = (unsigned char)(r->capture16 >> 8);
    for (unsigned i = 0; i < 7u; i++) {
        uint16_t v = (uint16_t)r->q[i];
        out[4u + 2u * i] = (unsigned char)v;
        out[5u + 2u * i] = (unsigned char)(v >> 8);
    }
    out[18] = r->buttons;
    for (unsigned i = 0; i < 8u; i++) {
        out[20u + i] = (unsigned char)(r->target >> (8u * i));
    }
}

static int lx_pilot_decode(const unsigned char in[LX_PILOT_RECORD_BYTES], lx_pilot_record *r) {
    if (in[0] != LX_PILOT_RECORD_VERSION || (in[1] & ~LX_PILOT_MODE_KNOWN) || (in[18] & 0xf0u) || in[19]) {
        return 0;
    }
    memset(r, 0, sizeof(*r));
    r->mode = in[1];
    r->buttons = in[18];
    r->capture16 = (uint16_t)(in[2] | ((uint16_t)in[3] << 8));
    for (unsigned i = 0; i < 7u; i++) {
        r->q[i] = (int16_t)(uint16_t)(in[4u + 2u * i] | ((uint16_t)in[5u + 2u * i] << 8));
        if (r->q[i] == INT16_MIN) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 8u; i++) {
        r->target |= (uint64_t)in[20u + i] << (8u * i);
    }
    return !(r->target && (r->mode & LX_PILOT_MODE_TARGET_UNMAPPED));
}

static void lx_pilot_hex(const unsigned char *in, unsigned size, char *out) {
    static const char digits[] = "0123456789abcdef";
    for (unsigned i = 0; i < size; i++) {
        out[2u * i] = digits[in[i] >> 4];
        out[2u * i + 1u] = digits[in[i] & 15u];
    }
    out[2u * size] = 0;
}

static int lx_pilot_unhex(const char *text, size_t length, unsigned char out[LX_PILOT_RECORD_BYTES]) {
    if (!text || length != 2u * LX_PILOT_RECORD_BYTES) {
        return 0;
    }
    for (unsigned i = 0; i < 2u * LX_PILOT_RECORD_BYTES; i++) {
        char c = text[i];
        unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16u;
        if (d > 15u) {
            return 0;
        }
        if (i & 1u) {
            out[i / 2u] = (unsigned char)(out[i / 2u] | d);
        } else {
            out[i / 2u] = (unsigned char)(d << 4);
        }
    }
    return 1;
}

static int lx_pilot_limits_valid(const float l[8]) {
    for (unsigned i = 0; i < 8u; i++) {
        if (i != 1u && !isfinite(l[i])) {
            return 0;
        }
    }
    return l[0] >= 0.0f && l[3] >= 0.0f && l[4] >= 0.0f && l[5] >= 0.0f && l[6] >= 0.0f && l[7] >= 0.0f;
}

static float lx_pilot_target(const lx_pilot_record *r, const float l[8], unsigned group, unsigned axis, int *forced) {
    if (group == 0u) {
        static const unsigned value[3] = {3u, 4u, 5u}, limit[3] = {6u, 5u, 7u};
        return lx_pilot_axis(r->q[value[axis]]) * l[limit[axis]];
    }
    if (axis == 0u) {
        return lx_pilot_axis(r->q[0]) * l[3];
    }
    if (axis == 1u) {
        return lx_pilot_axis(r->q[1]) * l[4];
    }
    float z = lx_pilot_axis(r->q[2]);
    if (r->mode & (LX_PILOT_MODE_BOOST | LX_PILOT_MODE_TRAVEL)) {
        z = 1.0f;
        if (forced) {
            *forced = 1;
        }
    }
    return z >= 0.0f ? z * l[0] : z * fabsf(l[2]);
}

static void lx_pilot_script(unsigned slot, uint64_t tick, uint64_t start, lx_pilot_record *r) {
    memset(r, 0, sizeof(*r));
    r->mode = LX_PILOT_MODE_ASSIST;
    r->capture16 = (uint16_t)tick;
    int16_t full = (slot & 1u) ? 32767 : -32767, half = (slot & 1u) ? 16384 : -16384;
    switch (tick < start ? 4u : (unsigned)((tick - start) / 120u % 5u)) {
        case 0:
            r->q[2] = 32767;
            break;
        case 1:
            r->q[2] = 32767;
            r->q[4] = half;
            break;
        case 2:
            r->q[2] = 16384;
            r->q[3] = half;
            break;
        case 3:
            r->q[0] = full;
            r->q[5] = half;
            break;
        default:
            break;
    }
    r->q[6] = r->q[2];
}

/* ---- Steering call site classifier & velocity request hook (SysV ABI) ---- */

static int lx_request_site(uintptr_t caller_va, unsigned *group, unsigned *axis) {
    static const uint32_t sites[6] = {
            LX_REQUEST_ANG_RET_0, LX_REQUEST_ANG_RET_1, LX_REQUEST_ANG_RET_2,
            LX_REQUEST_LIN_RET_0, LX_REQUEST_LIN_RET_1, LX_REQUEST_LIN_RET_2,
    };
    for (unsigned i = 0; i < 6u; i++) {
        if (caller_va == (uintptr_t)x4_linux_va(sites[i])) {
            *group = i / 3u;
            *axis = i % 3u;
            return 1;
        }
    }
    return 0;
}

static void lx_pilot_request_core(lx_request_fn orig, void *self, int axis, double value, double epsilon,
                                  uintptr_t caller_va) {
    unsigned group = 0, expected = 0;
    double chosen = value;
    if (!InterlockedCompareExchange(&lx_pilot_live, 0, 0) || !lx_request_site(caller_va, &group, &expected)) {
        orig(self, axis, value, epsilon);
        return;
    }
    InterlockedIncrement64(&lx_pilot_open);
    InterlockedIncrement64(&lx_pilot_calls);
    if (axis == (int)expected && lx_pilot_frame_tick == stats.issued) {
        unsigned char *solver = (unsigned char *)self - (group ? LX_SOLVER_LINEAR : LX_SOLVER_ANGULAR);
        for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
            lx_pilot_slot *s = &lx_pilot_slots[i];
            unsigned char *actual = NULL;
            float limits[8];
            int forced = 0;
            if (!s->driving || s->solver != solver) {
                continue;
            }
            if (!gate_read_local(s->agent + LX_AGENT_SOLVER, &actual, 8) || actual != solver) {
                break;
            }
            if (!gate_read_local(s->agent + LX_AGENT_LIMITS, limits, sizeof(limits)) ||
                !lx_pilot_limits_valid(limits)) {
                InterlockedIncrement64(&lx_pilot_bad_limits);
                break;
            }
            chosen = (double)lx_pilot_target(&s->record, limits, group, expected, &forced);
            uint64_t bits = 0;
            memcpy(&bits, &chosen, 8);
            uint64_t mix =
                    lockstep_seed(LX_PILOT_DOMAIN, lx_pilot_frame_tick, s->saved, group * 3u + expected, bits, 0);
            InterlockedIncrement64(&s->applied[group]);
            InterlockedIncrement64(&lx_pilot_frame_applied);
            InterlockedIncrement64(&lx_pilot_applied);
            InterlockedExchangeAdd64(&lx_pilot_frame_receipt, (LONG64)mix);
            InterlockedExchangeAdd64(&lx_pilot_receipt, (LONG64)mix);
            if (forced) {
                InterlockedIncrement64(&lx_pilot_forced);
            }
            break;
        }
    }
    orig(self, axis, chosen, epsilon);
    InterlockedDecrement64(&lx_pilot_open);
}

static void lx_pilot_request_dispatch(void *self, int axis, double value, double epsilon) {
    const unsigned char *ret = (const unsigned char *)__builtin_return_address(0);
    uintptr_t caller_va =
            image ? (uintptr_t)(ret - image) + (uintptr_t)LX_IMAGE_BASE : (uintptr_t)ret;
    lx_request_fn orig = lx_pilot_trampoline_override
                                 ? lx_pilot_trampoline_override
                                 : (lx_request_fn)(void *)(lx_pilot_page + 0x20u);
    if (InterlockedCompareExchange(&lx_pilot_entry_owner, 0, 0)) {
        lx_pilot_request_core(orig, self, axis, value, epsilon, caller_va);
        return;
    }
    orig(self, axis, value, epsilon);
}

/* ---- Pins, install & restore ---- */

static int lx_pilot_pins(void) {
    if (!lx_pilot_pins_checked) {
        static const unsigned char p_req[6] = {0x41, 0x54, 0x48, 0x63, 0xf6, 0x55};
        static const unsigned char p_auth[3] = {0x48, 0x83, 0x3d};
        static const unsigned char p_ref[3] = {0x53, 0x0f, 0xb6};
        static const unsigned char p_space[3] = {0x83, 0xff, 0x08};
        static const unsigned char p_act[6] = {0x55, 0x53, 0x48, 0x83, 0xec, 0x08};
        static const unsigned char p_st[3] = {0x83, 0xff, 0x77};
        static const unsigned char p_rng[3] = {0x83, 0xff, 0x21};
        static const unsigned char p_chan[6] = {0x55, 0x53, 0x48, 0x83, 0xec, 0x28};
        int ok = lx_pslot_code_pin(LX_REQUEST_VA, 165u,
                                   "db303d7a570fa3a028772f1cdfa341d80e54a47eeb493387a39c5df27bffcce5", p_req,
                                   sizeof(p_req)) &&
                 lx_pslot_code_pin(LX_PC_AUTHORITY_VA, 86u,
                                   "1a796356b0e1ca17860fbc4cff9fa7303ab57a43f136b622d1f5a6dfd160fbcf", p_auth,
                                   sizeof(p_auth)) &&
                 lx_pslot_code_pin(LX_PC_REFRESH_VA, 126u,
                                   "f67f10bb0b480c547eb1e2cab091efec0ef1d861d8a95b08468c3a35cb56ad71", p_ref,
                                   sizeof(p_ref)) &&
                 lx_pslot_code_pin(LX_PC_SPACE_VA, 361u,
                                   "383a9ed38957ec08363ae72a3e1408bf5494aac7f7ffbed8ba9546e1bf29a5d7", p_space,
                                   sizeof(p_space)) &&
                 lx_pslot_code_pin(LX_PC_ACTION_HANDLER_VA, 112u,
                                   "0c8c6e36b0ec58eebead96d68da26bad3f3f22f4056286eeadb1ef5dee563f35", p_act,
                                   sizeof(p_act)) &&
                 lx_pslot_code_pin(LX_PC_STATE_HANDLER_VA, 64u,
                                   "396d9588b9f7dbe0611709908a0dba324c3d3e90062654d4ddb25e4e3ba50878", p_st,
                                   sizeof(p_st)) &&
                 lx_pslot_code_pin(LX_PC_RANGE_HANDLER_VA, 64u,
                                   "5e7dcea4708d8f2599a7d6778dad8b546373efdb05c7bacf58eb4b7db1c57ffc", p_rng,
                                   sizeof(p_rng)) &&
                 lx_pslot_code_pin(LX_PC_CHAN_GETTER_VA, 64u, NULL, p_chan, sizeof(p_chan));
        /* Verify all 6 Steering velocity request call opcodes & targets on both 611726 and 634655. */
        static const uint32_t calls[6] = {
                LX_REQUEST_ANG_RET_0 - 5u, LX_REQUEST_ANG_RET_1 - 5u, LX_REQUEST_ANG_RET_2 - 5u,
                LX_REQUEST_LIN_RET_0 - 5u, LX_REQUEST_LIN_RET_1 - 5u, LX_REQUEST_LIN_RET_2 - 5u,
        };
        for (unsigned i = 0; ok && i < 6u; i++) {
            const unsigned char *c = LX(calls[i]);
            int32_t rel = 0;
            memcpy(&rel, c + 1, 4);
            ok = (c[0] == 0xe8 && (c + 5 + rel) == LX(LX_REQUEST_VA));
        }
        lx_pilot_pins_checked = ok ? 1 : -1;
    }
    return lx_pilot_pins_checked == 1;
}

static int lx_pilot_install(void) {
    if (lx_pilot_installed) {
        return 1;
    }
    if (!lx_pilot_armed || !stats.active || !image || !lx_pilot_pins()) {
        return 0;
    }
    unsigned char *entry = LX(LX_REQUEST_VA);
    if (!lx_pilot_page) {
        unsigned char *p = gate_near_page(entry);
        if (!p) {
            return 0;
        }
        memset(p, 0xcc, GATE_PAGE);
        /* +0x00: dispatch stub: jmp [rip+0] -> lx_pilot_request_dispatch */
        void *disp = (void *)lx_pilot_request_dispatch;
        p[0] = 0xff;
        p[1] = 0x25;
        memset(p + 2, 0, 4);
        memcpy(p + 6, &disp, 8);
        /* +0x20: trampoline: 6-byte relocated prologue + jmp [rip+0] -> entry+6 */
        void *cont = (void *)(entry + LX_REQUEST_PROLOGUE);
        memcpy(p + 0x20u, entry, LX_REQUEST_PROLOGUE);
        p[0x20u + LX_REQUEST_PROLOGUE] = 0xff;
        p[0x20u + LX_REQUEST_PROLOGUE + 1u] = 0x25;
        memset(p + 0x20u + LX_REQUEST_PROLOGUE + 2u, 0, 4);
        memcpy(p + 0x20u + LX_REQUEST_PROLOGUE + 6u, &cont, 8);
        if (mprotect(p, GATE_PAGE, PROT_READ | PROT_EXEC)) {
            munmap(p, GATE_PAGE);
            return 0;
        }
        lx_pilot_page = p;
    }
    intptr_t dist = (intptr_t)lx_pilot_page - (intptr_t)(entry + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return 0;
    }
    memcpy(&lx_pilot_request_orig, entry, 8);
    lx_pilot_request_patched = lx_pilot_request_orig;
    unsigned char *b = (unsigned char *)&lx_pilot_request_patched;
    b[0] = 0xe9;
    int32_t rel = (int32_t)dist;
    memcpy(b + 1, &rel, 4);
    b[5] = 0x90; /* complete the 6-byte prologue cleanly */
    InterlockedExchange(&lx_pilot_entry_owner, 1);
    if (!gate_code_swap64(entry, lx_pilot_request_orig, lx_pilot_request_patched)) {
        InterlockedExchange(&lx_pilot_entry_owner, 0);
        return 0;
    }
    lx_pilot_installed = 1;
    lx_pilot_restored = 0;
    return 1;
}

static int lx_pilot_owned(void) {
    if (!lx_pilot_installed) {
        return 1;
    }
    uint64_t cur = 0;
    memcpy(&cur, LX(LX_REQUEST_VA), 8);
    return cur == lx_pilot_request_patched;
}

static void lx_pilot_controls_release(void) {
    if (!lx_pilot_controls_owned || !image) {
        return;
    }
    uint32_t *counter = (uint32_t *)LX(LX_PC_COUNTER_VA);
    if (*counter > 0u) {
        --(*counter);
    }
    lx_pilot_controls_owned = 0;
    ((lx_pilot_refresh_fn)(void *)LX(LX_PC_REFRESH_VA))(lx_pilot_controls_present ? 1 : 0);
}

static void lx_pilot_restore(void) {
    if (!lx_pilot_armed) {
        return;
    }
    InterlockedExchange(&lx_pilot_live, 0);
    if (lx_pilot_installed && gate_code_swap64(LX(LX_REQUEST_VA), lx_pilot_request_patched, lx_pilot_request_orig)) {
        lx_pilot_installed = 0;
        InterlockedExchange(&lx_pilot_entry_owner, 0);
    }
    lx_pilot_controls_release();
    lx_pilot_restored = !lx_pilot_installed && !lx_pilot_controls_owned;
    if (!lx_pilot_restored) {
        lx_pilot_stage = "restore_refused";
    }
}

/* ---- Slot resolve, staging, pass & local capture ---- */

static uint64_t lx_pilot_reverse(uint64_t saved) {
    if (!world_identities || !world_identity_count || !saved) {
        return 0;
    }
    uint64_t found = 0;
    for (unsigned i = 0; i < WORLD_IDENTITY_CAPACITY; i++) {
        if (world_identities[i].runtime && world_identities[i].saved == saved) {
            if (found) {
                return 0;
            }
            found = world_identities[i].runtime;
        }
    }
    return found;
}

static int lx_pilot_resolve_slot(lx_pilot_slot *s, void *player_object) {
    unsigned char *object = NULL, *controller = NULL, *agent = NULL, *solver = NULL;
    void *back = NULL;
    uint64_t id = 0;
    s->object = s->agent = s->solver = NULL;
    s->resolved = s->player = 0;
    s->why = "-";
    if (!s->reversed) {
        s->runtime = lx_pilot_reverse(s->saved);
        s->reversed = 1;
    }
    if (!s->runtime) {
        s->why = "no_runtime";
        return 0;
    }
    void *map = world_component_map ? *world_component_map : *(void **)LX(LX_COMPONENT_MAP_VA);
    lxw_find_fn find = world_find ? world_find : (lxw_find_fn)(void *)LX(LX_FIND_VA);
    if (!find || !map) {
        s->why = "no_registry";
        return 0;
    }
    object = (unsigned char *)find(map, s->runtime, 4, 0);
    if (!object) {
        s->why = "not_found";
        return 0;
    }
    if (!gate_read_local(object + LXW_OBJ_RUNTIME, &id, 8) || id != s->runtime) {
        s->why = "id";
        return 0;
    }
    if (!gate_read_local(object + LXW_OBJ_CONTROLLER, &controller, 8) || !controller) {
        s->why = "no_controller";
        return 0;
    }
    if (!gate_read_local(controller + LXW_NAV_OWNER, &back, 8) || back != object) {
        s->why = "controller_back";
        return 0;
    }
    if (!gate_read_local(controller + LXW_NAV_AGENT, &agent, 8) || !agent) {
        s->why = "no_agent";
        return 0;
    }
    if (!gate_read_local(agent + LXW_AGENT_OWNER, &back, 8) || back != object) {
        s->why = "agent_back";
        return 0;
    }
    if (!gate_read_local(agent + LX_AGENT_SOLVER, &solver, 8) || !solver) {
        s->why = "solver";
        return 0;
    }
    s->object = object;
    s->agent = agent;
    s->solver = solver;
    s->resolved = 1;
    s->player = player_object && object == player_object;
    return 1;
}

static unsigned char *lx_pilot_player_controller(void) {
    if (!image || !lx_pslot_pins()) {
        return NULL;
    }
    unsigned char *pc = (unsigned char *)((lx_get_pc_fn)(void *)LX(LX_GET_OCCUPIED_PC_VA))();
    uintptr_t vt = 0;
    return pc && gate_read_local(pc, &vt, 8) && vt == (uintptr_t)LX(LX_PC_VTABLE) ? pc : NULL;
}

static int lx_pilot_stage_record(unsigned slot, const unsigned char bytes[LX_PILOT_RECORD_BYTES], uint64_t now) {
    if (!lx_pilot_armed || slot < 1u || slot > lx_pilot_slot_count || !now) {
        return 0;
    }
    lx_pilot_record tmp;
    if (!lx_pilot_decode(bytes, &tmp)) {
        return 0;
    }
    uint64_t back = (uint16_t)(now - tmp.capture16);
    if (back > now) {
        return 0;
    }
    uint64_t capture = now - back;
    uint64_t apply = capture + lx_pilot_delay;
    if (!capture || apply <= now || apply >= now + LX_PILOT_RING) {
        return 0;
    }
    lx_pilot_staged *st = &lx_pilot_ring[apply % LX_PILOT_RING];
    if (st->tick != apply) {
        memset(st, 0, sizeof(*st));
        st->tick = apply;
    }
    memcpy(st->bytes[slot - 1u], bytes, LX_PILOT_RECORD_BYTES);
    st->present |= 1u << (slot - 1u);
    return 1;
}

static int lx_pilot_before_release(void) {
    if (!lx_pilot_armed) {
        return 1;
    }
    uint64_t tick = stats.issued;
    InterlockedExchange(&lx_pilot_live, 0);
    if (!lx_pilot_installed && !lx_pilot_install()) {
        lx_pilot_stage = "install";
        return 0;
    }
    InterlockedExchange64(&lx_pilot_frame_applied, 0);
    InterlockedExchange64(&lx_pilot_frame_receipt, 0);
    unsigned char *controller = lx_pilot_player_controller();
    void *player_obj = NULL;
    if (controller && !gate_read_local(controller + LXW_NAV_OWNER, &player_obj, 8)) {
        player_obj = NULL;
    }
    for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
        lx_pilot_resolve_slot(&lx_pilot_slots[i], player_obj);
        lx_pilot_slots[i].driving = 0;
    }
    if (lx_pilot_suppress) {
        int present = controller != NULL;
        lx_pilot_controls_present = present;
        if (tick + LX_PILOT_SUPPRESS_LEAD == lx_pilot_start && !lx_pilot_controls_owned) {
            ++(*(uint32_t *)LX(LX_PC_COUNTER_VA));
            lx_pilot_controls_owned = 1;
            ((lx_pilot_refresh_fn)(void *)LX(LX_PC_REFRESH_VA))(present ? 1 : 0);
        } else if (tick == lx_pilot_stop + 1u) {
            lx_pilot_controls_release();
        }
    }
    if (tick >= lx_pilot_start && tick <= lx_pilot_stop) {
        const lx_pilot_staged *st = &lx_pilot_ring[tick % LX_PILOT_RING];
        for (unsigned i = 0; i < lx_pilot_slot_count; i++) {
            lx_pilot_slot *s = &lx_pilot_slots[i];
            if (!s->resolved || (lx_pilot_absent_mask & (1u << i))) {
                continue;
            }
            if (lx_pilot_source == LX_PILOT_SOURCE_SCRIPT) {
                lx_pilot_script(i + 1u, tick, lx_pilot_start, &s->record);
                s->driving = 1;
            } else if (st->tick == tick && (st->present & (1u << i)) && lx_pilot_decode(st->bytes[i], &s->record)) {
                s->driving = 1;
            }
        }
    }
    lx_pilot_frame_tick = tick;
    ++lx_pilot_frames;
    lx_pilot_stage = "live";
    InterlockedExchange(&lx_pilot_live, 1);
    return 1;
}

static int lx_pilot_capture_native(uint64_t tick, lx_pilot_record *r, const char **why) {
    unsigned char *controller = lx_pilot_player_controller();
    float values[7];
    unsigned char triggers[4];
    memset(r, 0, sizeof(*r));
    if (!controller) {
        *why = "no_player_controller";
        return 0;
    }
    lx_pilot_value_fn get_chan = (lx_pilot_value_fn)(void *)LX(LX_PC_CHAN_GETTER_VA);
    for (unsigned i = 0; i < 6u; i++) {
        values[i] = get_chan(controller, 0x6cu + i);
    }
    if (!gate_read_local(LX(LX_PC_DESIRED_THROTTLE_VA), &values[6], 4)) {
        *why = "throttle";
        return 0;
    }
    for (unsigned i = 0; i < 7u; i++) {
        if (!isfinite(values[i])) {
            *why = "nonfinite";
            return 0;
        }
        r->q[i] = lx_pilot_quantize(values[i]);
    }
    /* Flight assist bit from U::Player+0x6a9c when available (defaults on). */
    unsigned char **pslot = lx_universe_player_slot();
    unsigned char assist = 1;
    if (pslot && *pslot && gate_read_local(*pslot + 0x6a9cu, &assist, 1)) {
        if (assist) {
            r->mode |= LX_PILOT_MODE_ASSIST;
        }
    } else {
        r->mode |= LX_PILOT_MODE_ASSIST;
    }
    if (gate_read_local(LX(LX_PC_TRIGGERS_VA), triggers, 4)) {
        for (unsigned i = 0; i < 4u; i++) {
            if (triggers[i]) {
                r->buttons |= (unsigned char)(1u << i);
            }
        }
    }
    r->capture16 = (uint16_t)tick;
    return 1;
}

static int lx_pilot_capture(uint64_t tick, unsigned char out[LX_PILOT_RECORD_BYTES], const char **why) {
    if (!lx_pilot_armed || !tick) {
        *why = "not_armed";
        return 0;
    }
    lx_pilot_local *l = &lx_pilot_locals[tick % LX_PILOT_LOCAL_RING];
    if (l->used && l->capture == tick) {
        memcpy(out, l->bytes, LX_PILOT_RECORD_BYTES);
        return 1;
    }
    lx_pilot_record r;
    if (!lx_pilot_capture_native(tick, &r, why)) {
        return 0;
    }
    lx_pilot_encode(&r, out);
    InterlockedIncrement64(&lx_pilot_captures);
    if (lx_pilot_source == LX_PILOT_SOURCE_WIRE) {
        l->capture = tick;
        l->apply = tick + lx_pilot_delay;
        l->used = 1;
        memcpy(l->bytes, out, LX_PILOT_RECORD_BYTES);
    }
    return 1;
}

/* ---- Lua surface ---- */

static int lx_pilot_parse_manifest(const char *text, uint64_t saved[LX_PILOT_SLOTS], unsigned *count) {
    if (!text || !text[0]) {
        return 0;
    }
    unsigned n = 0;
    const char *p = text;
    while (*p) {
        if (n >= LX_PILOT_SLOTS) {
            return 0;
        }
        uint64_t v = 0;
        for (unsigned i = 0; i < 16u; i++) {
            char c = p[i];
            unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                         : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                                : 16u;
            if (d > 15u) {
                return 0;
            }
            v = (v << 4) | d;
        }
        if (!v) {
            return 0;
        }
        saved[n++] = v;
        p += 16;
        if (*p == ',') {
            ++p;
            if (!*p) {
                return 0;
            }
        } else if (*p) {
            return 0;
        }
    }
    *count = n;
    return n >= 1u;
}

static int lua_pilot_inputs(lua_State *L) {
    const char *manifest = p_lua_tolstring(L, 1, NULL);
    const char *source = p_lua_tolstring(L, 2, NULL);
    double delay = p_lua_tonumber(L, 3);
    double start = p_lua_tonumber(L, 4);
    double stop = p_lua_tonumber(L, 5);
    double suppress = p_lua_tonumber(L, 6);
    uint64_t saved[LX_PILOT_SLOTS];
    unsigned count = 0;
    unsigned src = source && !strcmp(source, "wire")     ? LX_PILOT_SOURCE_WIRE
                   : source && !strcmp(source, "script") ? LX_PILOT_SOURCE_SCRIPT
                                                         : 0u;
    int valid = src && lx_pilot_parse_manifest(manifest, saved, &count) && isfinite(delay) && floor(delay) == delay &&
                delay >= LX_PILOT_DELAY_MIN && delay <= LX_PILOT_DELAY_MAX && isfinite(start) &&
                floor(start) == start && start >= LX_PILOT_SUPPRESS_LEAD + 1u && isfinite(stop) &&
                floor(stop) == stop && stop >= start && stop <= LX_PILOT_TICK_MAX &&
                (suppress == 0.0 || suppress == 1.0);
    if (!valid || !stats.active || !accept_ui() || stats.issued) {
        p_lua_pushnumber(L, 0.0);
        return 1;
    }
    if (lx_pilot_armed) {
        int same = count == lx_pilot_slot_count && src == lx_pilot_source && (unsigned)delay == lx_pilot_delay &&
                   (uint64_t)start == lx_pilot_start && (uint64_t)stop == lx_pilot_stop &&
                   (unsigned)suppress == lx_pilot_suppress;
        for (unsigned i = 0; same && i < count; i++) {
            same = lx_pilot_slots[i].saved == saved[i];
        }
        p_lua_pushnumber(L, same ? 1.0 : 0.0);
        return 1;
    }
    memset(lx_pilot_slots, 0, sizeof(lx_pilot_slots));
    memset(lx_pilot_ring, 0, sizeof(lx_pilot_ring));
    memset(lx_pilot_locals, 0, sizeof(lx_pilot_locals));
    for (unsigned i = 0; i < count; i++) {
        lx_pilot_slots[i].saved = saved[i];
        lx_pilot_slots[i].why = "unseen";
    }
    lx_pilot_slot_count = count;
    lx_pilot_source = src;
    lx_pilot_delay = (unsigned)delay;
    lx_pilot_start = (uint64_t)start;
    lx_pilot_stop = (uint64_t)stop;
    lx_pilot_suppress = (unsigned)suppress;
    lx_pilot_armed = 1;
    lx_pilot_stage = "armed";
    p_lua_pushnumber(L, 1.0);
    return 1;
}

static int lua_pilot_capture(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    unsigned char raw[LX_PILOT_RECORD_BYTES];
    char hex[2u * LX_PILOT_RECORD_BYTES + 1u];
    const char *why = "args";
    if (!accept_ui() || !isfinite(tick) || tick < 1.0 || floor(tick) != tick ||
        !lx_pilot_capture((uint64_t)tick, raw, &why)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    lx_pilot_hex(raw, LX_PILOT_RECORD_BYTES, hex);
    p_lua_pushlstring(L, hex, 2u * LX_PILOT_RECORD_BYTES);
    return 1;
}

static int lua_pilot_apply(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *hex = p_lua_tolstring(L, 2, &len);
    unsigned char raw[LX_PILOT_RECORD_BYTES];
    int ok = accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1.0 && slot <= LX_PILOT_SLOTS &&
             lx_pilot_unhex(hex, len, raw) && lx_pilot_stage_record((unsigned)slot, raw, stats.issued);
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_absent(lua_State *L) {
    double mask = p_lua_tonumber(L, 1), rejoin = p_lua_tonumber(L, 2);
    int ok = isfinite(mask) && floor(mask) == mask && mask >= 0.0 && mask <= 255.0 && isfinite(rejoin) &&
             floor(rejoin) == rejoin && rejoin >= 0.0 && rejoin <= 255.0;
    if (ok) {
        lx_pilot_open_mask = (unsigned)mask;
        lx_pilot_absent_mask = (unsigned)mask;
        lx_pilot_rejoin_mask = (unsigned)rejoin;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_inputs_status(lua_State *L) {
    char out[384];
    int n = snprintf(out, sizeof(out),
                     "armed=%d stage=%s pins=%d installed=%d restored=%d slots=%u source=%s delay=%u "
                     "window=%llu..%llu frames=%llu calls=%llu applied=%llu captures=%llu receipt=%016llx",
                     lx_pilot_armed, lx_pilot_stage, lx_pilot_pins_checked, lx_pilot_installed, lx_pilot_restored,
                     lx_pilot_slot_count,
                     lx_pilot_source == LX_PILOT_SOURCE_WIRE     ? "wire"
                     : lx_pilot_source == LX_PILOT_SOURCE_SCRIPT ? "script"
                                                                 : "none",
                     lx_pilot_delay, (unsigned long long)lx_pilot_start, (unsigned long long)lx_pilot_stop,
                     (unsigned long long)lx_pilot_frames, (unsigned long long)lx_pilot_calls,
                     (unsigned long long)lx_pilot_applied, (unsigned long long)lx_pilot_captures,
                     (unsigned long long)lx_pilot_receipt);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_pilot_inputs_frame(lua_State *L) {
    char out[192];
    int n = snprintf(out, sizeof(out), "tick=%llu applied=%llu receipt=%016llx",
                     (unsigned long long)lx_pilot_frame_tick, (unsigned long long)lx_pilot_frame_applied,
                     (unsigned long long)lx_pilot_frame_receipt);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_pilot_pending(lua_State *L) {
    unsigned n = 0;
    for (unsigned i = 0; i < LX_PILOT_LOCAL_RING; i++) {
        if (lx_pilot_locals[i].used && lx_pilot_locals[i].apply > lx_pilot_frame_tick) {
            ++n;
        }
    }
    p_lua_pushnumber(L, (double)n);
    return 1;
}
