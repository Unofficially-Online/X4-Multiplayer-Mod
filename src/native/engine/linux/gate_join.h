/* Native Linux ELF64 hot-join save + X4MPJN01 v13 join package writer and loader
 * (Linux twin of src/native/engine/session/join/join.h & join_world.h).
 * Included by gate_linux.c only, after gate_pilot_lifecycle.h.
 *
 * At the agreed join tick T (main thread at gate_tick boundary, after MoveWorker posted semSimDone):
 *   1. Audits armed Linux modules (MODULES section; strict mode refuses unsupported/unaudited,
 *      report mode sets header flag bit 0).
 *   2. Configures Linux GameClass::Save(0) globals (synchronous, compresssaves=1, save\mpjoin\j<T>,
 *      MoveWorker TLS swap/restore, sound/online suppressed, all globals cleanly saved & restored)
 *      to write <folder>/mpjoin/j<T>.xml.gz and computes its SHA-256 + byte length.
 *   3. Captures live world side-tables available on Native Linux:
 *      - GATE (sec 1, 256B), IDS (sec 2, saved + created), MODULES (sec 6), LUA (sec 8)
 *      - HEALTH (sec 9), POSE (sec 10), SHIELD (sec 11), ATTN (sec 13), KEYS (sec 14),
 *        PATH (sec 15, 2 PATH_MANAGER records), DOCK (sec 22), GONE (sec 49)
 *      - Well-formed zero-count section headers for all remaining v13 sections (1..102)
 *   4. Computes the exact v13 portable digest (native_gate_join.py portable_digest), writes
 *      <folder>/mpjoin/j<T>.x4join atomically via .tmp + fsync + rename (after j<T>.xml.gz is
 *      complete so JoinSender never observes partial files), and hashes the final package. */

#define LX_JOIN_MAGIC "X4MPJN01"
#define LX_JOIN_PKG_VERSION 13u
#define LX_JOIN_SECTIONS_V13 102u
#define LX_JOIN_LUA_MAX (1u << 20)
#define LX_JOIN_TEXT_MAX (1u << 25) /* a Windows saver's text part: the rows of a young world's parts */
#define LX_JOIN_PATH_MAX 512u
#define LX_JOIN_MAX_RECORDS 4000000u

#define LX_JOIN_FS_DIR "save\\mpjoin\\"
#define LX_JOIN_FS_SUBDIR "/mpjoin/"

/* Refusal/failure reasons matching Windows JOIN_WHY_* and native_gate_join.py REASONS. */
enum {
    LX_JOIN_WHY_NONE = 0,
    LX_JOIN_WHY_NOT_ARMED = 1,
    LX_JOIN_WHY_NOT_POSSIBLE = 2,
    LX_JOIN_WHY_SAVE_FAILED = 3,
    LX_JOIN_WHY_FILE_MISSING = 4,
    LX_JOIN_WHY_CAPTURE = 5,
    LX_JOIN_WHY_UNSUPPORTED = 6,
    LX_JOIN_WHY_PACKAGE_WRITE = 7,
    LX_JOIN_WHY_BUSY = 8,
    LX_JOIN_WHY_TIMEOUT = 9,
    LX_JOIN_WHY_MISMATCH = 10
};

enum {
    LX_JOIN_IDLE = 0,
    LX_JOIN_ARMED = 1,
    LX_JOIN_DONE = 2,
    LX_JOIN_FAILED = 3,
    LX_JOIN_WRITING = 4
};

enum {
    LX_JOIN_STRICT = 0,
    LX_JOIN_REPORT = 1
};

enum {
    LX_JOIN_SEC_GATE = 1,
    LX_JOIN_SEC_IDS = 2,
    LX_JOIN_SEC_WAKE = 3,
    LX_JOIN_SEC_WAKEVEC = 4,
    LX_JOIN_SEC_MDHEAP = 5,
    LX_JOIN_SEC_MODULES = 6,
    LX_JOIN_SEC_CTX = 7,
    LX_JOIN_SEC_LUA = 8,
    LX_JOIN_SEC_HEALTH = 9,
    LX_JOIN_SEC_POSE = 10,
    LX_JOIN_SEC_SHIELD = 11,
    LX_JOIN_SEC_NAV = 12,
    LX_JOIN_SEC_ATTN = 13,
    LX_JOIN_SEC_KEYS = 14,
    LX_JOIN_SEC_PATH = 15,
    LX_JOIN_SEC_REGION = 16,
    LX_JOIN_SEC_FLIGHT = 17,
    LX_JOIN_SEC_SPLINE = 18,
    LX_JOIN_SEC_AGENT = 19,
    LX_JOIN_SEC_ROUTE = 20,
    LX_JOIN_SEC_PARAM = 21,
    LX_JOIN_SEC_DOCK = 22,
    LX_JOIN_SEC_GONE = 49,
    LX_JOIN_SEC_BAYF = 102,
    LX_JOIN_SEC_RRCS = 103,
    LX_JOIN_SEC_VIEWM = 104
};

enum {
    LX_JOIN_HEALTH_SHIELD = 1u,
    LX_JOIN_HEALTH_FULL = 2u,
    LX_JOIN_SHIELD_MODS_PRESENT = 1u,
    LX_JOIN_ATTN_DUE = 1u,
    LX_JOIN_KEYS_ATTENTION_ALL = 1u,
    LX_JOIN_KEYS_NAV_PROBE = 2u,
    LX_JOIN_KEYS_NAV_PARAMS = 3u,
    LX_JOIN_PATH_KIND_MANAGER = 0u
};

/* ---- Binary record layouts (bit-exact with session/join/join/records.h & native_gate_join.py) ---- */

typedef struct {
    uint64_t tick, game, real;
    uint32_t wire_version, clients, lookahead, tick_hz, slot, md_seq;
    uint64_t rid_next, created_generation;
    uint32_t created_live, identities, ctx_count, wake_count, vec_index, vec0, vec1, md_count, md_void,
            md_release, md_queued, unsupported;
    char digest[64];
    unsigned char portable[16];
    uint64_t save_us, capture_us;
    uint32_t ambiguous, flags;
    unsigned char fixture[12];
    unsigned char flight[12];
    uint64_t cid;
    uint64_t unpaused;
} lx_join_gate_rec;

typedef struct {
    uint64_t runtime, portable;
    uint32_t klass, pad;
} lx_join_id_rec;

typedef struct {
    uint64_t portable, hull, value, changed, maximum;
    uint32_t flags, count;
} lx_join_health_rec;

typedef struct {
    uint64_t portable;
    uint32_t kind, form;
    uint32_t xyz[12];
} lx_join_pose_rec;

typedef struct {
    uint64_t portable, delay;
    uint32_t rate, factor, mods[3], flags;
} lx_join_shield_rec;

typedef struct {
    uint32_t xyz[18];
    uint64_t ref[2];
    uint64_t eta;
    uint32_t mode;
    uint8_t arrived, notified, layer, pending_state;
    uint64_t pending_ref;
    uint64_t pending_count;
} lx_join_nav_bank;

typedef struct {
    uint64_t portable, refresh, params_due, probe_due;
    uint32_t relation;
    uint8_t params_on, probe_on, flags, pad;
    lx_join_nav_bank bank[2];
} lx_join_nav_rec;

_Static_assert(sizeof(lx_join_nav_bank) == 120 && sizeof(lx_join_nav_rec) == 280,
               "Linux NAV record layout must match native_gate_join.py (120B bank, 280B rec)");

typedef struct {
    uint64_t portable, due;
    uint32_t level, flags;
} lx_join_attn_rec;

typedef struct {
    uint64_t key;
    uint32_t table, actor;
} lx_join_key_rec;

typedef struct {
    uint64_t portable;
    uint32_t kind, vector, batch, position, value, flags;
} lx_join_path_rec;

typedef struct {
    uint64_t portable;
    uint32_t kind, flags;
    uint64_t time;
    uint32_t animation;
    unsigned char option[2];
    uint16_t reserved;
    uint32_t xyz[14 * 3];
} lx_join_dock_rec;

typedef struct {
    uint64_t portable;
} lx_join_gone_rec;

_Static_assert(sizeof(lx_join_gate_rec) == 256 && sizeof(lx_join_id_rec) == 24 &&
                       sizeof(lx_join_health_rec) == 48 && sizeof(lx_join_pose_rec) == 64 &&
                       sizeof(lx_join_shield_rec) == 40 && sizeof(lx_join_attn_rec) == 24 &&
                       sizeof(lx_join_key_rec) == 16 && sizeof(lx_join_path_rec) == 32 &&
                       sizeof(lx_join_dock_rec) == 200 && sizeof(lx_join_gone_rec) == 8,
               "Linux X4MPJN01 v13 record layout (native_gate_join.py)");

typedef struct {
    unsigned char *data;
    size_t size, cap;
    int failed;
} lx_join_buf;

typedef struct {
    uint32_t version, flags;
    unsigned char save_sha[32];
    uint64_t save_bytes;
    lx_join_gate_rec gate;
    lx_join_id_rec *ids;
    uint32_t nids;
    char *modules;
    size_t modules_len;
    uint32_t nmodules;
    char *lua;
    size_t lua_len;
    uint32_t nlua;
    lx_join_health_rec *health;
    uint32_t nhealth;
    lx_join_pose_rec *pose;
    uint32_t npose;
    lx_join_shield_rec *shield;
    uint32_t nshield;
    lx_join_nav_rec *nav;
    uint32_t nnav;
    lx_join_attn_rec *attn;
    uint32_t nattn;
    lx_join_key_rec *keys;
    uint32_t nkeys;
    lx_join_path_rec *path;
    uint32_t npath;
    lx_join_dock_rec *dock;
    uint32_t ndock;
    lx_join_gone_rec *gone;
    uint32_t ngone;
} lx_join_tables;

/* ---- State & test hooks ---- */

static fs_possible_fn lx_join_possible_hook;
static fs_save_fn lx_join_save_hook;
static int lx_join_fork_test_mode; /* 0: auto COW fork when !save_hook, 1: force COW fork, -1: force sync */

static struct {
    int state, mode;
    uint64_t tick;
    unsigned slot_k, mask, why, possible, modified_cleared;
    char folder[LX_JOIN_PATH_MAX];
    char name[16];
    char detail[128];
    pid_t worker_tid;
    unsigned char *mw_tls;
    int fork_active, fork_used, fork_fallback;
    uint64_t fork_us;
    char fork_reason[40];
    lx_join_tables pending;
    uint64_t save_bytes, package_bytes;
    unsigned char save_sha[32];
    unsigned char package_sha[32];
    unsigned char portable[16];
    char *lua_text;
    size_t lua_len;
    uint32_t lua_lines;
    uint64_t lua_tick;
    uint64_t save_us, capture_us, write_us;
    uint64_t phase_us[7];
    uint32_t cap_ids, cap_health, cap_pose, cap_shield, cap_nav, cap_attn, cap_keys, cap_path, cap_dock,
            cap_gone;
} lx_join_cap;

static struct {
    int loaded, based, admitted, mode;
    uint32_t version;
    uint64_t base_tick, handover_tick, save_bytes;
    unsigned slot_k, why;
    char package_path[LX_JOIN_PATH_MAX];
    char package_sha[65];
    unsigned char save_sha[32];
    char *lua_text;
    size_t lua_len;
    char last_why[64];
} lx_join_rx;

static uint64_t lx_join_now_us(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000ULL + (uint64_t)t.tv_nsec / 1000ULL;
}

static uint64_t lx_join_bits(double v) {
    uint64_t b = 0;
    memcpy(&b, &v, 8);
    return b;
}

static void lx_join_tables_free(lx_join_tables *t) {
    free(t->ids);
    free(t->modules);
    free(t->lua);
    free(t->health);
    free(t->pose);
    free(t->shield);
    free(t->nav);
    free(t->attn);
    free(t->keys);
    free(t->path);
    free(t->dock);
    free(t->gone);
    memset(t, 0, sizeof(*t));
}

static int lx_join_push_raw(void **arr, uint32_t *count, uint32_t *cap, size_t elem_size, const void *elem) {
    if (*count >= LX_JOIN_MAX_RECORDS) {
        return 0;
    }
    if (*count == *cap) {
        uint32_t next = *cap ? *cap * 2u : 256u;
        if (next > LX_JOIN_MAX_RECORDS) {
            next = LX_JOIN_MAX_RECORDS;
        }
        void *p = realloc(*arr, (size_t)next * elem_size);
        if (!p) {
            return 0;
        }
        *arr = p;
        *cap = next;
    }
    memcpy((unsigned char *)(*arr) + (size_t)(*count) * elem_size, elem, elem_size);
    ++(*count);
    return 1;
}

#define LX_JOIN_PUSH(arr, cnt, cap, val) \
    lx_join_push_raw((void **)&(arr), &(cnt), &(cap), sizeof(*(arr)), &(val))

static void lx_join_put(lx_join_buf *b, const void *p, size_t n) {
    if (b->failed) {
        return;
    }
    if (b->size + n > b->cap) {
        size_t next = b->cap ? b->cap : 65536u;
        while (next < b->size + n) {
            next *= 2u;
        }
        unsigned char *q = (unsigned char *)realloc(b->data, next);
        if (!q) {
            b->failed = 1;
            return;
        }
        b->data = q;
        b->cap = next;
    }
    if (n) {
        memcpy(b->data + b->size, p, n);
        b->size += n;
    }
}

static void lx_join_fail_cap(unsigned why, const char *detail) {
    lx_join_cap.state = LX_JOIN_FAILED;
    lx_join_cap.why = why;
    snprintf(lx_join_cap.detail, sizeof(lx_join_cap.detail), "%s", detail && detail[0] ? detail : "-");
}

/* ---- File I/O & SHA-256 ---- */

static int lx_join_file_sha(const char *path, unsigned char sha[32], uint64_t *bytes) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) {
        return 0;
    }
    const size_t chunk = 1u << 20;
    unsigned char *buf = (unsigned char *)malloc(chunk);
    if (!buf) {
        close(fd);
        return 0;
    }
    lockstep_sha256_ctx c;
    lockstep_sha256_init(&c);
    uint64_t total = 0;
    int ok = 1;
    for (;;) {
        ssize_t n = read(fd, buf, chunk);
        if (n < 0 && errno == EINTR) {
            continue;
        }
        if (n < 0) {
            ok = 0;
            break;
        }
        if (n == 0) {
            break;
        }
        lockstep_sha256_update(&c, buf, (size_t)n);
        total += (uint64_t)n;
    }
    free(buf);
    close(fd);
    if (!ok || total == 0) {
        return 0;
    }
    lockstep_sha256_final(&c, sha);
    *bytes = total;
    return 1;
}

static int lx_join_file_write_atomic(const char *path, const unsigned char *data, size_t size) {
    char tmp[LX_JOIN_PATH_MAX + 96];
    int tn = snprintf(tmp, sizeof(tmp), "%s.tmp", path);
    if (tn <= 0 || (size_t)tn >= sizeof(tmp)) {
        return 0;
    }
    int fd = open(tmp, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
    if (fd < 0) {
        return 0;
    }
    size_t at = 0;
    int ok = 1;
    while (ok && at < size) {
        ssize_t put = write(fd, data + at, size - at);
        if (put < 0 && errno == EINTR) {
            continue;
        }
        if (put <= 0) {
            ok = 0;
            break;
        }
        at += (size_t)put;
    }
    if (ok && fsync(fd) != 0) {
        ok = 0;
    }
    if (close(fd) != 0) {
        ok = 0;
    }
    if (!ok) {
        unlink(tmp);
        return 0;
    }
    if (rename(tmp, path) != 0) {
        unlink(tmp);
        return 0;
    }
    return 1;
}

/* ---- Module audit (MODULES section, Linux twin of session/join/join/modules_cues.h) ---- */

typedef struct {
    const char *name;
    int armed;
    const char *status;
} lx_join_module;

static unsigned lx_join_audit(lx_join_tables *t) {
    const lx_join_module modules[] = {
            {"world_identities", world_identity_installed, "serialized"},
            {"created_identities", (int)created_armed, "serialized"},
            {"portable_created", (int)world_portable_created, "stateless"},
            {"runtime_ids", rid_mode != 0, rid_mode == RID_SET ? "serialized" : "stateless"},
            {"ai_wait_rng", ai_wait_armed, "superseded"},
            {"md_resume_rng", md_resume_armed, "superseded"},
            {"ai_schedule", (int)ai_sched_armed, "unsupported"},
            {"boot_hold", boot_hold_armed, "unaudited"},
            {"md_timed_rng", md_timed_armed, "unaudited"},
            {"script_rng", script_rng_armed, "unaudited"},
            {"find_order", find_order_armed, "unaudited"},
            {"region_rng", region_rng_armed, "unaudited"},
            {"spawn_rng", spawn_rng_armed, "unaudited"},
            {"gravidar_deadlines", gdl_armed, "unaudited"},
            {"event_order", (int)event_order_armed, "unaudited"},
            {"event_rng", (int)linux_event_rng_armed, "unaudited"},
            {"attention", attention_installed, "serialized"},
            {"nav", lxn_installed, "unaudited"},
            {"nav_cadence", nav_cadence_installed, "serialized"},
            {"mass_traffic", lmt_installed, "unaudited"},
            {"region_camera", lxmc_installed, "unaudited"},
            {"travel", travel_inline_installed, "unaudited"},
            {"travel_snapshot", tsnap_installed, "unaudited"},
            {"path_determinism", path_det_mask != 0, "unaudited"},
            {"pilot", lx_pilot_armed, "unaudited"},
            {"bullet_cadence", lxbc_installed, "unaudited"},
            {"render_rng", lx_rrng_installed, "unaudited"},
            {"weapon_fire", wfire_installed, "unaudited"},
            {"engine_rng", erng_installed, "unaudited"},
            {"build_rng", linux_build_rng_installed, "unaudited"},
            {"ship_sound", lxsnd_installed, "unaudited"},
            {"player_timer", pt_installed, "unaudited"},
            {"warp_rng", wr_installed, "unaudited"},
            {"tempzone_order", tz_installed, "unaudited"},
            {"gravidar_wide", (int)gwide_active, "unaudited"},
            {"ui_lazy", lxul_installed, "unaudited"},
            {"path_budget", pbud_installed, "unaudited"},
            {"loadout_order", ll_installed, "unaudited"},
            {"economy_load", economy_rng_installed, "unaudited"},
            {"gravidar", gravidar_installed, "unaudited"},
            {"velocity", lxvd_installed, "unaudited"},
            {"shape", lxsh_installed, "unaudited"},
            {"death", lxd_installed, "unaudited"},
            {"flight", lxf_installed, "unaudited"},
            {"spline", lsj_installed, "unaudited"},
            {"move_rng", lx_mrng_installed, "stateless"},
            {"turret_boot", lx_tboot_installed, "stateless"},
            {"view_events", lx_vev_installed, "stateless"},
            {"nav_local_hold", lx_nrw_installed, "stateless"},
            {"ship_sound_rng", lx_ss_installed, "stateless"},
            {"present_rng", lx_prng_installed, "stateless"},
            {"view_points", lx_view_installed, "stateless"},
            {"ship_bodies", lx_sbody_installed, "stateless"},
            {"gate_sweep", lx_gsw_installed, "stateless"},
    };
    free(t->modules);
    t->modules = NULL;
    t->modules_len = 0;
    t->nmodules = 0;
    lx_join_buf b = {0};
    unsigned bad = 0;
    char line[96];
    for (size_t i = 0; i < sizeof(modules) / sizeof(*modules); i++) {
        if (!modules[i].armed) {
            continue;
        }
        int n = snprintf(line, sizeof(line), "%s=%s\n", modules[i].name, modules[i].status);
        if (n > 0 && (size_t)n < sizeof(line)) {
            lx_join_put(&b, line, (size_t)n);
            ++t->nmodules;
            if (!strcmp(modules[i].status, "unsupported") || !strcmp(modules[i].status, "unaudited")) {
                ++bad;
            }
        }
    }
    if (b.failed) {
        free(b.data);
        return bad ? bad : 1u;
    }
    t->modules = (char *)b.data;
    t->modules_len = b.size;
    t->gate.unsupported = bad;
    return bad;
}

/* ---- Linux in-process GameClass::Save(0) wrapper ---- */

/* Write a libstdc++ SSO short string (<= 15 bytes) into an existing std::string slot.
 * Callers save and restore the raw 32 bytes around GameClass::Save(0), which reads the
 * three save strings strictly read-only. */
static void lx_join_sso_string(unsigned char *slot, const char *text) {
    size_t n = strlen(text);
    if (n > 15u) {
        n = 15u;
    }
    unsigned char *buf = slot + 16;
    uintptr_t ptr = (uintptr_t)buf;
    memset(slot, 0, 32);
    memcpy(slot, &ptr, 8);
    memcpy(slot + 8, &n, 8);
    memcpy(buf, text, n);
    buf[n] = 0;
}

static int lx_join_engine_save(uint64_t tick, const char *folder, const char *name,
                               unsigned char sha_out[32], uint64_t *bytes_out,
                               unsigned *why_out, char *detail, size_t dcap) {
    /* 1. Pre-flight checks on live engine pointers & pending save countdown. */
    if (!lx_join_save_hook) {
        if (!fs_pointer(LX_FS_UNIVERSE_VA) || !fs_pointer(LX_FS_GAME_CLIENT_VA)) {
            *why_out = LX_JOIN_WHY_NOT_POSSIBLE;
            snprintf(detail, dcap, "no_universe");
            return 0;
        }
        int32_t countdown = 0;
        if (!fs_read32(LX(LX_FS_COUNTDOWN_VA), &countdown) || countdown != 0) {
            *why_out = LX_JOIN_WHY_BUSY;
            snprintf(detail, dcap, "engine_save_pending");
            return 0;
        }
    }

    /* 2. Ensure <folder>/mpjoin exists. */
    char dir_path[LX_JOIN_PATH_MAX + 32];
    int dn = snprintf(dir_path, sizeof(dir_path), "%s/mpjoin", folder);
    if (dn <= 0 || (size_t)dn >= sizeof(dir_path)) {
        *why_out = LX_JOIN_WHY_PACKAGE_WRITE;
        snprintf(detail, dcap, "path_long");
        return 0;
    }
    if (mkdir(dir_path, 0755) != 0 && errno != EEXIST) {
        *why_out = LX_JOIN_WHY_PACKAGE_WRITE;
        snprintf(detail, dcap, "mpjoin_folder");
        return 0;
    }

    /* 3. Swap main thread TLS (time, prev_time, view, rng) from MoveWorker TLS for the save. */
    unsigned char *mine = gate_tls_self();
    unsigned char *worker = lx_join_cap.mw_tls ? lx_join_cap.mw_tls : __atomic_load_n(&ui_tls, __ATOMIC_SEQ_CST);
    unsigned char saved_time[8] = {0}, saved_prev[8] = {0}, saved_view[4] = {0}, saved_rng[8] = {0};
    int swapped = (mine && worker && mine != worker);
    if (swapped) {
        memcpy(saved_time, mine + GATE_TLS_LINUX_TIME, 8);
        memcpy(saved_prev, mine + GATE_TLS_LINUX_PREVIOUS_TIME, 8);
        memcpy(saved_view, mine + GATE_TLS_LINUX_VIEW, 4);
        memcpy(saved_rng, mine + GATE_TLS_LINUX_RNG, 8);
        memcpy(mine + GATE_TLS_LINUX_TIME, worker + GATE_TLS_LINUX_TIME, 8);
        memcpy(mine + GATE_TLS_LINUX_PREVIOUS_TIME, worker + GATE_TLS_LINUX_PREVIOUS_TIME, 8);
        memcpy(mine + GATE_TLS_LINUX_VIEW, worker + GATE_TLS_LINUX_VIEW, 4);
        memcpy(mine + GATE_TLS_LINUX_RNG, worker + GATE_TLS_LINUX_RNG, 8);
    }

    /* 4. Check IsSavingPossible(0) under MoveWorker's clock & view. */
    fs_possible_fn possible_fn =
            lx_join_possible_hook ? lx_join_possible_hook : (fs_possible_fn)(void *)LX(LX_FS_POSSIBLE_VA);
    int poss = possible_fn(0);
    lx_join_cap.possible = (unsigned)poss;
    if (poss != 1) {
        if (swapped) {
            memcpy(mine + GATE_TLS_LINUX_TIME, saved_time, 8);
            memcpy(mine + GATE_TLS_LINUX_PREVIOUS_TIME, saved_prev, 8);
            memcpy(mine + GATE_TLS_LINUX_VIEW, saved_view, 4);
            memcpy(mine + GATE_TLS_LINUX_RNG, saved_rng, 8);
        }
        *why_out = LX_JOIN_WHY_NOT_POSSIBLE;
        snprintf(detail, dcap, "is_saving_possible_%u", (unsigned)poss);
        return 0;
    }

    /* 5. Save and configure Linux GameClass::Save(0) globals (all restored immediately after). */
    unsigned char old_fmt = *LX(LX_FS_FORMATTER_JOB_VA);
    unsigned char old_wth = *LX(LX_FS_WRITER_THREAD_VA);
    unsigned char old_cmp = *LX(LX_FS_COMPRESS_VA);
    unsigned char old_ond = *LX(LX_FS_ONLINE_DONE_VA);
    unsigned char old_dir[32], old_file[32], old_title[32];
    memcpy(old_dir, LX(LX_FS_SAVE_DIR_VA), 32);
    memcpy(old_file, LX(LX_FS_FILE_NAME_VA), 32);
    memcpy(old_title, LX(LX_FS_SAVE_NAME_VA), 32);

    if (*LX(LX_FS_MODIFIED_WARN_VA)) {
        *LX(LX_FS_MODIFIED_WARN_VA) = 0;
        lx_join_cap.modified_cleared = 1;
    }
    *LX(LX_FS_FORMATTER_JOB_VA) = 0;
    *LX(LX_FS_WRITER_THREAD_VA) = 0;
    *LX(LX_FS_COMPRESS_VA) = 1;
    *LX(LX_FS_ONLINE_DONE_VA) = 1;

    /* Suppress sound playback and online HTTP upload during the join save. */
    unsigned char *client = fs_pointer(LX_FS_GAME_CLIENT_VA), *online = NULL,
                  *sound = fs_pointer(LX_FS_SOUND_VA), b = 0;
    int muted_online = 0, muted_sound = 0;
    if (client && read_local(client + 0x3e0, &online, 8) && online && fs_read8(online + 0x1851c, &b) && b &&
        fs_read8(online + 0x1851d, &b) && !b) {
        online[0x1851d] = 1;
        muted_online = 1;
    }
    if (sound && fs_read8(sound + 0x78, &b) && b) {
        sound[0x78] = 0;
        muted_sound = 1;
    }

    char title[32];
    int tn = snprintf(title, sizeof(title), "MP join %llu", (unsigned long long)tick);
    const char *save_title = (tn > 0 && tn <= 15) ? title : name;
    lx_join_sso_string(LX(LX_FS_SAVE_DIR_VA), LX_JOIN_FS_DIR);
    lx_join_sso_string(LX(LX_FS_FILE_NAME_VA), name);
    lx_join_sso_string(LX(LX_FS_SAVE_NAME_VA), save_title);

    /* 6. Run GameClass::Save(0) synchronously on this thread. */
    fs_save_fn save_fn = lx_join_save_hook ? lx_join_save_hook : (fs_save_fn)(void *)LX(LX_FS_SAVE_VA);
    unsigned char saved = save_fn(0);

    /* 7. Restore every modified global and TLS word unconditionally. */
    memcpy(LX(LX_FS_SAVE_DIR_VA), old_dir, 32);
    memcpy(LX(LX_FS_FILE_NAME_VA), old_file, 32);
    memcpy(LX(LX_FS_SAVE_NAME_VA), old_title, 32);
    *LX(LX_FS_FORMATTER_JOB_VA) = old_fmt;
    *LX(LX_FS_WRITER_THREAD_VA) = old_wth;
    *LX(LX_FS_COMPRESS_VA) = old_cmp;
    *LX(LX_FS_ONLINE_DONE_VA) = old_ond;
    if (muted_online) {
        online[0x1851d] = 0;
    }
    if (muted_sound) {
        sound[0x78] = 1;
    }
    if (swapped) {
        memcpy(mine + GATE_TLS_LINUX_TIME, saved_time, 8);
        memcpy(mine + GATE_TLS_LINUX_PREVIOUS_TIME, saved_prev, 8);
        memcpy(mine + GATE_TLS_LINUX_VIEW, saved_view, 4);
        memcpy(mine + GATE_TLS_LINUX_RNG, saved_rng, 8);
    }

    if (!saved) {
        *why_out = LX_JOIN_WHY_SAVE_FAILED;
        snprintf(detail, dcap, "save_returned_0");
        return 0;
    }

    /* 8. Verify and SHA-256 hash <folder>/mpjoin/<name>.xml.gz on disk. */
    char save_file[LX_JOIN_PATH_MAX + 64];
    int sn = snprintf(save_file, sizeof(save_file), "%s%s%s.xml.gz", folder, LX_JOIN_FS_SUBDIR, name);
    if (sn <= 0 || (size_t)sn >= sizeof(save_file)) {
        *why_out = LX_JOIN_WHY_FILE_MISSING;
        snprintf(detail, dcap, "save_path_long");
        return 0;
    }
    if (!lx_join_file_sha(save_file, sha_out, bytes_out)) {
        *why_out = LX_JOIN_WHY_FILE_MISSING;
        snprintf(detail, dcap, "save_file_missing");
        return 0;
    }
    return 1;
}

/* ---- Comparators ---- */

static int lx_join_id_cmp(const void *a, const void *b) {
    const lx_join_id_rec *x = (const lx_join_id_rec *)a, *y = (const lx_join_id_rec *)b;
    if (x->runtime != y->runtime) {
        return x->runtime < y->runtime ? -1 : 1;
    }
    return x->klass < y->klass ? -1 : (x->klass > y->klass ? 1 : 0);
}
static int lx_join_u64_cmp(const void *a, const void *b) {
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_health_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_health_rec *)a)->portable, y = ((const lx_join_health_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_pose_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_pose_rec *)a)->portable, y = ((const lx_join_pose_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_shield_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_shield_rec *)a)->portable, y = ((const lx_join_shield_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_nav_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_nav_rec *)a)->portable, y = ((const lx_join_nav_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static uint64_t lx_join_nav_key(uint64_t runtime) {
    unsigned klass = WORLD_KEY_NONE;
    return runtime ? world_identity_key(runtime, &klass) : 0;
}
static int lx_join_attn_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_attn_rec *)a)->portable, y = ((const lx_join_attn_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_dock_cmp(const void *a, const void *b) {
    uint64_t x = ((const lx_join_dock_rec *)a)->portable, y = ((const lx_join_dock_rec *)b)->portable;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static int lx_join_key_cmp(const void *a, const void *b) {
    const lx_join_key_rec *x = (const lx_join_key_rec *)a, *y = (const lx_join_key_rec *)b;
    if (x->table != y->table) {
        return x->table < y->table ? -1 : 1;
    }
    return x->key < y->key ? -1 : (x->key > y->key ? 1 : 0);
}

/* ---- Side-table capture on Native Linux ---- */

static int lx_join_capture_ids(lx_join_tables *t) {
    uint32_t cap = 0, saved_n = 0, created_n = 0;
    if (world_identities) {
        for (unsigned i = 0; i < WORLD_IDENTITY_CAPACITY; i++) {
            if (world_identities[i].runtime && world_identities[i].saved) {
                lx_join_id_rec r = {world_identities[i].runtime, world_identities[i].saved, 0u, 0u};
                if (!LX_JOIN_PUSH(t->ids, t->nids, cap, r)) {
                    return 0;
                }
                ++saved_n;
            }
        }
    }
    if (created_live) {
        AcquireSRWLockShared(&created_lock);
        int ok = 1;
        for (unsigned i = 0; i < created_live_count && ok; i++) {
            if (created_live[i].runtime && created_live[i].created) {
                lx_join_id_rec r = {created_live[i].runtime, created_live[i].created, 1u,
                                    created_live[i].captured ? 1u : 0u};
                if (!LX_JOIN_PUSH(t->ids, t->nids, cap, r)) {
                    ok = 0;
                } else {
                    ++created_n;
                }
            }
        }
        ReleaseSRWLockShared(&created_lock);
        if (!ok) {
            return 0;
        }
    }
    if (t->nids > 1u) {
        qsort(t->ids, t->nids, sizeof(*t->ids), lx_join_id_cmp);
        uint32_t out = 1u;
        for (uint32_t i = 1u; i < t->nids; i++) {
            if (t->ids[i].runtime != t->ids[out - 1u].runtime) {
                t->ids[out++] = t->ids[i];
            }
        }
        t->nids = out;
    }
    t->gate.identities = saved_n;
    t->gate.created_live = created_n;
    t->gate.created_generation = (uint64_t)__atomic_load_n(&world_created_generation, __ATOMIC_SEQ_CST);
    return 1;
}

static int lx_join_capture_gone(lx_join_tables *t) {
    if (!world_hash_items || !world_hash_count) {
        return 1;
    }
    void *map = lxc_map();
    if (!map) {
        return 1;
    }
    uint32_t cap = 0;
    const unsigned total = world_hash_count + world_hash_created_count;
    for (unsigned i = 0; i < total; i++) {
        const world_hash_item *item = world_hash_item_at(i);
        if (!item->saved || !item->runtime) {
            continue;
        }
        unsigned char *obj = lxc_find(map, item->runtime, 4);
        uint64_t rt = 0;
        if (!obj || !WREAD(obj + LXW_OBJ_RUNTIME, &rt, 8) || rt != item->runtime) {
            lx_join_gone_rec r = {item->saved};
            if (!LX_JOIN_PUSH(t->gone, t->ngone, cap, r)) {
                return 0;
            }
        }
    }
    if (t->ngone > 1u) {
        qsort(t->gone, t->ngone, sizeof(*t->gone), lx_join_u64_cmp);
        uint32_t out = 1u;
        for (uint32_t i = 1u; i < t->ngone; i++) {
            if (t->gone[i].portable != t->gone[out - 1u].portable) {
                t->gone[out++] = t->gone[i];
            }
        }
        t->ngone = out;
    }
    return 1;
}

static int lx_join_capture_keys_and_path(lx_join_tables *t) {
    /* PATH: always emit the 2 required PATH_MANAGER records (vector 0 and vector 1). */
    t->path = (lx_join_path_rec *)calloc(2u, sizeof(*t->path));
    if (!t->path) {
        return 0;
    }
    t->path[0].kind = LX_JOIN_PATH_KIND_MANAGER;
    t->path[0].vector = 0u;
    t->path[1].kind = LX_JOIN_PATH_KIND_MANAGER;
    t->path[1].vector = 1u;
    t->npath = 2u;

    /* KEYS: attention_all (1), nav_probe (2), nav_params (3). */
    uint32_t kcap = 0;
    if (attention_all_armed) {
        for (unsigned i = 0; i < ATTENTION_ALL_TABLE; i++) {
            if (attention_all_table[i]) {
                lx_join_key_rec r = {attention_all_table[i], LX_JOIN_KEYS_ATTENTION_ALL, 0u};
                if (!LX_JOIN_PUSH(t->keys, t->nkeys, kcap, r)) {
                    return 0;
                }
            }
        }
    }
    if (nav_probe_armed) {
        for (unsigned i = 0; i < NAV_PROBE_TABLE; i++) {
            if (nav_probe_table[i]) {
                lx_join_key_rec r = {nav_probe_table[i], LX_JOIN_KEYS_NAV_PROBE, 0u};
                if (!LX_JOIN_PUSH(t->keys, t->nkeys, kcap, r)) {
                    return 0;
                }
            }
        }
    }
    if (nav_params_armed) {
        for (unsigned i = 0; i < NAV_PROBE_TABLE; i++) {
            if (nav_params_table[i]) {
                lx_join_key_rec r = {nav_params_table[i], LX_JOIN_KEYS_NAV_PARAMS, 0u};
                if (!LX_JOIN_PUSH(t->keys, t->nkeys, kcap, r)) {
                    return 0;
                }
            }
        }
    }
    if (t->nkeys > 1u) {
        qsort(t->keys, t->nkeys, sizeof(*t->keys), lx_join_key_cmp);
        uint32_t out = 1u;
        for (uint32_t i = 1u; i < t->nkeys; i++) {
            if (t->keys[i].table != t->keys[out - 1u].table || t->keys[i].key != t->keys[out - 1u].key) {
                t->keys[out++] = t->keys[i];
            }
        }
        t->nkeys = out;
    }
    return 1;
}

static int lx_join_capture_world(lx_join_tables *t) {
    if (!lx_join_capture_keys_and_path(t)) {
        return 0;
    }
    if (!t->nids) {
        return 1;
    }
    void *map = lxc_map();
    if (!map) {
        return 1;
    }
    uint32_t hcap = 0, scap = 0, ncap = 0, pcap = 0, acap = 0, dcap = 0;
    const double now = stats.game;
    const int have_now = shield_canonical && isfinite(now);
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t runtime = t->ids[i].runtime;
        const uint64_t portable = t->ids[i].portable;
        if (!runtime || !portable) {
            continue;
        }
        unsigned char *obj = lxc_find(map, runtime, 4);
        if (!obj) {
            continue;
        }
        unsigned char head[LXW_OBJ_SPAN];
        uintptr_t vt = 0;
        uint64_t id = 0;
        if (!WREAD(obj, head, sizeof(head))) {
            continue;
        }
        memcpy(&vt, head, 8);
        memcpy(&id, head + LXW_OBJ_RUNTIME, 8);
        if (id != runtime) {
            continue;
        }
        const lxw_class *cls = lxw_class_of(vt);
        if (!cls || cls->family != LXW_FAMILY_NONE) {
            continue;
        }

        /* ATTN: live attention level (+ due time for U::Object descendants). */
        {
            lx_join_attn_rec ar;
            memset(&ar, 0, sizeof(ar));
            ar.portable = portable;
            memcpy(&ar.level, head + LXW_OBJ_ATTENTION, 4);
            if ((cls->flags & 4u) && WREAD(obj + LX_ATTENTION_DUE, &ar.due, 8)) {
                ar.flags = LX_JOIN_ATTN_DUE;
            }
            if (!LX_JOIN_PUSH(t->attn, t->nattn, acap, ar)) {
                return 0;
            }
        }

        /* HEALTH + SHIELD: Destructible objects (bit 0). */
        if (cls->flags & 1u) {
            uint64_t hull = 0;
            unsigned char *group = NULL;
            if (WREAD(obj + LXW_OBJ_HULL, &hull, 8) && WREAD(obj + LXW_OBJ_SHIELD, &group, 8)) {
                lx_join_health_rec hr;
                memset(&hr, 0, sizeof(hr));
                hr.portable = portable;
                hr.hull = hull;
                if (group) {
                    unsigned char sg[LXW_SG_SPAN];
                    uintptr_t src_vt = 0, begin = 0, end = 0;
                    unsigned char *src_grp = NULL, *mods = NULL;
                    uint64_t value = 0, changed = 0, maximum = 0, delay = 0;
                    uint32_t rate = 0, factor = 0, mvals[3] = {0x3f800000u, 0x3f800000u, 0x3f800000u};
                    if (WREAD(group, sg, sizeof(sg))) {
                        memcpy(&src_vt, sg + LXW_SG_SOURCE_VTABLE, 8);
                        memcpy(&src_grp, sg + LXW_SG_SOURCE_GROUP, 8);
                        memcpy(&begin, sg + LXW_SG_BEGIN, 8);
                        memcpy(&end, sg + LXW_SG_END, 8);
                        memcpy(&value, sg + LXW_SG_VALUE, 8);
                        memcpy(&changed, sg + LXW_SG_CHANGED, 8);
                        memcpy(&maximum, sg + LXW_SG_MAXIMUM, 8);
                        memcpy(&delay, sg + LXW_SG_DELAY, 8);
                        memcpy(&rate, sg + LXW_SG_RATE, 4);
                        memcpy(&factor, sg + LXW_SG_FACTOR, 4);
                        memcpy(&mods, sg + LXW_SG_MODIFIERS, 8);
                        if (src_vt == (uintptr_t)LX(LX_SHIELD_SOURCE_VTABLE) && src_grp == group &&
                            end >= begin && (end - begin) % 8 == 0 && (end - begin) / 8 <= 4096u &&
                            (!mods || WREAD(mods + LXW_MODIFIERS, mvals, 12))) {
                            uint32_t cnt = (uint32_t)((end - begin) / 8);
                            hr.flags |= LX_JOIN_HEALTH_SHIELD;
                            hr.count = cnt;
                            hr.maximum = maximum;
                            if (have_now) {
                                double dv, dc, dm, dd, full;
                                float fr, ff, fm[3];
                                memcpy(&dv, &value, 8);
                                memcpy(&dc, &changed, 8);
                                memcpy(&dm, &maximum, 8);
                                memcpy(&dd, &delay, 8);
                                memcpy(&fr, &rate, 4);
                                memcpy(&ff, &factor, 4);
                                memcpy(fm, mvals, 12);
                                if (shield_full_at(dv, dc, dm, dd, fr, ff, cnt, fm, now, &full)) {
                                    memcpy(&value, &full, 8);
                                    changed = 0;
                                    hr.flags |= LX_JOIN_HEALTH_FULL;
                                }
                            }
                            hr.value = value;
                            hr.changed = changed;
                            lx_join_shield_rec sr;
                            memset(&sr, 0, sizeof(sr));
                            sr.portable = portable;
                            sr.delay = delay;
                            sr.rate = rate;
                            sr.factor = factor;
                            memcpy(sr.mods, mvals, 12);
                            sr.flags = mods ? LX_JOIN_SHIELD_MODS_PRESENT : 0u;
                            if (!LX_JOIN_PUSH(t->shield, t->nshield, scap, sr)) {
                                return 0;
                            }
                        }
                    }
                }
                if (!LX_JOIN_PUSH(t->health, t->nhealth, hcap, hr)) {
                    return 0;
                }
            }
        }

        /* POSE + DOCK: Positional objects (bit 1) with a recognized movement controller. */
        if (cls->flags & 2u) {
            unsigned char *ctl = NULL;
            memcpy(&ctl, head + LXW_OBJ_CONTROLLER, 8);
            uintptr_t cvt = 0;
            if (ctl && WREAD(ctl, &cvt, 8)) {
                const lxw_class *ccls = lxw_class_of(cvt);
                if (ccls) {
                    unsigned char *complete = ctl + ccls->top;
                    if (ccls->family == LXW_FAMILY_NAV) {
                        world_nav_snapshot ns;
                        const char *nwhy = "nav";
                        if (lxw_nav_take((uintptr_t)obj, (uintptr_t)complete, runtime, &ns, &nwhy)) {
                            world_nav_resolve(&ns, lx_join_nav_key);
                            uint32_t cursor = 0;
                            memcpy(&cursor, ns.nav + 8, 4);
                            if (cursor <= 2u) {
                                lx_join_nav_rec nr;
                                memset(&nr, 0, sizeof(nr));
                                nr.portable = portable;
                                memcpy(&nr.refresh, ns.nav, 8);
                                memcpy(&nr.params_due, ns.nav + 12, 8);
                                nr.params_on = ns.nav[20];
                                nr.relation = cursor == 2u ? 2u : (cursor == ns.links.read ? 0u : 1u);
                                if (WREAD(ns.links.commands + 0x3e0u, &nr.probe_due, 8) &&
                                    WREAD(ns.links.commands + 0x3e8u, &nr.probe_on, 1)) {
                                    if (!nr.probe_on) {
                                        nr.probe_due = 0;
                                    }
                                    for (unsigned role = 0; role < 2u; role++) {
                                        const unsigned p = role ? ns.links.write : ns.links.read;
                                        const unsigned char *bank = ns.banks[p];
                                        lx_join_nav_bank *b = &nr.bank[role];
                                        uint64_t refs[2];
                                        memcpy(refs, bank + 0xb0, 16);
                                        for (unsigned v = 0; v < 6u; v++) {
                                            memcpy(b->xyz + 3u * v, bank + 16u * v, 12);
                                        }
                                        for (unsigned j = 0; j < 2u; j++) {
                                            b->ref[j] = ns.bank_saved[p][j];
                                            if (refs[j] && !b->ref[j]) {
                                                nr.flags |= (uint8_t)(1u << (3u * role + j));
                                            }
                                        }
                                        memcpy(&b->eta, bank + 0x150, 8);
                                        memcpy(&b->mode, bank + 0xcc, 4);
                                        b->arrived = bank[0x159];
                                        b->notified = bank[0x15a];
                                        b->layer = bank[0x15b];
                                        b->pending_state = ns.states[p];
                                        b->pending_ref = ns.saved[p];
                                        b->pending_count = ns.pending[p][1];
                                        if (ns.states[p] == WORLD_NAV_UNKNOWN) {
                                            nr.flags |= (uint8_t)(1u << (3u * role + 2u));
                                        }
                                    }
                                    if (!LX_JOIN_PUSH(t->nav, t->nnav, ncap, nr)) {
                                        return 0;
                                    }
                                }
                            }
                        }
                    } else if (ccls->family == LXW_FAMILY_DOCK || ccls->family == LXW_FAMILY_UNDOCK) {
                        int undock = (ccls->family == LXW_FAMILY_UNDOCK);
                        void *owner = NULL;
                        uint32_t vecs[14][4], anim = 0;
                        uint64_t tbits = 0;
                        double dtime = 0.0;
                        unsigned char opts[2] = {0, 0};
                        memset(vecs, 0, sizeof(vecs));
                        if (WREAD(complete + LXW_DOCK_OWNER, &owner, 8) && owner == (void *)obj &&
                            WREAD(complete + LXW_DOCK_POSES, vecs[0], 64) &&
                            WREAD(complete + LXW_DOCK_MORE, vecs[4], undock ? 64u : 128u) &&
                            (undock || WREAD(complete + LXW_DOCK_LAST, vecs[12], 32)) &&
                            WREAD(complete + LXW_DOCK_TIME, &tbits, 8) &&
                            WREAD(complete + (undock ? LXW_UNDOCK_ANIMATION : LXW_DOCK_ANIMATION), &anim, 4) &&
                            WREAD(complete + (undock ? LXW_UNDOCK_FLAG : LXW_DOCK_FLAGS), opts,
                                  undock ? 1u : 2u) &&
                            opts[0] <= 1u && opts[1] <= 1u) {
                            memcpy(&dtime, &tbits, 8);
                            int fin = isfinite(dtime);
                            unsigned vcnt = undock ? 8u : 14u;
                            for (unsigned vi = 0; vi < vcnt && fin; vi++) {
                                for (unsigned vj = 0; vj < 3u; vj++) {
                                    float fv;
                                    memcpy(&fv, &vecs[vi][vj], 4);
                                    if (!isfinite(fv)) {
                                        fin = 0;
                                        break;
                                    }
                                }
                            }
                            if (fin) {
                                lx_join_dock_rec dr;
                                memset(&dr, 0, sizeof(dr));
                                dr.portable = portable;
                                dr.kind = ccls->windows_rva;
                                dr.time = tbits;
                                dr.animation = anim;
                                dr.option[0] = opts[0];
                                dr.option[1] = undock ? 0u : opts[1];
                                for (unsigned vi = 0; vi < vcnt; vi++) {
                                    memcpy(dr.xyz + 3u * vi, vecs[vi], 12);
                                }
                                if (!LX_JOIN_PUSH(t->dock, t->ndock, dcap, dr)) {
                                    return 0;
                                }
                            }
                        }
                    } else {
                        uint32_t form = 0;
                        if (ccls->family == LXW_FAMILY_STATIC) {
                            form = 1u;
                        } else if (ccls->family == LXW_FAMILY_MOVEMENT) {
                            form = 2u;
                        } else if (ccls->windows_rva == 0x2c3f7c0u || ccls->windows_rva == 0x2c3f5f0u ||
                                   ccls->windows_rva == 0x2c3eb28u || ccls->windows_rva == 0x2c3ecf0u) {
                            form = 3u;
                        }
                        if (form) {
                            uint32_t words[16];
                            if (WREAD(complete + LXW_TRANSFORM, words, sizeof(words))) {
                                lx_join_pose_rec pr;
                                memset(&pr, 0, sizeof(pr));
                                pr.portable = portable;
                                pr.kind = ccls->windows_rva;
                                pr.form = form;
                                for (unsigned vi = 0; vi < 4u; vi++) {
                                    memcpy(pr.xyz + 3u * vi, words + 4u * vi, 12);
                                }
                                if (!LX_JOIN_PUSH(t->pose, t->npose, pcap, pr)) {
                                    return 0;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /* Sort & deduplicate every world table strictly ascending by portable ID. */
#define LX_JOIN_DEDUP_PORTABLE(arr, cnt, cmp)                         \
    do {                                                              \
        if ((cnt) > 1u) {                                             \
            qsort((arr), (cnt), sizeof(*(arr)), (cmp));               \
            uint32_t _o = 1u;                                         \
            for (uint32_t _i = 1u; _i < (cnt); _i++) {                \
                if ((arr)[_i].portable != (arr)[_o - 1u].portable) {  \
                    (arr)[_o++] = (arr)[_i];                          \
                }                                                     \
            }                                                         \
            (cnt) = _o;                                               \
        }                                                             \
    } while (0)
    LX_JOIN_DEDUP_PORTABLE(t->health, t->nhealth, lx_join_health_cmp);
    LX_JOIN_DEDUP_PORTABLE(t->pose, t->npose, lx_join_pose_cmp);
    LX_JOIN_DEDUP_PORTABLE(t->shield, t->nshield, lx_join_shield_cmp);
    LX_JOIN_DEDUP_PORTABLE(t->nav, t->nnav, lx_join_nav_cmp);
    LX_JOIN_DEDUP_PORTABLE(t->attn, t->nattn, lx_join_attn_cmp);
    LX_JOIN_DEDUP_PORTABLE(t->dock, t->ndock, lx_join_dock_cmp);
#undef LX_JOIN_DEDUP_PORTABLE
    return 1;
}

/* ---- v13 portable digest & X4MPJN01 v13 binary serializer ---- */

static void lx_join_portable_line(lockstep_sha256_ctx *c, const char *name, uint32_t count,
                                  const void *records, size_t bytes) {
    unsigned char sha[32];
    char hex[65], line[128];
    lockstep_sha256(records ? records : "", bytes, sha);
    hex32(sha, hex);
    int n = snprintf(line, sizeof(line), "%s|%u|%s\n", name, count, hex);
    if (n > 0 && (size_t)n < sizeof(line)) {
        lockstep_sha256_update(c, line, (size_t)n);
    }
}

/* Byte-for-byte twin of session/join/join/package_write.h join_portable() & native_gate_join.py portable_digest(). */
static void lx_join_portable(const lx_join_tables *t, unsigned char out[16]) {
    static const char empty_sha[] = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    lockstep_sha256_ctx c;
    lockstep_sha256_init(&c);
    /* CTX/WAKE/VEC/MD/FIXTURE are empty on Linux (0 lines). */
    lx_join_portable_line(&c, "HEALTH", t->nhealth, t->health, (size_t)t->nhealth * sizeof(*t->health));
    lx_join_portable_line(&c, "POSE", t->npose, t->pose, (size_t)t->npose * sizeof(*t->pose));
    lx_join_portable_line(&c, "SHIELD", t->nshield, t->shield, (size_t)t->nshield * sizeof(*t->shield));
    lx_join_portable_line(&c, "NAV", t->nnav, t->nav, (size_t)t->nnav * sizeof(*t->nav));
    lx_join_portable_line(&c, "ATTN", t->nattn, t->attn, (size_t)t->nattn * sizeof(*t->attn));
    lx_join_portable_line(&c, "KEYS", t->nkeys, t->keys, (size_t)t->nkeys * sizeof(*t->keys));
    lx_join_portable_line(&c, "PATH", t->npath, t->path, (size_t)t->npath * sizeof(*t->path));
    lx_join_portable_line(&c, "REGION", 0u, NULL, 0u);
    lx_join_portable_line(&c, "FLIGHT", 0u, NULL, 0u);
    lx_join_portable_line(&c, "SPLINE", 0u, NULL, 0u);
    lx_join_portable_line(&c, "AGENT", 0u, NULL, 0u);
    lx_join_portable_line(&c, "ROUTE", 0u, NULL, 0u);
    lx_join_portable_line(&c, "PARAM", 0u, NULL, 0u);
    lx_join_portable_line(&c, "DOCK", t->ndock, t->dock, (size_t)t->ndock * sizeof(*t->dock));
    lx_join_portable_line(&c, "STEER", 0u, NULL, 0u);
    lx_join_portable_line(&c, "STEERPT", 0u, NULL, 0u);
    lx_join_portable_line(&c, "SOLVER", 0u, NULL, 0u);
    {
        char line[160];
        int n = snprintf(line, sizeof(line), "GRAV|0|0|0|%s\n", empty_sha);
        if (n > 0 && (size_t)n < sizeof(line)) {
            lockstep_sha256_update(&c, line, (size_t)n);
        }
        n = snprintf(line, sizeof(line), "SPLM|0|0|0|%s\n", empty_sha);
        if (n > 0 && (size_t)n < sizeof(line)) {
            lockstep_sha256_update(&c, line, (size_t)n);
        }
    }
    lx_join_portable_line(&c, "GRAVN", 0u, NULL, 0u);
    lx_join_portable_line(&c, "GRAVP", 0u, NULL, 0u);
    lx_join_portable_line(&c, "GRAVQ", 0u, NULL, 0u);
    lx_join_portable_line(&c, "JOBE", 0u, NULL, 0u);

    unsigned char full[32];
    lockstep_sha256_final(&c, full);
    memcpy(out, full, 16);
}

static void lx_join_emit_section(lx_join_buf *b, uint32_t kind, uint32_t count, const void *payload,
                                 uint64_t bytes) {
    unsigned char head[48], sha[32];
    lockstep_sha256(payload ? payload : "", (size_t)bytes, sha);
    memcpy(head, &kind, 4);
    memcpy(head + 4, &count, 4);
    memcpy(head + 8, &bytes, 8);
    memcpy(head + 16, sha, 32);
    lx_join_put(b, head, 48);
    if (bytes) {
        lx_join_put(b, payload, (size_t)bytes);
    }
}

static int lx_join_package_build(lx_join_tables *t, lx_join_buf *b) {
    lx_join_portable(t, t->gate.portable);
    unsigned char header[96];
    uint32_t version = LX_JOIN_PKG_VERSION;
    uint32_t count = LX_JOIN_SECTIONS_V13;
    uint64_t zero = 0;
    memcpy(header, LX_JOIN_MAGIC, 8);
    memcpy(header + 8, &version, 4);
    memcpy(header + 12, &count, 4);
    memcpy(header + 16, &t->gate.tick, 8);
    memcpy(header + 24, &t->gate.game, 8);
    memcpy(header + 32, &t->gate.real, 8);
    memcpy(header + 40, t->save_sha, 32);
    memcpy(header + 72, &t->save_bytes, 8);
    memcpy(header + 80, &t->gate.slot, 4);
    memcpy(header + 84, &t->flags, 4);
    memcpy(header + 88, &zero, 8);
    lx_join_put(b, header, 96);

    for (uint32_t kind = 1u; kind <= LX_JOIN_SECTIONS_V13; kind++) {
        switch (kind) {
            case LX_JOIN_SEC_GATE:
                lx_join_emit_section(b, kind, 1u, &t->gate, sizeof(t->gate));
                break;
            case LX_JOIN_SEC_IDS:
                lx_join_emit_section(b, kind, t->nids, t->ids, (uint64_t)t->nids * sizeof(*t->ids));
                break;
            case LX_JOIN_SEC_MODULES:
                lx_join_emit_section(b, kind, t->nmodules, t->modules, (uint64_t)t->modules_len);
                break;
            case LX_JOIN_SEC_LUA:
                lx_join_emit_section(b, kind, t->nlua, t->lua, (uint64_t)t->lua_len);
                break;
            case LX_JOIN_SEC_HEALTH:
                lx_join_emit_section(b, kind, t->nhealth, t->health,
                                     (uint64_t)t->nhealth * sizeof(*t->health));
                break;
            case LX_JOIN_SEC_POSE:
                lx_join_emit_section(b, kind, t->npose, t->pose, (uint64_t)t->npose * sizeof(*t->pose));
                break;
            case LX_JOIN_SEC_SHIELD:
                lx_join_emit_section(b, kind, t->nshield, t->shield,
                                     (uint64_t)t->nshield * sizeof(*t->shield));
                break;
            case LX_JOIN_SEC_NAV:
                lx_join_emit_section(b, kind, t->nnav, t->nav, (uint64_t)t->nnav * sizeof(*t->nav));
                break;
            case LX_JOIN_SEC_ATTN:
                lx_join_emit_section(b, kind, t->nattn, t->attn, (uint64_t)t->nattn * sizeof(*t->attn));
                break;
            case LX_JOIN_SEC_KEYS:
                lx_join_emit_section(b, kind, t->nkeys, t->keys, (uint64_t)t->nkeys * sizeof(*t->keys));
                break;
            case LX_JOIN_SEC_PATH:
                lx_join_emit_section(b, kind, t->npath, t->path, (uint64_t)t->npath * sizeof(*t->path));
                break;
            case LX_JOIN_SEC_DOCK:
                lx_join_emit_section(b, kind, t->ndock, t->dock, (uint64_t)t->ndock * sizeof(*t->dock));
                break;
            case LX_JOIN_SEC_GONE:
                lx_join_emit_section(b, kind, t->ngone, t->gone, (uint64_t)t->ngone * sizeof(*t->gone));
                break;
            default:
                lx_join_emit_section(b, kind, 0u, NULL, 0u);
                break;
        }
    }

    if (!b->failed) {
        unsigned char sha[32];
        lockstep_sha256(b->data, b->size, sha);
        lx_join_put(b, sha, 32);
    }
    return !b->failed;
}

/* ---- X4MPJN01 v13 package loader (verifies SHA-256, header, trailer, all section SHAs, GATE & LUA) ---- */

static int lx_join_load_package(const char *path, const char *want_sha, int mode) {
    if (!path || !path[0] || !want_sha || !valid_hex(want_sha, 64)) {
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "arguments");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) {
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "open_read");
        lx_join_rx.why = LX_JOIN_WHY_FILE_MISSING;
        return 0;
    }
    struct stat st;
    if (fstat(fd, &st) != 0 || st.st_size < 96 + 32 || st.st_size > (off_t)(512u << 20)) {
        close(fd);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "size");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }
    size_t sz = (size_t)st.st_size;
    unsigned char *buf = (unsigned char *)malloc(sz);
    if (!buf) {
        close(fd);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "oom");
        lx_join_rx.why = LX_JOIN_WHY_CAPTURE;
        return 0;
    }
    size_t at = 0;
    int r_ok = 1;
    while (r_ok && at < sz) {
        ssize_t n = read(fd, buf + at, sz - at);
        if (n < 0 && errno == EINTR) {
            continue;
        }
        if (n <= 0) {
            r_ok = 0;
            break;
        }
        at += (size_t)n;
    }
    close(fd);
    if (!r_ok) {
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "read_io");
        lx_join_rx.why = LX_JOIN_WHY_FILE_MISSING;
        return 0;
    }

    /* Whole-file SHA-256 check against want_sha. */
    unsigned char raw[32];
    char hex[65];
    lockstep_sha256(buf, sz, raw);
    hex32(raw, hex);
    if (strcmp(hex, want_sha) != 0) {
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "sha_mismatch");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }

    /* Trailer SHA-256 check over bytes [0 .. sz - 32). */
    unsigned char trailer[32];
    lockstep_sha256(buf, sz - 32u, trailer);
    if (memcmp(trailer, buf + sz - 32u, 32u) != 0) {
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "trailer_sha");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }

    /* Header decode. */
    uint32_t ver = 0, sec_count = 0, slot = 0, flags = 0;
    uint64_t tick = 0, game = 0, real = 0, save_bytes = 0, reserved = 0;
    unsigned char save_sha[32];
    memcpy(&ver, buf + 8, 4);
    memcpy(&sec_count, buf + 12, 4);
    memcpy(&tick, buf + 16, 8);
    memcpy(&game, buf + 24, 8);
    memcpy(&real, buf + 32, 8);
    memcpy(save_sha, buf + 40, 32);
    memcpy(&save_bytes, buf + 72, 8);
    memcpy(&slot, buf + 80, 4);
    memcpy(&flags, buf + 84, 4);
    memcpy(&reserved, buf + 88, 8);
    if (memcmp(buf, LX_JOIN_MAGIC, 8) != 0 || ver < 1u || ver > LX_JOIN_PKG_VERSION || reserved != 0 ||
        sec_count == 0 || sec_count > 104u) {
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "package_magic");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }
    if (mode == LX_JOIN_STRICT && (flags & 1u)) {
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "diagnostic_package");
        lx_join_rx.why = LX_JOIN_WHY_UNSUPPORTED;
        return 0;
    }

    /* Walk and verify every section header + payload SHA-256. */
    size_t pos = 96u, end = sz - 32u;
    int have_gate = 0;
    lx_join_gate_rec gate;
    memset(&gate, 0, sizeof(gate));
    char *lua_copy = NULL;
    size_t lua_len = 0;
    unsigned char seen[105];
    memset(seen, 0, sizeof(seen));
    for (uint32_t i = 0; i < sec_count; i++) {
        if (end - pos < 48u) {
            free(lua_copy);
            free(buf);
            snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "section_truncated");
            lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
            return 0;
        }
        uint32_t kind = 0, recs = 0;
        uint64_t bytes = 0;
        unsigned char want_sec[32], got_sec[32];
        memcpy(&kind, buf + pos, 4);
        memcpy(&recs, buf + pos + 4, 4);
        memcpy(&bytes, buf + pos + 8, 8);
        memcpy(want_sec, buf + pos + 16, 32);
        pos += 48u;
        if (kind == 0 || kind > 104u || seen[kind] || bytes > (uint64_t)(end - pos)) {
            free(lua_copy);
            free(buf);
            snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "section_head");
            lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
            return 0;
        }
        seen[kind] = 1;
        lockstep_sha256(buf + pos, (size_t)bytes, got_sec);
        if (memcmp(got_sec, want_sec, 32u) != 0) {
            free(lua_copy);
            free(buf);
            snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "section_sha");
            lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
            return 0;
        }
        if (kind == LX_JOIN_SEC_GATE) {
            if (recs != 1u || bytes != sizeof(gate)) {
                free(lua_copy);
                free(buf);
                snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "gate_shape");
                lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
                return 0;
            }
            memcpy(&gate, buf + pos, sizeof(gate));
            have_gate = 1;
        } else if (kind == LX_JOIN_SEC_LUA && bytes > 0) {
            if (bytes > LX_JOIN_TEXT_MAX) {
                free(lua_copy);
                free(buf);
                snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "lua_size");
                lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
                return 0;
            }
            lua_copy = (char *)malloc((size_t)bytes + 1u);
            if (!lua_copy) {
                free(buf);
                snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "oom");
                lx_join_rx.why = LX_JOIN_WHY_CAPTURE;
                return 0;
            }
            memcpy(lua_copy, buf + pos, (size_t)bytes);
            lua_copy[bytes] = 0;
            lua_len = (size_t)bytes;
        }
        pos += (size_t)bytes;
    }
    if (pos != end || !have_gate || gate.tick != tick || gate.game != game || gate.real != real ||
        gate.slot != slot) {
        free(lua_copy);
        free(buf);
        snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "gate_header");
        lx_join_rx.why = LX_JOIN_WHY_MISMATCH;
        return 0;
    }

    free(lx_join_rx.lua_text);
    memset(&lx_join_rx, 0, sizeof(lx_join_rx));
    lx_join_rx.loaded = 1;
    lx_join_rx.based = 1;
    lx_join_rx.mode = mode;
    lx_join_rx.version = ver;
    lx_join_rx.base_tick = tick;
    lx_join_rx.slot_k = slot;
    lx_join_rx.save_bytes = save_bytes;
    memcpy(lx_join_rx.save_sha, save_sha, 32);
    snprintf(lx_join_rx.package_path, sizeof(lx_join_rx.package_path), "%s", path);
    memcpy(lx_join_rx.package_sha, want_sha, 65);
    lx_join_rx.lua_text = lua_copy;
    lx_join_rx.lua_len = lua_len;
    lx_join_rx.why = LX_JOIN_WHY_NONE;
    snprintf(lx_join_rx.last_why, sizeof(lx_join_rx.last_why), "-");
    free(buf);
    return 1;
}

/* ---- Step boundary hook: non-blocking COW fork() save + atomic X4MPJN01 v13 package ---- */

static void lx_join_finalize_package(lx_join_tables *t) {
    uint64_t tw0 = lx_join_now_us();
    lx_join_buf out = {0};
    if (!lx_join_package_build(t, &out)) {
        free(out.data);
        lx_join_tables_free(t);
        lx_join_fail_cap(LX_JOIN_WHY_PACKAGE_WRITE, "build");
        return;
    }
    memcpy(lx_join_cap.portable, t->gate.portable, 16);
    lx_join_tables_free(t);

    char pkg_path[LX_JOIN_PATH_MAX + 64];
    int pn = snprintf(pkg_path, sizeof(pkg_path), "%s%s%s.x4join", lx_join_cap.folder, LX_JOIN_FS_SUBDIR,
                      lx_join_cap.name);
    if (pn <= 0 || (size_t)pn >= sizeof(pkg_path) || !lx_join_file_write_atomic(pkg_path, out.data, out.size)) {
        free(out.data);
        lx_join_fail_cap(LX_JOIN_WHY_PACKAGE_WRITE, "write_atomic");
        return;
    }
    lockstep_sha256(out.data, out.size, lx_join_cap.package_sha);
    lx_join_cap.package_bytes = (uint64_t)out.size;
    free(out.data);

    uint64_t tw1 = lx_join_now_us();
    lx_join_cap.write_us = tw1 - tw0;
    lx_join_cap.phase_us[6] = lx_join_cap.write_us;
    lx_join_cap.state = LX_JOIN_DONE;
    lx_join_cap.why = LX_JOIN_WHY_NONE;
    snprintf(lx_join_cap.detail, sizeof(lx_join_cap.detail), "ok");
}

static void lx_join_poll_fork(void) {
    if (lx_join_cap.state != LX_JOIN_WRITING || !lx_join_cap.fork_active) {
        return;
    }
    if (fs.state == FS_RUNNING) {
        fs_poll();
    }
    if (fs.state == FS_RUNNING) {
        return;
    }
    lx_join_cap.fork_active = 0;
    snprintf(lx_join_cap.fork_reason, sizeof(lx_join_cap.fork_reason), "%s", fs.reason[0] ? fs.reason : "-");
    if (fs.state == FS_DONE && fs.have_result && fs.result.bytes > 0) {
        memcpy(lx_join_cap.pending.save_sha, fs.result.sha, 32);
        lx_join_cap.pending.save_bytes = fs.result.bytes;
        lx_join_cap.save_us = fs.result.save_us;
        lx_join_cap.phase_us[0] = fs.result.save_us;
        lx_join_cap.pending.gate.save_us = fs.result.save_us;
        memcpy(lx_join_cap.save_sha, fs.result.sha, 32);
        lx_join_cap.save_bytes = fs.result.bytes;
        lx_join_cap.possible = fs.result.possible >= 0 ? (unsigned)fs.result.possible : 0u;
        lx_join_finalize_package(&lx_join_cap.pending);
    } else {
        lx_join_tables_free(&lx_join_cap.pending);
        unsigned why = !strcmp(fs.reason, "not_possible")                          ? LX_JOIN_WHY_NOT_POSSIBLE
                       : !strcmp(fs.reason, "no_file")                             ? LX_JOIN_WHY_FILE_MISSING
                       : (!strcmp(fs.reason, "watchdog") || !strcmp(fs.reason, "killed")) ? LX_JOIN_WHY_TIMEOUT
                                                                                          : LX_JOIN_WHY_SAVE_FAILED;
        lx_join_fail_cap(why, fs.reason[0] ? fs.reason : "fork_save_failed");
    }
}

static void lx_join_boundary(uint64_t completed) {
    if (lx_join_cap.state == LX_JOIN_WRITING) {
        lx_join_poll_fork();
        return;
    }
    if (lx_join_cap.state != LX_JOIN_ARMED) {
        return;
    }
    if (completed < lx_join_cap.tick) {
        return;
    }
    if (completed > lx_join_cap.tick) {
        lx_join_fail_cap(LX_JOIN_WHY_NOT_ARMED, "tick_passed");
        return;
    }

    uint64_t t0 = lx_join_now_us();
    lx_join_tables t;
    memset(&t, 0, sizeof(t));
    t.version = LX_JOIN_PKG_VERSION;
    t.gate.tick = completed;
    t.gate.game = lx_join_bits(stats.game);
    t.gate.real = lx_join_bits(stats.real);
    t.gate.wire_version = wire_version;
    t.gate.clients = wire_clients;
    t.gate.lookahead = wire_lookahead;
    t.gate.tick_hz = gate_tick_hz;
    t.gate.slot = stats.slot;
    t.gate.rid_next = rid_mode ? rid_next_id : 0;
    if (valid_hex(digest, 64)) {
        memcpy(t.gate.digest, digest, 64);
    } else {
        memset(t.gate.digest, '0', 64);
    }

    unsigned unsupported = lx_join_audit(&t);
    if (unsupported && lx_join_cap.mode == LX_JOIN_STRICT) {
        lx_join_tables_free(&t);
        lx_join_fail_cap(LX_JOIN_WHY_UNSUPPORTED, "strict");
        return;
    }
    if (unsupported) {
        t.flags |= 1u;
    }

    /* Copy Lua provider state captured at tick T (if any). */
    if (lx_join_cap.lua_tick == completed && lx_join_cap.lua_text && lx_join_cap.lua_len) {
        t.lua = (char *)malloc(lx_join_cap.lua_len);
        if (!t.lua) {
            lx_join_tables_free(&t);
            lx_join_fail_cap(LX_JOIN_WHY_CAPTURE, "memory");
            return;
        }
        memcpy(t.lua, lx_join_cap.lua_text, lx_join_cap.lua_len);
        t.lua_len = lx_join_cap.lua_len;
        t.nlua = lx_join_cap.lua_lines;
    }

    /* Phase 1..5: capture IDS, GONE, and live world side-tables at quiet boundary T. */
    uint64_t tc1 = lx_join_now_us();
    lx_join_cap.phase_us[1] = 0; /* AI/MD tables (not yet captured on Linux) */
    if (!lx_join_capture_ids(&t)) {
        lx_join_tables_free(&t);
        lx_join_fail_cap(LX_JOIN_WHY_CAPTURE, "ids");
        return;
    }
    uint64_t tc2 = lx_join_now_us();
    lx_join_cap.phase_us[2] = tc2 - tc1;
    if (!lx_join_capture_gone(&t)) {
        lx_join_tables_free(&t);
        lx_join_fail_cap(LX_JOIN_WHY_CAPTURE, "gone");
        return;
    }
    uint64_t tc3 = lx_join_now_us();
    lx_join_cap.phase_us[3] = tc3 - tc2;
    lx_join_cap.phase_us[4] = 0; /* fixture */
    if (!lx_join_capture_world(&t)) {
        lx_join_tables_free(&t);
        lx_join_fail_cap(LX_JOIN_WHY_CAPTURE, "world");
        return;
    }
    uint64_t tc4 = lx_join_now_us();
    lx_join_cap.phase_us[5] = tc4 - tc3;
    lx_join_cap.capture_us = tc4 - t0;
    t.gate.capture_us = lx_join_cap.capture_us;

    lx_join_cap.cap_ids = t.nids;
    lx_join_cap.cap_health = t.nhealth;
    lx_join_cap.cap_pose = t.npose;
    lx_join_cap.cap_shield = t.nshield;
    lx_join_cap.cap_nav = t.nnav;
    lx_join_cap.cap_attn = t.nattn;
    lx_join_cap.cap_keys = t.nkeys;
    lx_join_cap.cap_path = t.npath;
    lx_join_cap.cap_dock = t.ndock;
    lx_join_cap.cap_gone = t.ngone;

    /* Ensure <folder>/mpjoin exists before attempting non-blocking COW fork() save. */
    char dir_path[LX_JOIN_PATH_MAX + 32];
    int dn = snprintf(dir_path, sizeof(dir_path), "%s/mpjoin", lx_join_cap.folder);
    if (dn > 0 && (size_t)dn < sizeof(dir_path)) {
        (void)mkdir(dir_path, 0755);
    }

    /* Phase 0 (preferred): non-blocking COW fork() save via gate_fork_save.h so live simulation keeps running. */
    const char *sync_env = getenv("X4MP_JOIN_SYNC_SAVE");
    int want_fork = lx_join_fork_test_mode > 0 ||
                    (lx_join_fork_test_mode == 0 && !lx_join_save_hook &&
                     !(sync_env && !strcmp(sync_env, "1")));
    if (want_fork) {
        unsigned char *worker_tls =
                lx_join_cap.mw_tls ? lx_join_cap.mw_tls : __atomic_load_n(&ui_tls, __ATOMIC_SEQ_CST);
        if (fs_start_immediate(completed, lx_join_cap.name, lx_join_cap.folder, lx_join_cap.worker_tid,
                               worker_tls, 50u, 600u, 1)) {
            lx_join_cap.pending = t;
            lx_join_cap.fork_active = 1;
            lx_join_cap.fork_used = 1;
            lx_join_cap.fork_us = fs.fork_us;
            snprintf(lx_join_cap.fork_reason, sizeof(lx_join_cap.fork_reason), "running");
            lx_join_cap.state = LX_JOIN_WRITING;
            snprintf(lx_join_cap.detail, sizeof(lx_join_cap.detail), "fork_writing");
            return;
        }
        lx_join_cap.fork_fallback = 1;
        snprintf(lx_join_cap.fork_reason, sizeof(lx_join_cap.fork_reason), "%s",
                 fs.reason[0] ? fs.reason : "refused");
        if (fs.state == FS_FAILED) {
            fs.state = FS_OFF;
        }
    }

    /* Fallback / synchronous save path: run GameClass::Save(0) inline -> <folder>/mpjoin/j<T>.xml.gz. */
    uint64_t ts0 = lx_join_now_us();
    unsigned save_why = LX_JOIN_WHY_SAVE_FAILED;
    char save_detail[128] = "-";
    if (!lx_join_engine_save(completed, lx_join_cap.folder, lx_join_cap.name, t.save_sha, &t.save_bytes,
                             &save_why, save_detail, sizeof(save_detail))) {
        lx_join_tables_free(&t);
        lx_join_fail_cap(save_why, save_detail);
        return;
    }
    uint64_t ts1 = lx_join_now_us();
    lx_join_cap.save_us = ts1 - ts0;
    lx_join_cap.phase_us[0] = lx_join_cap.save_us;
    t.gate.save_us = lx_join_cap.save_us;
    memcpy(lx_join_cap.save_sha, t.save_sha, 32);
    lx_join_cap.save_bytes = t.save_bytes;

    /* Phase 6: serialize X4MPJN01 v13, atomically write <folder>/mpjoin/j<T>.x4join, and SHA-256 hash. */
    lx_join_finalize_package(&t);
}

static int lx_join_admit(void) {
    if (!lx_join_rx.loaded) {
        return 1;
    }
    lx_join_rx.admitted = 1;
    return 1;
}

static void lx_join_restore(void) {
    if (lx_join_cap.state == LX_JOIN_WRITING) {
        lx_join_poll_fork();
    }
    lx_pjoin.parked = 0;
    lx_pjoin.park_tick = 0;
}

/* ---- Lua surface: hot-join session handover (join_arm/result/load/handover/base/lua/lua_state/status) ---- */

static int lua_join_arm(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), slot = p_lua_tonumber(L, 2), mask = p_lua_tonumber(L, 3),
           mode = p_lua_tonumber(L, 5);
    const char *folder = p_lua_tolstring(L, 4, NULL);
    int ok = 0;
    if (accept_ui() && stats.active && (!boot_mode || boot_phase >= 3) && isfinite(tick) &&
        floor(tick) == tick && tick > 0.0 && tick <= 4294967295.0 && (uint64_t)tick >= stats.issued + 2u &&
        isfinite(slot) && floor(slot) == slot && slot >= 1.0 && slot <= 8.0 &&
        (!wire_clients || (unsigned)slot <= wire_clients) &&
        (!stats.slot || (unsigned)slot != stats.slot) && isfinite(mask) && floor(mask) == mask &&
        mask >= 1.0 && mask <= 255.0 &&
        (!stats.slot || (((unsigned)mask >> (stats.slot - 1u)) & 1u)) && folder && folder[0] &&
        strlen(folder) < sizeof(lx_join_cap.folder) && (!isfinite(mode) || mode == 0.0 || mode == 1.0) &&
        lx_join_cap.state != LX_JOIN_ARMED && lx_join_cap.state != LX_JOIN_WRITING) {
        lx_join_tables_free(&lx_join_cap.pending);
        free(lx_join_cap.lua_text);
        memset(&lx_join_cap, 0, sizeof(lx_join_cap));
        lx_join_cap.state = LX_JOIN_ARMED;
        lx_join_cap.tick = (uint64_t)tick;
        lx_join_cap.slot_k = (unsigned)slot;
        lx_join_cap.mask = (unsigned)mask;
        lx_join_cap.mode = isfinite(mode) ? (int)mode : 0;
        lx_join_cap.worker_tid = (pid_t)syscall(SYS_gettid);
        lx_join_cap.mw_tls = gate_tls_self();
        snprintf(lx_join_cap.fork_reason, sizeof(lx_join_cap.fork_reason), "-");
        snprintf(lx_join_cap.name, sizeof(lx_join_cap.name), "j%llu", (unsigned long long)lx_join_cap.tick);
        snprintf(lx_join_cap.folder, sizeof(lx_join_cap.folder), "%s", folder);
        size_t fl = strlen(lx_join_cap.folder);
        while (fl > 1u && (lx_join_cap.folder[fl - 1u] == '/' || lx_join_cap.folder[fl - 1u] == '\\')) {
            lx_join_cap.folder[--fl] = 0;
        }
        snprintf(lx_join_cap.detail, sizeof(lx_join_cap.detail), "-");
        ok = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_join_result(lua_State *L) {
    static const char *const states[] = {"idle", "armed", "done", "failed", "writing"};
    char out[640], pkg[65], port[33];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_join_poll_fork();
    hex32(lx_join_cap.package_sha, pkg);
    for (int i = 0; i < 16; i++) {
        snprintf(port + 2 * i, 3, "%02x", lx_join_cap.portable[i]);
    }
    int n = snprintf(out, sizeof(out), "%s|%llu|%u|%llu|%s|%s|%u|%s", states[lx_join_cap.state],
                     (unsigned long long)lx_join_cap.tick, lx_join_cap.slot_k,
                     (unsigned long long)lx_join_cap.package_bytes, pkg, port, lx_join_cap.why,
                     lx_join_cap.detail[0] ? lx_join_cap.detail : "-");
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_join_load(lua_State *L) {
    const char *path = p_lua_tolstring(L, 1, NULL), *sha = p_lua_tolstring(L, 2, NULL);
    double mode = p_lua_tonumber(L, 3);
    int ok = accept_ui() && (!isfinite(mode) || mode == 0.0 || mode == 1.0) &&
             lx_join_load_package(path, sha, isfinite(mode) ? (int)mode : 0);
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_join_handover(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_join_rx.loaded && isfinite(tick) && floor(tick) == tick && tick > 0.0 &&
             (uint64_t)tick > lx_join_rx.base_tick;
    if (ok) {
        lx_join_rx.handover_tick = (uint64_t)tick;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_join_base(lua_State *L) {
    if (accept_ui() && lx_join_rx.based) {
        p_lua_pushnumber(L, (double)lx_join_rx.base_tick);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lx_join_lua_put(uint64_t tick, const char *text, size_t len) {
    if (!text || len > LX_JOIN_LUA_MAX) {
        return 0;
    }
    uint32_t lines = 0;
    size_t line_len = 0;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)text[i];
        if (c == '\n') {
            if (line_len == 0) {
                return 0; /* empty line invalid per native_gate_join.py TEXT_SECTIONS */
            }
            ++lines;
            line_len = 0;
        } else if (c >= 32u && c <= 126u) {
            ++line_len;
        } else {
            return 0;
        }
    }
    int need_nl = (len > 0 && text[len - 1u] != '\n');
    if (need_nl) {
        ++lines;
    }
    size_t out_len = len + (need_nl ? 1u : 0u);
    if (out_len > LX_JOIN_LUA_MAX) {
        return 0;
    }
    char *copy = NULL;
    if (out_len > 0) {
        copy = (char *)malloc(out_len + 1u);
        if (!copy) {
            return 0;
        }
        memcpy(copy, text, len);
        if (need_nl) {
            copy[len] = '\n';
        }
        copy[out_len] = 0;
    }
    free(lx_join_cap.lua_text);
    lx_join_cap.lua_text = copy;
    lx_join_cap.lua_len = out_len;
    lx_join_cap.lua_lines = lines;
    lx_join_cap.lua_tick = tick;
    return 1;
}

static int lua_join_lua(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    int ok = accept_ui() && isfinite(tick) && floor(tick) == tick && tick > 0.0 &&
             lx_join_lua_put((uint64_t)tick, text, len);
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_join_lua_state(lua_State *L) {
    if (accept_ui() && lx_join_rx.loaded) {
        p_lua_pushlstring(L, lx_join_rx.lua_text ? lx_join_rx.lua_text : "", lx_join_rx.lua_len);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_join_status(lua_State *L) {
    static const char *const states[] = {"idle", "armed", "done", "failed", "writing"};
    char out[1024], pkg[65], port[33], rx_save[65];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_join_poll_fork();
    hex32(lx_join_cap.package_sha, pkg);
    for (int i = 0; i < 16; i++) {
        snprintf(port + 2 * i, 3, "%02x", lx_join_cap.portable[i]);
    }
    hex32(lx_join_rx.save_sha, rx_save);
    int n = snprintf(
            out, sizeof(out),
            "state=%s tick=%llu k=%u mask=%u why=%u detail=%s save_bytes=%llu package_bytes=%llu"
            " save_us=%llu save_level=0:0:0 capture_us=%llu"
            " cap_ms=%llu/%llu/%llu/%llu/%llu/%llu/%llu write_ms=%llu gzip_ms=0 raw_del=0/0"
            " cap_world=%u/%u/%u/%u/%u/%u/%u/%u/%u"
            " package=%s portable=%s modified_cleared=%u possible=%u"
            " joiner=%d mode=%d based=%d admitted=%d base=%llu handover=%llu"
            " rx_tick=%llu rx_version=%u rx_save_sha=%s rx_why=%u rx_detail=%s pord_s=-"
            " cap_nav=%u fork=%d/%d fork_us=%llu fork_why=%s",
            states[lx_join_cap.state], (unsigned long long)lx_join_cap.tick, lx_join_cap.slot_k,
            lx_join_cap.mask, lx_join_cap.why, lx_join_cap.detail[0] ? lx_join_cap.detail : "-",
            (unsigned long long)lx_join_cap.save_bytes, (unsigned long long)lx_join_cap.package_bytes,
            (unsigned long long)lx_join_cap.save_us, (unsigned long long)lx_join_cap.capture_us,
            (unsigned long long)(lx_join_cap.phase_us[0] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[1] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[2] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[3] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[4] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[5] / 1000ULL),
            (unsigned long long)(lx_join_cap.phase_us[6] / 1000ULL),
            (unsigned long long)(lx_join_cap.write_us / 1000ULL), lx_join_cap.cap_ids, lx_join_cap.cap_health,
            lx_join_cap.cap_pose, lx_join_cap.cap_shield, lx_join_cap.cap_attn, lx_join_cap.cap_keys,
            lx_join_cap.cap_path, lx_join_cap.cap_dock, lx_join_cap.cap_gone, pkg, port,
            lx_join_cap.modified_cleared, lx_join_cap.possible, lx_join_rx.loaded, lx_join_rx.mode,
            lx_join_rx.based, lx_join_rx.admitted, (unsigned long long)lx_join_rx.base_tick,
            (unsigned long long)lx_join_rx.handover_tick, (unsigned long long)lx_join_rx.base_tick,
            lx_join_rx.version, lx_join_rx.loaded ? rx_save : "-", lx_join_rx.why,
            lx_join_rx.last_why[0] ? lx_join_rx.last_why : "-", lx_join_cap.cap_nav, lx_join_cap.fork_used,
            lx_join_cap.fork_fallback, (unsigned long long)lx_join_cap.fork_us,
            lx_join_cap.fork_reason[0] ? lx_join_cap.fork_reason : "-");
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}
