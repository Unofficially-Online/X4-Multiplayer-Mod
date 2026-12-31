/* Join part: the package's hashes, shapes and order checked. Included by session/join/join.h only. */

/* ---- Reading the package: hashes, sections, shapes, order ---- */

#ifndef X4MP_RUST_JOIN /* the package's read; Rust: src/native/rust/engine/session/join/join */
static void *join_copy(const unsigned char *p, uint64_t bytes) {
    void *q = malloc(bytes ? (size_t)bytes : 1);
    if (q && bytes) {
        memcpy(q, p, (size_t)bytes);
    }
    return q;
}
/* One hex digit's value, 16 for anything else. */
static unsigned join_text_digit(char c) {
    return c >= '0' && c <= '9' ? (unsigned)(c - '0') : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a') + 10u : 16u;
}
/* The records of the text part's line `name` (join_text_put), taken out of the text: the probe's Lua, which gets that text,
 * knows no such provider. 1: taken, or there is no such line; 0: twice there, empty, or no whole records. */
static int join_text_take(join_tables *t, const char *name, size_t record, void **out, uint32_t *count) {
    const size_t klen = strlen(name);
    for (size_t at = 0; at < t->lua_len;) {
        size_t end = at;
        while (end < t->lua_len && t->lua[end] != '\n') {
            ++end;
        }
        if (end - at <= klen || t->lua[at + klen] != '=' || memcmp(t->lua + at, name, klen)) {
            at = end + 1u;
            continue;
        }
        const char *hex = t->lua + at + klen + 1u;
        const size_t digits = end - at - klen - 1u, n = digits / 2u / record;
        if (*out || !n || digits != n * record * 2u || n > JOIN_MAX_RECORDS) {
            return 0;
        }
        unsigned char *data = malloc(n * record);
        if (!data) {
            return 0;
        }
        *out = data;
        *count = (uint32_t)n;
        for (size_t i = 0; i < n * record; i++) {
            const unsigned high = join_text_digit(hex[2u * i]), low = join_text_digit(hex[2u * i + 1u]);
            if (high > 15u || low > 15u) {
                return 0;
            }
            data[i] = (unsigned char)(high << 4 | low);
        }
        const size_t next = end < t->lua_len ? end + 1u : end;
        memmove(t->lua + at, t->lua + next, t->lua_len - next);
        t->lua_len -= next - at;
        --t->nlua;
    }
    return 1;
}
#ifdef X4_RUST_BRIDGE /* perf/sector_owner/one_sum.rs */
extern int32_t x4sown_one_sum_holds(const unsigned char *data, size_t length, const unsigned char *own);
#else
static int32_t x4sown_one_sum_holds(const unsigned char *data, size_t length, const unsigned char *own) {
    (void)data, (void)length, (void)own;
    return 0;
}
#endif
/* Whether the package has one sum and no hashes (join_package_build_own). */
static int join_package_has_one_sum(const unsigned char *data, size_t size) {
    return size >= 8 && !memcmp(data, "X4MPOS01", 8);
}
/* ROWS, word by word: by ship and place, each once, whole. */
static int join_rows_whole(const uint64_t *words, uint32_t n) {
    uint64_t ship = 0, place = 0;
    for (uint32_t at = 0; at < n;) {
        if (n - at < 2u) {
            return 0;
        }
        const uint32_t parts = JOIN_ROWS_PARTS(words[at + 1u]), more = (parts + 3u) / 4u;
        const uint64_t here = words[at + 1u] >> 48u;
        if (!words[at] || words[at] < ship || (words[at] == ship && here <= place) || parts == 1u ||
            parts > JOIN_ROWS_MOST || more > n - at - 2u ||
            (here == JOIN_ROWS_FULL >> 48u && (parts || at + 2u != n))) {
            return 0;
        }
        for (uint32_t i = 0; i < parts; i++) {
            if ((words[at + 2u + i / 4u] >> i % 4u * 16u & 65535u) >= parts) {
                return 0;
            }
        }
        ship = words[at];
        place = here;
        at += 2u + more;
    }
    return 1;
}
/* CLIPS: by person, each once; places among a character's rows of clips, and marks that are 0 or 1. */
static int join_clips_whole(const join_clip_rec *r, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        if (!r[i].portable || (i && r[i - 1].portable >= r[i].portable) || r[i].now >= JOIN_CLIP_MOST ||
            r[i].next >= JOIN_CLIP_MOST || r[i].entry >= JOIN_CLIP_MOST) {
            return 0;
        }
        for (unsigned k = 0; k < sizeof(r->how); k++) {
            if (r[i].how[k] > 1u) {
                return 0;
            }
        }
    }
    return 1;
}
/* SCENES: all words or none; a sector stands once, has an anchor and a scene, a view point's place is in the
 * table. */
static int join_scenes_whole(const uint64_t *w, uint32_t n) {
    if (n && n != JOIN_SCENES_WORDS) {
        return 0;
    }
    for (uint32_t p = 0; n && p < JOIN_SCENES_PLACES; p++) {
        const uint64_t *at = w + p * JOIN_SCENES_EACH;
        for (uint32_t q = 0; at[0] && q < p; q++) {
            if (w[q * JOIN_SCENES_EACH] == at[0]) {
                return 0;
            }
        }
        if ((at[0] && (!at[1] || at[2])) || at[3] > 1u || (!at[3] && (at[0] || at[2] || at[4]))) {
            return 0;
        }
    }
    for (uint32_t i = 0; n && i < VIEW_MAX; i++) {
        if (w[JOIN_SCENES_PLACES * JOIN_SCENES_EACH + 2u * i] > VSC_ENTRIES) {
            return 0;
        }
    }
    return 1;
}
/* The next words of a table, NULL where they would go over its end. */
static const uint64_t *join_cells_next(join_cells_cursor *c, uint64_t words) {
    if (words > c->n - c->at) {
        return NULL;
    }
    c->at += (uint32_t)words;
    return c->w + c->at - words;
}
/* A rock: its place, turn, drift and spin are numbers (three of each four: X4 leaves the fourth), its sector
 * is among the names. */
static int join_cells_rock(const uint64_t *rock, uint64_t sectors) {
    float v[JOIN_CELLS_ROCK_TIME * 2u];
    double time;
    memcpy(v, rock, sizeof(v));
    memcpy(&time, rock + JOIN_CELLS_ROCK_TIME, 8);
    for (unsigned i = 0; i < JOIN_CELLS_ROCK_TIME * 2u; i++) {
        if (i % 4u != 3u && !isfinite(v[i])) {
            return 0;
        }
    }
    return isfinite(time) && rock[JOIN_CELLS_ROCK_AREA] >> 32u <= sectors;
}
/* A cell's fields: each of a region, its rocks whole. */
static int join_cells_fields(join_cells_cursor *c, uint64_t fields, uint64_t sectors) {
    for (uint64_t f = 0; f < fields; f++) {
        const uint64_t *const field = join_cells_next(c, 2);
        const uint64_t rocks = field ? (field[1] & ~JOIN_CELLS_WAITS) >> 32u : 0;
        const uint64_t *const rock =
                field && field[0] ? join_cells_next(c, rocks * JOIN_CELLS_ROCK) : NULL;
        for (uint64_t r = 0; rock && r < rocks; r++) {
            if (!join_cells_rock(rock + r * JOIN_CELLS_ROCK, sectors)) {
                return 0;
            }
        }
        if (!rock) {
            return 0;
        }
    }
    return 1;
}
/* CELLS, word by word: the stores by slot, each once; every cell in a store of these; nothing left over. */
static int join_cells_whole(const uint64_t *words, uint32_t n) {
    uint32_t entries[VIEW_MAX][JOIN_CELLS_LEVELS] = {{0}};
    join_cells_cursor c = {words, n, 0};
    const uint64_t *const head = join_cells_next(&c, 3);
    if (!n) {
        return 1;
    }
    if (!head || head[0] > VIEW_MAX || head[1] > JOIN_CELLS_MOST || head[2] > JOIN_CELLS_SECTORS) {
        return 0;
    }
    uint64_t next = 0; /* the lowest slot the next store may have */
    for (uint64_t s = 0; s < head[0]; s++) {
        const uint64_t *const store = join_cells_next(&c, 2);
        const uint64_t levels = store ? store[0] >> 32u : 0;
        if (!store || (store[0] & 255u) < next || (store[0] & 255u) >= VIEW_MAX ||
            levels > JOIN_CELLS_LEVELS) {
            return 0;
        }
        next = (store[0] & 255u) + 1u;
        for (uint64_t l = 0; l < levels; l++) {
            const uint64_t *const level = join_cells_next(&c, 1);
            if (!level || *level >> 32u > JOIN_CELLS_ENTRIES || !join_cells_next(&c, *level >> 32u)) {
                return 0;
            }
            entries[s][l] = (uint32_t)(*level >> 32u);
        }
    }
    for (uint64_t i = 0; i < head[1]; i++) {
        const uint64_t *const cell = join_cells_next(&c, 2);
        const uint64_t at = cell ? cell[0] : 0;
        if (!cell || JOIN_CELLS_AT_STORE(at) >= head[0] || JOIN_CELLS_AT_LEVEL(at) >= JOIN_CELLS_LEVELS ||
            JOIN_CELLS_AT_ENTRY(at) >= entries[JOIN_CELLS_AT_STORE(at)][JOIN_CELLS_AT_LEVEL(at)] ||
            !join_cells_fields(&c, JOIN_CELLS_AT_FIELDS(at), head[2])) {
            return 0;
        }
    }
    const uint64_t *const names = join_cells_next(&c, head[2]);
    for (uint64_t i = 0; names && i < head[2]; i++) {
        if (!names[i]) {
            return 0;
        }
    }
    return names && c.at == n;
}
/* The guns' heat (join_text_section) back among the rows of ATTK: behind the other rows of its gun. Neither
 * list is put in order here, so a wrong order in either is still seen by the rows' check below. 0: no
 * memory. */
static int join_heat_merge(join_tables *t, const join_attk_rec *heat, uint32_t n) {
    if (!n) {
        return 1;
    }
    join_attk_rec *all = malloc(((size_t)t->nattk + n) * sizeof(*all));
    if (!all) {
        return 0;
    }
    uint32_t i = 0, k = 0;
    while (i < t->nattk || k < n) {
        const int gun = k < n && (i >= t->nattk || heat[k].portable < t->attk[i].portable);
        all[i + k] = gun ? heat[k] : t->attk[i];
        k += gun;
        i += !gun;
    }
    free(t->attk);
    t->attk = all;
    t->nattk = i + k;
    return 1;
}
/* Every hash (or the one sum), every record shape, the portable digest; 0 with *why set. */
static int join_package_read(const unsigned char *data, size_t size, join_tables *t, const char **why) {
    const int one_sum = join_package_has_one_sum(data, size);
    const size_t tail = one_sum ? 16 : 32;
    memset(t, 0, sizeof(*t));
    *why = "package_length";
    if (size < 96 + tail) {
        return 0;
    }
    unsigned char sha[32];
    if (one_sum) {
        *why = "package_sum";
        if (!x4sown_one_sum_holds(data, size - tail, data + size - tail)) {
            return 0;
        }
    } else {
        lockstep_sha256(data, size - tail, sha);
        *why = "package_sha";
        if (memcmp(sha, data + size - tail, 32)) {
            return 0;
        }
    }
    uint32_t version, count, slot, flags;
    uint64_t tick, game, real, reserved;
    *why = "package_magic";
    memcpy(&version, data + 8, 4);
    memcpy(&count, data + 12, 4);
    memcpy(&tick, data + 16, 8);
    memcpy(&game, data + 24, 8);
    memcpy(&real, data + 32, 8);
    memcpy(&slot, data + 80, 4);
    memcpy(&flags, data + 84, 4);
    memcpy(&reserved, data + 88, 8);
    if ((!one_sum && memcmp(data, "X4MPJN01", 8)) || version < 1 || version > JOIN_PACKAGE_VERSION || reserved ||
        count > 105) {
        return 0;
    }
    memcpy(t->save_sha, data + 40, 32);
    memcpy(&t->save_bytes, data + 72, 8);
    t->flags = flags;
    t->version = version;
    const uint32_t last = version >= 13   ? JOIN_SEC_ADAPT
                          : version >= 12 ? JOIN_SEC_GRAVQ
                          : version >= 11 ? JOIN_SEC_GRAVS
                          : version >= 10 ? JOIN_SEC_BULLET
                          : version >= 9  ? JOIN_SEC_STEERPT
                          : version >= 8  ? JOIN_SEC_DOCK
                          : version >= 7  ? JOIN_SEC_ROUTE
                          : version >= 6  ? JOIN_SEC_AGENT
                          : version >= 5  ? JOIN_SEC_SPLINE
                          : version >= 4  ? JOIN_SEC_REGION
                          : version >= 3  ? JOIN_SEC_KEYS
                          : version >= 2  ? JOIN_SEC_POSE
                                          : JOIN_SEC_LUA;
    size_t at = 96, end = size - tail;
    unsigned __int128 seen = 0; /* 128 bits: the section kinds pass 64 */
    for (uint32_t s = 0; s < count; s++) {
        uint32_t kind, n;
        uint64_t bytes;
        *why = "section_head";
        if (end - at < 48) {
            return 0;
        }
        memcpy(&kind, data + at, 4);
        memcpy(&n, data + at + 4, 4);
        memcpy(&bytes, data + at + 8, 8);
        if (kind < JOIN_SEC_GATE || kind > last || (seen >> kind & 1u) || bytes > end - at - 48 ||
            n > JOIN_MAX_RECORDS) {
            return 0;
        }
        seen |= (unsigned __int128)1 << kind;
        const unsigned char *payload = data + at + 48;
        if (!one_sum) {
            lockstep_sha256(payload, (size_t)bytes, sha);
            if (memcmp(sha, data + at + 16, 32)) {
                *why = "section_sha";
                return 0;
            }
        }
        static const size_t sizes[] = {0,
                                       sizeof(join_gate_rec),
                                       sizeof(join_id_rec),
                                       sizeof(join_wake_rec),
                                       sizeof(join_vec_rec),
                                       sizeof(join_md_rec),
                                       0,
                                       sizeof(join_ctx_rec),
                                       0,
                                       sizeof(join_health_rec),
                                       sizeof(join_pose_rec),
                                       sizeof(join_shield_rec),
                                       sizeof(join_nav_rec),
                                       sizeof(join_attn_rec),
                                       sizeof(join_key_rec),
                                       sizeof(join_path_rec),
                                       sizeof(join_region_rec),
                                       sizeof(join_flight_rec),
                                       sizeof(join_spline_rec),
                                       sizeof(join_agent_rec),
                                       sizeof(join_route_rec),
                                       sizeof(join_param_rec),
                                       sizeof(join_dock_rec),
                                       sizeof(join_steer_rec),
                                       sizeof(join_route_rec),
                                       sizeof(join_solver_rec),
                                       sizeof(join_bullet_rec),
                                       sizeof(join_grav_rec),
                                       sizeof(join_gravc_rec),
                                       sizeof(join_gravs_rec),
                                       sizeof(join_splm_rec),
                                       sizeof(join_splme_rec),
                                       sizeof(join_spline_rec),
                                       sizeof(join_gravn_rec),
                                       sizeof(join_gravp_rec),
                                       sizeof(join_gravq_rec),
                                       sizeof(join_jobe_rec),
                                       sizeof(join_evqt_rec),
                                       sizeof(join_gravd_rec),
                                       sizeof(join_viewk_rec),
                                       sizeof(join_viewkc_rec),
                                       sizeof(join_viewf_rec),
                                       sizeof(join_viewp_rec),
                                       sizeof(join_shoot_rec),
                                       sizeof(join_attk_rec),
                                       sizeof(join_livef_rec),
                                       sizeof(join_spec_rec),
                                       sizeof(join_navc_rec),
                                       sizeof(join_jobs_rec),
                                       sizeof(join_gone_rec),
                                       sizeof(join_body_rec),
                                       sizeof(join_bupd_rec),
                                       sizeof(join_ldc_rec),
                                       sizeof(join_navt_rec),
                                       sizeof(join_nmesh_rec),
                                       sizeof(join_noct_rec),
                                       sizeof(join_agtt_rec),
                                       sizeof(join_agcb_rec),
                                       sizeof(join_pbnk_rec),
                                       sizeof(join_pend_rec),
                                       sizeof(join_gravb_rec),
                                       sizeof(join_viewl_rec),
                                       sizeof(join_ikv_rec),
                                       sizeof(join_rcnt_rec),
                                       sizeof(join_ecos_rec),
                                       sizeof(join_shpw_rec),
                                       sizeof(join_trdn_rec),
                                       sizeof(join_npca_rec),
                                       sizeof(join_jobg_rec),
                                       sizeof(join_code_rec),
                                       sizeof(join_engr_rec),
                                       sizeof(join_shgr_rec),
                                       sizeof(join_bnds_rec),
                                       sizeof(join_omgs_rec),
                                       sizeof(join_resv_rec),
                                       sizeof(join_solver_rec),
                                       sizeof(join_conn_rec),
                                       sizeof(join_warp_rec),
                                       sizeof(join_ares_rec),
                                       sizeof(join_lstn_rec),
                                       sizeof(join_undk_rec),
                                       sizeof(join_srcs_rec),
                                       sizeof(join_fobj_rec),
                                       sizeof(join_cuei_rec),
                                       sizeof(join_anis_rec),
                                       sizeof(join_anil_rec),
                                       sizeof(join_zref_rec),
                                       sizeof(join_sref_rec),
                                       sizeof(join_pmod_rec),
                                       sizeof(join_need_rec),
                                       sizeof(join_acct_rec),
                                       sizeof(join_kids_rec),
                                       sizeof(join_door_rec),
                                       sizeof(join_dron_rec),
                                       sizeof(join_refp_rec),
                                       sizeof(join_spwn_rec),
                                       sizeof(join_dkey_rec),
                                       sizeof(join_defr_rec),
                                       sizeof(join_bclk_rec),
                                       sizeof(join_hwcf_rec),
                                       sizeof(join_turt_rec),
                                       sizeof(join_smov_rec),
                                       sizeof(join_bayf_rec),
                                       sizeof(join_rrcs_rec),
                                       sizeof(join_viewm_rec),
                                       sizeof(join_adapt_rec)};
        *why = "section_shape";
        if (kind == JOIN_SEC_MODULES || kind == JOIN_SEC_LUA) {
            uint32_t lines = 0;
            for (uint64_t i = 0; i < bytes; i++) {
                if (payload[i] == '\n') {
                    ++lines;
                } else if (payload[i] < 32 || payload[i] > 126) {
                    return 0;
                }
            }
            if (lines != n || (bytes && payload[bytes - 1] != '\n')) {
                return 0;
            }
            char *copy = join_copy(payload, bytes);
            if (!copy) {
                *why = "memory";
                return 0;
            }
            if (kind == JOIN_SEC_MODULES) {
                t->modules = copy;
                t->modules_len = (size_t)bytes;
                t->nmodules = n;
            } else {
                t->lua = copy;
                t->lua_len = (size_t)bytes;
                t->nlua = n;
            }
        } else if (kind == JOIN_SEC_GATE) {
            if (n != 1 || bytes != sizeof(join_gate_rec)) {
                return 0;
            }
            memcpy(&t->gate, payload, sizeof(t->gate));
            *why = "gate_fixture";
            for (unsigned i = 0; i < 12; i++) {
                if (t->gate.fixture[i] >= SNAPSHOT_VIEWS) {
                    return 0;
                }
            }
        } else {
            if (bytes != (uint64_t)n * sizes[kind]) {
                return 0;
            }
            void *copy = join_copy(payload, bytes);
            if (!copy) {
                *why = "memory";
                return 0;
            }
            if (kind == JOIN_SEC_IDS) {
                t->ids = copy;
                t->nids = n;
            } else if (kind == JOIN_SEC_WAKE) {
                t->wake = copy;
                t->nwake = n;
            } else if (kind == JOIN_SEC_WAKEVEC) {
                t->vec = copy;
                t->nvec = n;
            } else if (kind == JOIN_SEC_MDHEAP) {
                t->md = copy;
                t->nmd = n;
            } else if (kind == JOIN_SEC_HEALTH) {
                t->health = copy;
                t->nhealth = n;
            } else if (kind == JOIN_SEC_POSE) {
                t->pose = copy;
                t->npose = n;
            } else if (kind == JOIN_SEC_SHIELD) {
                t->shield = copy;
                t->nshield = n;
            } else if (kind == JOIN_SEC_NAV) {
                t->nav = copy;
                t->nnav = n;
            } else if (kind == JOIN_SEC_ATTN) {
                t->attn = copy;
                t->nattn = n;
            } else if (kind == JOIN_SEC_KEYS) {
                t->keys = copy;
                t->nkeys = n;
            } else if (kind == JOIN_SEC_PATH) {
                t->path = copy;
                t->npath = n;
            } else if (kind == JOIN_SEC_REGION) {
                t->region = copy;
                t->nregion = n;
            } else if (kind == JOIN_SEC_FLIGHT) {
                t->flight = copy;
                t->nflight = n;
            } else if (kind == JOIN_SEC_SPLINE) {
                t->spline = copy;
                t->nspline = n;
            } else if (kind == JOIN_SEC_AGENT) {
                t->agent = copy;
                t->nagent = n;
            } else if (kind == JOIN_SEC_ROUTE) {
                t->route = copy;
                t->nroute = n;
            } else if (kind == JOIN_SEC_PARAM) {
                t->param = copy;
                t->nparam = n;
            } else if (kind == JOIN_SEC_DOCK) {
                t->dock = copy;
                t->ndock = n;
            } else if (kind == JOIN_SEC_STEER) {
                t->steer = copy;
                t->nsteer = n;
            } else if (kind == JOIN_SEC_STEERPT) {
                t->steerpt = copy;
                t->nsteerpt = n;
            } else if (kind == JOIN_SEC_SOLVER) {
                t->solver = copy;
                t->nsolver = n;
            } else if (kind == JOIN_SEC_BULLET) {
                t->bullet = copy;
                t->nbullet = n;
            } else if (kind == JOIN_SEC_GRAV) {
                t->grav = copy;
                t->ngrav = n;
            } else if (kind == JOIN_SEC_GRAVC) {
                t->gravc = copy;
                t->ngravc = n;
            } else if (kind == JOIN_SEC_GRAVS) {
                t->gravs = copy;
                t->ngravs = n;
            } else if (kind == JOIN_SEC_SPLM) {
                t->splm = copy;
                t->nsplm = n;
            } else if (kind == JOIN_SEC_SPLME) {
                t->splme = copy;
                t->nsplme = n;
            } else if (kind == JOIN_SEC_SPLMSEG) {
                t->splmseg = copy;
                t->nsplmseg = n;
            } else if (kind == JOIN_SEC_GRAVN) {
                t->gravn = copy;
                t->ngravn = n;
            } else if (kind == JOIN_SEC_GRAVP) {
                t->gravp = copy;
                t->ngravp = n;
            } else if (kind == JOIN_SEC_GRAVQ) {
                t->gravq = copy;
                t->ngravq = n;
            } else if (kind == JOIN_SEC_JOBE) {
                t->jobe = copy;
                t->njobe = n;
            } else if (kind == JOIN_SEC_EVQT) {
                t->evqt = copy;
                t->nevqt = n;
            } else if (kind == JOIN_SEC_GRAVD) {
                t->gravd = copy;
                t->ngravd = n;
            } else if (kind == JOIN_SEC_VIEWK) {
                t->viewk = copy;
                t->nviewk = n;
            } else if (kind == JOIN_SEC_VIEWKC) {
                t->viewkc = copy;
                t->nviewkc = n;
            } else if (kind == JOIN_SEC_VIEWF) {
                t->viewf = copy;
                t->nviewf = n;
            } else if (kind == JOIN_SEC_VIEWP) {
                t->viewp = copy;
                t->nviewp = n;
            } else if (kind == JOIN_SEC_SHOOT) {
                t->shoot = copy;
                t->nshoot = n;
            } else if (kind == JOIN_SEC_ATTK) {
                t->attk = copy;
                t->nattk = n;
            } else if (kind == JOIN_SEC_LIVEF) {
                t->livef = copy;
                t->nlivef = n;
            } else if (kind == JOIN_SEC_SPEC) {
                t->spec = copy;
                t->nspec = n;
            } else if (kind == JOIN_SEC_NAVC) {
                t->navc = copy;
                t->nnavc = n;
            } else if (kind == JOIN_SEC_JOBS) {
                t->jobs = copy;
                t->njobs = n;
            } else if (kind == JOIN_SEC_GONE) {
                t->gone = copy;
                t->ngone = n;
            } else if (kind == JOIN_SEC_BODY) {
                t->body = copy;
                t->nbody = n;
            } else if (kind == JOIN_SEC_BUPD) {
                t->bupd = copy;
                t->nbupd = n;
            } else if (kind == JOIN_SEC_LDC) {
                t->ldc = copy;
                t->nldc = n;
            } else if (kind == JOIN_SEC_NAVT) {
                t->navt = copy;
                t->nnavt = n;
            } else if (kind == JOIN_SEC_NMESH) {
                t->nmesh = copy;
                t->nnmesh = n;
            } else if (kind == JOIN_SEC_NOCT) {
                t->noct = copy;
                t->nnoct = n;
            } else if (kind == JOIN_SEC_AGTT) {
                t->agtt = copy;
                t->nagtt = n;
            } else if (kind == JOIN_SEC_AGCB) {
                t->agcb = copy;
                t->nagcb = n;
            } else if (kind == JOIN_SEC_PBNK) {
                t->pbnk = copy;
                t->npbnk = n;
            } else if (kind == JOIN_SEC_PEND) {
                t->pend = copy;
                t->npend = n;
            } else if (kind == JOIN_SEC_GRAVB) {
                t->gravb = copy;
                t->ngravb = n;
            } else if (kind == JOIN_SEC_VIEWL) {
                t->viewl = copy;
                t->nviewl = n;
            } else if (kind == JOIN_SEC_IKV) {
                t->ikv = copy;
                t->nikv = n;
            } else if (kind == JOIN_SEC_RCNT) {
                t->rcnt = copy;
                t->nrcnt = n;
            } else if (kind == JOIN_SEC_ECOS) {
                t->ecos = copy;
                t->necos = n;
            } else if (kind == JOIN_SEC_SHPW) {
                t->shpw = copy;
                t->nshpw = n;
            } else if (kind == JOIN_SEC_TRDN) {
                t->trdn = copy;
                t->ntrdn = n;
            } else if (kind == JOIN_SEC_NPCA) {
                t->npca = copy;
                t->nnpca = n;
            } else if (kind == JOIN_SEC_JOBG) {
                t->jobg = copy;
                t->njobg = n;
            } else if (kind == JOIN_SEC_CODE) {
                t->code = copy;
                t->ncode = n;
            } else if (kind == JOIN_SEC_ENGR) {
                t->engr = copy;
                t->nengr = n;
            } else if (kind == JOIN_SEC_SHGR) {
                t->shgr = copy;
                t->nshgr = n;
            } else if (kind == JOIN_SEC_BNDS) {
                t->bnds = copy;
                t->nbnds = n;
            } else if (kind == JOIN_SEC_OMGS) {
                t->omgs = copy;
                t->nomgs = n;
            } else if (kind == JOIN_SEC_RESV) {
                t->resv = copy;
                t->nresv = n;
            } else if (kind == JOIN_SEC_PCSV) {
                t->pcsv = copy;
                t->npcsv = n;
            } else if (kind == JOIN_SEC_CONN) {
                t->conn = copy;
                t->nconn = n;
            } else if (kind == JOIN_SEC_WARP) {
                t->warp = copy;
                t->nwarp = n;
            } else if (kind == JOIN_SEC_ARES) {
                t->ares = copy;
                t->nares = n;
            } else if (kind == JOIN_SEC_LSTN) {
                t->lstn = copy;
                t->nlstn = n;
            } else if (kind == JOIN_SEC_UNDK) {
                t->undk = copy;
                t->nundk = n;
            } else if (kind == JOIN_SEC_SRCS) {
                t->srcs = copy;
                t->nsrcs = n;
            } else if (kind == JOIN_SEC_FOBJ) {
                t->fobj = copy;
                t->nfobj = n;
            } else if (kind == JOIN_SEC_CUEI) {
                t->cuei = copy;
                t->ncuei = n;
            } else if (kind == JOIN_SEC_ANIS) {
                t->anis = copy;
                t->nanis = n;
            } else if (kind == JOIN_SEC_ANIL) {
                t->anil = copy;
                t->nanil = n;
            } else if (kind == JOIN_SEC_ZREF) {
                t->zref = copy;
                t->nzref = n;
            } else if (kind == JOIN_SEC_SREF) {
                t->sref = copy;
                t->nsref = n;
            } else if (kind == JOIN_SEC_PMOD) {
                t->pmod = copy;
                t->npmod = n;
            } else if (kind == JOIN_SEC_NEED) {
                t->need = copy;
                t->nneed = n;
            } else if (kind == JOIN_SEC_ACCT) {
                t->acct = copy;
                t->nacct = n;
            } else if (kind == JOIN_SEC_KIDS) {
                t->kids = copy;
                t->nkids = n;
            } else if (kind == JOIN_SEC_DOOR) {
                t->door = copy;
                t->ndoor = n;
            } else if (kind == JOIN_SEC_DRON) {
                t->dron = copy;
                t->ndron = n;
            } else if (kind == JOIN_SEC_REFP) {
                t->refp = copy;
                t->nrefp = n;
            } else if (kind == JOIN_SEC_SPWN) {
                t->spwn = copy;
                t->nspwn = n;
            } else if (kind == JOIN_SEC_DKEY) {
                t->dkey = copy;
                t->ndkey = n;
            } else if (kind == JOIN_SEC_DEFR) {
                t->defr = copy;
                t->ndefr = n;
            } else if (kind == JOIN_SEC_BCLK) {
                t->bclk = copy;
                t->nbclk = n;
            } else if (kind == JOIN_SEC_HWCF) {
                t->hwcf = copy;
                t->nhwcf = n;
            } else if (kind == JOIN_SEC_TURT) {
                t->turt = copy;
                t->nturt = n;
            } else if (kind == JOIN_SEC_SMOV) {
                t->smov = copy;
                t->nsmov = n;
            } else if (kind == JOIN_SEC_BAYF) {
                t->bayf = copy;
                t->nbayf = n;
            } else if (kind == JOIN_SEC_RRCS) {
                t->rrcs = copy;
                t->nrrcs = n;
            } else if (kind == JOIN_SEC_VIEWM) {
                t->viewm = copy;
                t->nviewm = n;
            } else if (kind == JOIN_SEC_ADAPT) {
                t->adapt = copy;
                t->nadapt = n;
            } else {
                t->ctx = copy;
                t->nctx = n;
            }
        }
        at += 48 + (size_t)bytes;
    }
    *why = "package_layout";
    if (at != end || !(seen >> JOIN_SEC_GATE & 1u)) {
        return 0;
    }
    if (version >= 2 && (!(seen >> JOIN_SEC_HEALTH & 1u) || !(seen >> JOIN_SEC_POSE & 1u))) {
        return 0; /* v2: the world table, even if empty */
    }
    if (version >= 3 && ((seen >> JOIN_SEC_SHIELD & 15u) != 15u)) {
        return 0; /* v3: SHIELD, NAV, ATTN, KEYS */
    }
    if (version >= 4 && ((seen >> JOIN_SEC_PATH & 3u) != 3u)) {
        return 0; /* v4: PATH, REGION */
    }
    if (version >= 5 && ((seen >> JOIN_SEC_FLIGHT & 3u) != 3u)) {
        return 0; /* v5: FLIGHT, SPLINE */
    }
    if (version >= 6 && !(seen >> JOIN_SEC_AGENT & 1u)) {
        return 0; /* v6: AGENT */
    }
    if (version >= 7 && !(seen >> JOIN_SEC_ROUTE & 1u)) {
        return 0; /* v7: ROUTE */
    }
    if (version >= 8 && ((seen >> JOIN_SEC_PARAM & 3u) != 3u)) {
        return 0; /* v8: PARAM, DOCK */
    }
    if (version >= 9 && ((seen >> JOIN_SEC_STEER & 3u) != 3u)) {
        return 0; /* v9: STEER, STEERPT */
    }
    if (version >= 10 && ((seen >> JOIN_SEC_SOLVER & 3u) != 3u)) {
        return 0; /* v10: SOLVER, BULLET */
    }
    if (version >= 11 && ((seen >> JOIN_SEC_GRAV & 7u) != 7u)) {
        return 0; /* v11: GRAV, GRAVC, GRAVS */
    }
    if (version >= 12 && ((seen >> JOIN_SEC_SPLM & 63u) != 63u)) {
        return 0; /* v12: SPLM .. GRAVQ */
    }
    if (version >= 13 &&
        ((seen & ~((unsigned __int128)1 << JOIN_SEC_RRCS) & ~((unsigned __int128)1 << JOIN_SEC_VIEWM) &
          ~((unsigned __int128)1 << JOIN_SEC_ADAPT)) >>
         JOIN_SEC_JOBE) != (((unsigned __int128)1 << (JOIN_SEC_BAYF - JOIN_SEC_JOBE + 1)) - 1u)) {
        return 0; /* v13: JOBE .. BAYF, all 67 (RRCS, VIEWM and ADAPT optional) */
    }
    void *plans = NULL, *heat = NULL, *spoken = NULL, *speakers = NULL, *pickups = NULL, *turns = NULL,
         *fuses = NULL, *rows = NULL, *scenes = NULL, *cells = NULL, *clips = NULL;
    uint32_t nheat = 0;
    const int taken = join_text_take(t, JOIN_TEXT_PLANS, sizeof(join_plan_rec), &plans, &t->nplans) &&
                      join_text_take(t, JOIN_TEXT_HEAT, sizeof(join_attk_rec), &heat, &nheat) &&
                      join_heat_merge(t, heat, nheat) &&
                      join_text_take(t, JOIN_TEXT_SPOKEN, sizeof(join_spoken_rec), &spoken, &t->nspoken) &&
                      join_text_take(t, JOIN_TEXT_SPEAKERS, sizeof(join_speaker_rec), &speakers,
                                     &t->nspeakers) &&
                      join_text_take(t, JOIN_TEXT_PICKUPS, sizeof(join_pickup_rec), &pickups, &t->npickups) &&
                      join_text_take(t, JOIN_TEXT_TURNS, sizeof(join_turn_rec), &turns, &t->nturns) &&
                      join_text_take(t, JOIN_TEXT_FUSES, sizeof(join_fuse_rec), &fuses, &t->nfuses) &&
                      join_text_take(t, JOIN_TEXT_ROWS, sizeof(uint64_t), &rows, &t->nrows) &&
                      join_text_take(t, JOIN_TEXT_SCENES, sizeof(uint64_t), &scenes, &t->nscenes) &&
                      join_text_take(t, JOIN_TEXT_CELLS, sizeof(uint64_t), &cells, &t->ncells) &&
                      join_text_take(t, JOIN_TEXT_CLIPS, sizeof(join_clip_rec), &clips, &t->nclips);
    t->plans = plans;
    t->spoken = spoken;
    t->speakers = speakers;
    t->pickups = pickups;
    t->turns = turns;
    t->fuses = fuses;
    t->rows = rows;
    t->scenes = scenes;
    t->cells = cells;
    t->clips = clips;
    free(heat);
    if (!taken) {
        *why = "text_records";
        return 0;
    }
    size_t rrcs_bytes;
    if (t->nrrcs && !join_rrcs_bytes(t, &rrcs_bytes)) {
        *why = "rrcs_shape";
        return 0;
    }
    for (uint32_t i = 0; i < t->nviewm; i++) { /* VIEWM: by portable ID, each once */
        if (!t->viewm[i].portable || (i && t->viewm[i - 1].portable >= t->viewm[i].portable)) {
            *why = "viewm_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nplans; i++) { /* PLANS: by station, list, task and entry, each once; only numbers */
        const join_plan_rec *r = &t->plans[i], *p = i ? r - 1 : NULL;
        int fine = r->portable && r->list <= 2u && (r->list || !r->task) && r->entry < r->entries &&
                   r->entries <= JOIN_PLANS_ENTRIES_MAX &&
                   (!p || p->portable < r->portable ||
                    (p->portable == r->portable &&
                     (p->list < r->list ||
                      (p->list == r->list &&
                       (p->task < r->task || (p->task == r->task && p->entry < r->entry))))));
        for (unsigned k = 0; fine && k < 12u; k++) {
            fine = isfinite(r->place[k]) != 0;
        }
        if (!fine) {
            *why = "plans_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nspoken; i++) { /* SPOKEN: by speaker, each once */
        if (!join_spoken_fine(&t->spoken[i]) || (i && t->spoken[i - 1].portable >= t->spoken[i].portable)) {
            *why = "spoken_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nspeakers; i++) { /* SPEAKERS: by place, each once; the last one's owner is a place */
        const join_speaker_rec *r = &t->speakers[i];
        if (r->at > JOIN_SPEAKERS_MAX || (i && r[-1].at >= r->at) ||
            (r->at == JOIN_SPEAKERS_MAX && r->owner >= JOIN_SPEAKERS_MAX)) {
            *why = "speakers_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->npickups; i++) { /* PICKUPS: by thing, each once */
        const join_pickup_rec *r = &t->pickups[i];
        if (!join_pickup_fine(r) || (i && r[-1].portable >= r->portable)) {
            *why = "pickups_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nturns; i++) { /* TURNS: by ship, each once */
        const join_turn_rec *r = &t->turns[i];
        if (!r->portable || r->turn >= JOIN_TURN_MOST || (i && r[-1].portable >= r->portable)) {
            *why = "turns_shape";
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nfuses; i++) { /* FUSES: by missile, each once; no time is NaN */
        const join_fuse_rec *r = &t->fuses[i];
        if (!r->portable || !(r->asked >= 0) || (i && r[-1].portable >= r->portable)) {
            *why = "fuses_shape";
            return 0;
        }
    }
    if (!join_rows_whole(t->rows, t->nrows)) {
        *why = "rows_shape";
        return 0;
    }
    if (!join_scenes_whole(t->scenes, t->nscenes)) {
        *why = "scenes_shape";
        return 0;
    }
    if (!join_cells_whole(t->cells, t->ncells)) {
        *why = "cells_shape";
        return 0;
    }
    if (!join_clips_whole(t->clips, t->nclips)) {
        *why = "clips_shape";
        return 0;
    }
    if (t->nadapt) { /* ADAPT: exactly one record with valid protocol-5/tick-rate fields */
        const join_adapt_rec *a = &t->adapt[0];
        if (t->nadapt != 1 || (a->protocol_version != 4u && a->protocol_version != 5u) ||
            (a->flags & ~0xfu) != 0 || a->follows > 1u ||
            (a->protocol_version == 5u &&
             (a->kmax < 1u || a->kmax > 24u || !a->epoch || a->epoch > 1000000u || a->lag < 1u ||
              a->lag > a->kmax + 1u || a->k != a->lag - 1u || a->pilot_delay < 1u || a->pilot_delay > 30u ||
              a->tick_hz < 20u || a->tick_hz > 120u))) {
            *why = "adapt_shape";
            return 0;
        }
    }
    *why = "world_order"; /* sorted by portable ID, each once: the admission's lookups rely on it */
    for (uint32_t i = 1; i < t->nhealth; i++) {
        if (t->health[i].portable <= t->health[i - 1].portable) {
            return 0;
        }
    }
    for (uint32_t i = 1; i < t->npose; i++) {
        if (t->pose[i].portable <= t->pose[i - 1].portable) {
            return 0;
        }
    }
    for (uint32_t i = 1; i < t->nshield; i++) {
        if (t->shield[i].portable <= t->shield[i - 1].portable) {
            return 0;
        }
    }
    for (uint32_t i = 1; i < t->nnav; i++) {
        if (t->nav[i].portable <= t->nav[i - 1].portable) {
            return 0;
        }
    }
    for (uint32_t i = 1; i < t->nattn; i++) {
        if (t->attn[i].portable <= t->attn[i - 1].portable) {
            return 0;
        }
    }
    for (uint32_t i = 0; i < t->nkeys;
         i++) { /* by (table, key), each once; a known table, an actor only in the actor tables */
        const join_key_rec *k = &t->keys[i];
        if (!k->key || !k->table || k->table >= JOIN_KEYS_TABLES ||
            (k->table >= JOIN_KEYS_ATTENTION_ACTOR ? !k->actor || k->actor > ACTOR_CAPACITY
                                                   : k->actor != 0)) {
            *why = "keys_shape";
            return 0;
        }
        if (i && (k->table < t->keys[i - 1].table ||
                  (k->table == t->keys[i - 1].table && k->key <= t->keys[i - 1].key))) {
            return 0;
        }
    }
    /* Version 4: REGION by (region, field), each once; PATH in (kind, vector, batch, position) order, its
     * structure whole (join_path_shape). */
    for (uint32_t i = 0; i < t->nregion; i++) {
        const join_region_rec *g = &t->region[i];
        if (!g->region || g->flags) {
            *why = "region_shape";
            return 0;
        }
        if (i && (g->region < t->region[i - 1].region ||
                  (g->region == t->region[i - 1].region && g->field <= t->region[i - 1].field))) {
            return 0;
        }
    }
    if (version >= 4 && !join_path_shape(t->path, t->npath)) {
        *why = "path_shape";
        return 0;
    }
    /* Version 5: FLIGHT by portable ID, each once; SPLINE by (portable, part, index), exactly the records
     * each FLIGHT names (join_flight_shape). */
    for (uint32_t i = 1; i < t->nflight; i++) {
        if (t->flight[i].portable <= t->flight[i - 1].portable) {
            return 0;
        }
    }
    if (!join_flight_shape(t->flight, t->nflight, t->spline, t->nspline)) {
        *why = "flight_shape";
        return 0;
    }
    /* Version 6: AGENT one record per FLIGHT record, in its order (join_agent_shape). */
    if (version >= 6 && !join_agent_shape(t->flight, t->nflight, t->agent, t->nagent)) {
        *why = "agent_shape";
        return 0;
    }
    /* Version 7: ROUTE one head per AGENT record, in its order, with exactly the points its lengths name. */
    if (version >= 7 && !join_route_shape(t->agent, t->nagent, t->route, t->nroute)) {
        *why = "route_shape";
        return 0;
    }
    /* Version 8: PARAM one record per AGENT record, in its order; DOCK by portable ID, each once, of a dock
     * or undock controller with its unused fields 0. */
    if (version >= 8 && !join_param_shape(t->agent, t->nagent, t->param, t->nparam)) {
        *why = "param_shape";
        return 0;
    }
    for (uint32_t i = 1; i < t->ndock; i++) {
        if (t->dock[i].portable <= t->dock[i - 1].portable) {
            return 0;
        }
    }
    if (!join_dock_shape(t->dock, t->ndock)) {
        *why = "dock_shape";
        return 0;
    }
    /* Version 9: STEER by portable ID, one per FLIGHT record of a steering model, in its order; STEERPT
     * exactly the path points each names. */
    if (version >= 9 &&
        !join_steer_shape(t->flight, t->nflight, t->steer, t->nsteer, t->steerpt, t->nsteerpt)) {
        *why = "steer_shape";
        return 0;
    }
    /* Version 10: SOLVER by portable ID, BULLET by (zone, position); each record's own shape. */
    if (version >= 10 && !join_solver_shape(t->solver, t->nsolver)) {
        *why = "solver_shape";
        return 0;
    }
    if (version >= 10 && !join_bullet_shape(t->bullet, t->nbullet)) {
        *why = "bullet_shape";
        return 0;
    }
    /* Version 11: GRAV by portable ID, GRAVC exactly the contacts each names, GRAVS by (kind, index). */
    if (version >= 11 && !join_grav_shape(t->grav, t->ngrav, t->gravc, t->ngravc, t->gravs, t->ngravs)) {
        *why = "grav_shape";
        return 0;
    }
    /* Version 12: SPLM by portable ID, SPLME and SPLMSEG exactly the entries and segments each names. */
    if (version >= 12 && !join_splm_shape(t->splm, t->nsplm, t->splme, t->nsplme, t->splmseg, t->nsplmseg)) {
        *why = "splm_shape";
        return 0;
    }
    if (version >= 12 && !join_gravn_shape(t->gravn, t->ngravn)) {
        *why = "gravn_shape";
        return 0;
    }
    if (version >= 12 && !join_gravp_shape(t->gravp, t->ngravp)) {
        *why = "gravp_shape";
        return 0;
    }
    if (version >= 12 && !join_gravq_shape(t->gravq, t->ngravq)) {
        *why = "gravq_shape";
        return 0;
    }
    if (version >= 13 && !join_jobe_shape(t->jobe, t->njobe)) {
        *why = "jobe_shape";
        return 0;
    }
    if (version >= 13 && !join_evqt_shape(t->evqt, t->nevqt)) {
        *why = "evqt_shape";
        return 0;
    }
    if (version >= 13 && !join_gravd_shape(t->gravd, t->ngravd)) {
        *why = "gravd_shape";
        return 0;
    }
    if (version >= 13 && !join_viewk_shape(t->viewk, t->nviewk, t->viewkc, t->nviewkc)) {
        *why = "viewk_shape";
        return 0;
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nviewf; i++) {
            if (!t->viewf[i].portable || (i && t->viewf[i - 1].portable >= t->viewf[i].portable)) {
                *why = "viewf_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nviewp; i++) {
            if (!t->viewp[i].portable || (i && t->viewp[i - 1].portable >= t->viewp[i].portable)) {
                *why = "viewp_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nshoot; i++) {
            const join_shoot_rec *r = &t->shoot[i];
            if (!r->portable || (i && t->shoot[i - 1].portable >= r->portable) || r->has_ctl > 1u ||
                !r->ctl_vt != !r->has_ctl || r->wflags[0] > 1u || r->wflags[1] > 1u || r->wflags[2] > 1u ||
                r->cflags[0] > 1u || r->cflags[1] > 1u || r->pad[0] || r->pad[1] || (!r->has_ctl && r->tol)) {
                *why = "shoot_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nattk; i++) {
            const join_attk_rec *r = &t->attk[i];
            const join_attk_rec *p = i ? r - 1 : NULL;
            const int rising = !p || p->portable < r->portable ||
                               (p->portable == r->portable &&
                                (p->pad < r->pad || (p->pad == r->pad && r->pad == JOIN_ATTK_NOTICED &&
                                                     p->attacker < r->attacker)));
            const int holds =
                    r->pad == JOIN_ATTK_EVASION ? r->times[0] && r->times[1] <= UINT32_MAX && !r->times[2] &&
                                                          !r->attacker && !r->method
                    : r->pad == JOIN_ATTK_TARGET ? !(r->times[0] | r->times[1] | r->times[2] | r->method)
                    : r->pad == JOIN_ATTK_AIM    ? !(r->times[2] | r->attacker | r->method)
                    : r->pad == JOIN_ATTK_NOTICED
                            ? r->attacker && r->times[0] && !(r->times[1] | r->times[2] | r->method)
                    : r->pad == JOIN_ATTK_BARREL
                            ? (r->times[0] | r->times[1] | r->times[2]) && r->times[0] < JOIN_GUN_BARRELS &&
                                      r->times[1] < JOIN_GUN_BARRELS && r->times[2] <= 3u &&
                                      !(r->attacker | r->method)
                    : r->pad == JOIN_ATTK_MISSILES
                            ? r->times[1] <= 1u && (r->times[0] | r->times[1]) &&
                                      !(r->times[2] | r->attacker | r->method)
                    : r->pad == JOIN_ATTK_LOAD
                            ? !r->attacker && r->method <= (JOIN_GUN_LOAD_CTL | JOIN_GUN_LOAD_CHARGED) &&
                                      (r->method & JOIN_GUN_LOAD_CTL ||
                                       !(r->times[0] | r->times[1] | (uint32_t)r->times[2] | r->method))
                    : r->pad == JOIN_ATTK_HEAT
                            ? !(r->attacker | r->method | (r->times[2] & ~JOIN_GUN_HEAT_BITS))
                            : !r->pad && (r->times[0] | r->times[1] | r->times[2]);
            if (!r->portable || !rising || !holds) {
                *why = "attk_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nlivef; i++) {
            const join_livef_rec *r = &t->livef[i];
            if (!r->portable || (i && t->livef[i - 1].portable >= r->portable) || (r->set & r->clear) ||
                ((r->set | r->clear) & ~JOIN_LIVEF_BITS) || !(r->set | r->clear)) {
                *why = "livef_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nspec; i++) {
            const join_spec_rec *r = &t->spec[i], *p = i ? &t->spec[i - 1] : NULL;
            if (!r->portable ||
                (p && (p->portable > r->portable || (p->portable == r->portable && p->kind >= r->kind)))) {
                *why = "spec_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nnavc; i++) {
            if (!t->navc[i].portable || (i && t->navc[i - 1].portable >= t->navc[i].portable)) {
                *why = "navc_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->njobs; i++) {
            if (!t->jobs[i].hash || (i && t->jobs[i - 1].index >= t->jobs[i].index)) {
                *why = "jobs_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ngone; i++) {
            if (!t->gone[i].portable || (i && t->gone[i - 1].portable >= t->gone[i].portable)) {
                *why = "gone_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nbody; i++) {
            const join_body_rec *r = &t->body[i], *p = i ? &t->body[i - 1] : NULL;
            if (!r->portable || r->which > 2u || r->pad > 1u ||
                (p && (p->portable > r->portable || (p->portable == r->portable && p->which >= r->which)))) {
                *why = "body_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nbupd; i++) {
            if (!t->bupd[i].portable || (i && t->bupd[i - 1].portable >= t->bupd[i].portable)) {
                *why = "bupd_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nldc; i++) {
            const join_ldc_rec *r = &t->ldc[i];
            if (!r->portable || (i && t->ldc[i - 1].portable >= r->portable) || r->kind > JOIN_LDC_ACCEL) {
                *why = "ldc_shape";
                return 0;
            }
            for (unsigned b = 0; b < sizeof(r->pad); b++) {
                if (r->pad[b]) {
                    *why = "ldc_shape";
                    return 0;
                }
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nnavt; i++) {
            if (!t->navt[i].portable || (i && t->navt[i - 1].portable >= t->navt[i].portable)) {
                *why = "navt_shape";
                return 0;
            }
        }
    }
    if (version >= 13 && t->nnmesh == 1) {
        *why = "nmesh_shape";
        return 0;
    }
    if (version >= 13) {
        for (uint32_t i = 3; i < t->nnmesh; i++) {
            if (t->nmesh[i - 1].v >= t->nmesh[i].v) {
                *why = "nmesh_shape";
                return 0;
            }
        }
    }
    if (version >= 13 && t->nnoct && !join_noct_shape(t->noct, t->nnoct)) {
        *why = "noct_shape";
        return 0;
    }
    if (version >= 13 && t->nagtt) {
        if (t->nagtt != t->nagent) {
            *why = "agtt_shape";
            return 0;
        }
        for (uint32_t i = 0; i < t->nagtt; i++) {
            unsigned char other = 0;
            for (uint32_t k = JOIN_AGTT_WAY; k < JOIN_AGTT_FLAGS; k++) {
                other |= t->agtt[i].flag[k];
            }
            if (t->agtt[i].portable != t->agent[i].portable || other) {
                *why = "agtt_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nagcb; i++) {
            if (!t->agcb[i].portable || (i && t->agcb[i - 1].portable >= t->agcb[i].portable)) {
                *why = "agcb_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->npbnk; i++) {
            const join_pbnk_rec *r = &t->pbnk[i];
            if (!r->portable || r->pad || (r->flags & ~63u) ||
                (i && t->pbnk[i - 1].portable >= r->portable)) {
                *why = "pbnk_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->npend; i++) {
            if (!t->pend[i].portable || !t->pend[i].word || t->pend[i].pad ||
                (i && t->pend[i - 1].portable >= t->pend[i].portable)) {
                *why = "pend_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ngravb; i++) {
            const join_gravb_rec *r = &t->gravb[i], *p = i ? &t->gravb[i - 1] : NULL;
            if (!r->portable || r->role >= JOIN_GRAVB_ROLES ||
                (p && (p->portable > r->portable || (p->portable == r->portable && p->role >= r->role)))) {
                *why = "gravb_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nviewl; i++) {
            const join_viewl_rec *r = &t->viewl[i];
            int pad = 0;
            for (unsigned k = 0; k < sizeof(r->pad); k++) {
                pad |= r->pad[k];
            }
            if (!r->portable || pad || r->live > 1u || r->player > 1u || !(r->live | r->player) ||
                (i && t->viewl[i - 1].portable >= r->portable)) {
                *why = "viewl_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nikv; i++) {
            const join_ikv_rec *r = &t->ikv[i], *p = i ? &t->ikv[i - 1] : NULL;
            if (!r->portable || r->pad || r->group >= JOIN_IKV_GROUPS || r->joint >= JOIN_IKV_JOINTS ||
                (p && (p->portable > r->portable ||
                       (p->portable == r->portable &&
                        (p->group > r->group || (p->group == r->group && p->joint >= r->joint)))))) {
                *why = "ikv_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nrcnt; i++) {
            const join_rcnt_rec *r = &t->rcnt[i];
            if (!(r->portable >> 63) || r->pad || !r->count ||
                (i && t->rcnt[i - 1].portable >= r->portable)) {
                *why = "rcnt_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->necos; i++) {
            const join_ecos_rec *r = &t->ecos[i];
            if (!r->portable || (i && t->ecos[i - 1].portable >= r->portable)) {
                *why = "ecos_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nshpw; i++) {
            const join_shpw_rec *r = &t->shpw[i];
            if (!r->portable || (i && t->shpw[i - 1].portable >= r->portable)) {
                *why = "shpw_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ntrdn; i++) {
            const join_trdn_rec *r = &t->trdn[i];
            if (!r->portable || (i && t->trdn[i - 1].portable >= r->portable)) {
                *why = "trdn_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nnpca; i++) {
            const join_npca_rec *r = &t->npca[i];
            /* 1 active, 2 an animation state; 4 alone: dead (capture/objects_1.h) */
            if (!r->portable || !r->flags || r->flags > 4u || (i && t->npca[i - 1].portable >= r->portable)) {
                *why = "npca_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->njobg; i++) {
            const join_jobg_rec *r = &t->jobg[i];
            if (!r->hash || (i && t->jobg[i - 1].hash >= r->hash)) {
                *why = "jobg_shape";
                return 0;
            }
        }
    }
    if (version >= 13 &&
        (t->ncode > 1u || (t->ncode && (t->code[0].counter > 0x1000000u || t->code[0].seed > 0xffffffu)))) {
        *why = "code_shape";
        return 0;
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nengr; i++) {
            if (!t->engr[i].portable || t->engr[i].pad ||
                (i && t->engr[i - 1].portable >= t->engr[i].portable)) {
                *why = "engr_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nshgr; i++) {
            const join_shgr_rec *a = &t->shgr[i], *p = i ? &t->shgr[i - 1] : NULL;
            if (!a->container || !a->ship || (a->pad & 255u) > 1u ||
                (p && (p->container > a->container ||
                       (p->container == a->container &&
                        (p->ship > a->ship || (p->ship == a->ship && p->key >= a->key)))))) {
                *why = "shgr_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nbnds; i++) {
            if (!t->bnds[i].portable || t->bnds[i].pad ||
                (i && t->bnds[i - 1].portable >= t->bnds[i].portable)) {
                *why = "bnds_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nomgs; i++) {
            const join_omgs_rec *o = &t->omgs[i], *p = i ? &t->omgs[i - 1] : NULL;
            if (!o->portable || o->which > 1u || o->pad ||
                (p && (p->portable > o->portable || (p->portable == o->portable && p->which >= o->which)))) {
                *why = "omgs_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nresv; i++) {
            const join_resv_rec *a = &t->resv[i], *p = i ? &t->resv[i - 1] : NULL;
            if (!a->zone || !a->owner ||
                (p && (p->zone > a->zone ||
                       (p->zone == a->zone &&
                        (p->owner > a->owner || (p->owner == a->owner && p->index >= a->index)))))) {
                *why = "resv_shape";
                return 0;
            }
        }
    }
    if (version >= 13 && !join_solver_shape(t->pcsv, t->npcsv)) {
        *why = "pcsv_shape";
        return 0;
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nconn; i++) { /* CONN: keyed ends, sorted by (owner, id), each once */
            const join_conn_rec *a = &t->conn[i], *p = i ? &t->conn[i - 1] : NULL;
            if (!a->owner || !a->id || !a->peer_owner || !a->peer_id ||
                (p && (p->owner > a->owner || (p->owner == a->owner && p->id >= a->id)))) {
                *why = "conn_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nwarp;
             i++) { /* WARP: keyed sources, sorted by (portable, place), each once */
            const join_warp_rec *a = &t->warp[i], *p = i ? &t->warp[i - 1] : NULL;
            if (!a->portable || a->flags ||
                (p && (p->portable > a->portable || (p->portable == a->portable && p->index >= a->index)))) {
                *why = "warp_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nares;
             i++) { /* ARES: by portable ID, each once, known flags, no ID left in a bank */
            const join_ares_rec *a = &t->ares[i];
            uint64_t w0, w1;
            memcpy(&w0, a->bank[0], 8);
            memcpy(&w1, a->bank[1], 8);
            if (!a->portable || (a->flags & ~3u) || a->reserved || w0 || w1 ||
                (i && t->ares[i - 1].portable >= a->portable)) {
                *why = "ares_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nlstn;
             i++) { /* LSTN: sorted by (source, type, index), known kinds and flags */
            const join_lstn_rec *a = &t->lstn[i];
            if (!a->source || a->kind > 4u || (a->flags & ~1u) ||
                (i && join_lstn_cmp(&t->lstn[i - 1], a) >= 0)) {
                *why = "lstn_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nundk;
             i++) { /* UNDK: by portable ID, each once, known flags, the ID qword 0 in state */
            const join_undk_rec *a = &t->undk[i];
            uint64_t id;
            memcpy(&id, a->state + 8, 8);
            if (!a->portable || (a->flags & ~0x3fu) || a->reserved || id ||
                (i && t->undk[i - 1].portable >= a->portable)) {
                *why = "undk_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nsrcs;
             i++) { /* SRCS: by (kind, owner, script, index), each once, known kinds and flags */
            const join_srcs_rec *a = &t->srcs[i], *p = i ? &t->srcs[i - 1] : NULL;
            const int after = !p || p->kind < a->kind ||
                              (p->kind == a->kind &&
                               (p->owner < a->owner ||
                                (p->owner == a->owner && (p->script < a->script ||
                                                          (p->script == a->script && p->index < a->index)))));
            if (!a->kind || a->kind > 3u || !a->owner || (a->flags & ~1u) || a->reserved ||
                !(a->flags & 1u) != !!a->source || !after) {
                *why = "srcs_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ncuei; i++) { /* CUEI: by ordinal, each once, a runtime ID each */
            const join_cuei_rec *a = &t->cuei[i];
            if (!a->runtime || a->reserved || (i && t->cuei[i - 1].ordinal >= a->ordinal)) {
                *why = "cuei_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nanil; i++) { /* ANIL: by (portable, part, place), each once */
            const join_anil_rec *a = &t->anil[i], *p = i ? &t->anil[i - 1] : NULL;
            if (!a->portable || a->reserved || a->pad ||
                (p && (p->portable > a->portable ||
                       (p->portable == a->portable &&
                        (p->part > a->part || (p->part == a->part && p->place >= a->place)))))) {
                *why = "anil_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nbclk;
             i++) { /* BCLK: a person's note, in slot order, each slot in the table */
            const join_bclk_rec *r = &t->bclk[i];
            const uint32_t slot =
                    r->slot & 0x7fffffffu; /* the top bit: an observed note (session/join/join_world.h) */
            if (!r->id || slot >= BCLK_ENTRIES || (i && (r[-1].slot & 0x7fffffffu) >= slot)) {
                *why = "bclk_shape";
                return 0;
            }
        }
    }
    if (version >= 13 && !join_hwcf_shape(t->hwcf, t->nhwcf)) {
        *why = "hwcf_shape";
        return 0;
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nturt; i++) { /* TURT: by portable ID, each once */
            if (!t->turt[i].portable || (i && t->turt[i - 1].portable >= t->turt[i].portable)) {
                *why = "turt_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nsmov; i++) { /* SMOV: by portable ID, each once */
            if (!t->smov[i].portable || (i && t->smov[i - 1].portable >= t->smov[i].portable)) {
                *why = "smov_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nbayf; i++) { /* BAYF: by portable ID, each once, a flag byte */
            if (!t->bayf[i].portable || t->bayf[i].flag > 255u || t->bayf[i].pad ||
                (i && t->bayf[i - 1].portable >= t->bayf[i].portable)) {
                *why = "bayf_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ndefr;
             i++) { /* DEFR: in list order; a trade's arrival or a unit's return, nothing else set */
            const join_defr_rec *r = &t->defr[i];
            const int trade = r->flags == JOIN_DEFR_TRADE && r->cls == JOIN_DEFR_ARRIVED && !r->word &&
                              (r->seller || r->buyer);
            const int unit = r->flags == JOIN_DEFR_UNIT && r->cls == JOIN_DEFR_RETURN && !r->stamp &&
                             !r->seller && !r->buyer && !r->partner && !r->amount;
            if (!r->portable || !(trade || unit) || (i && r[-1].index >= r->index)) {
                *why = "defr_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ndkey; i++) { /* DKEY: by (container, key), each once */
            const join_dkey_rec *r = &t->dkey[i];
            if (!r->portable || (i && (r[-1].portable > r->portable ||
                                       (r[-1].portable == r->portable && r[-1].key >= r->key)))) {
                *why = "dkey_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nspwn;
             i++) { /* SPWN: by object, each once; a field or an area, nothing else set */
            const join_spwn_rec *r = &t->spwn[i];
            if (!r->portable || !r->region || !r->flags || r->flags & ~3u || r->pad ||
                (!(r->flags & 1u) && r->field) || (r->flags & 2u ? !r->sector : (r->sector || r->area)) ||
                (i && r[-1].portable >= r->portable)) {
                *why = "spwn_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nrefp;
             i++) { /* REFP: by container, which, ware; each once; hundredths in it */
            const join_refp_rec *r = &t->refp[i], *p = i ? r - 1 : NULL;
            if (!r->portable || !r->ware || r->which > 1u || r->pad ||
                (!(r->buy % 100) && !(r->sell % 100)) ||
                (p && (p->portable > r->portable ||
                       (p->portable == r->portable &&
                        (p->which > r->which || (p->which == r->which && p->ware >= r->ware)))))) {
                *why = "refp_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ndron;
             i++) { /* DRON: keyed containers, sorted, each once; modes below 0x40 */
            const join_dron_rec *r = &t->dron[i];
            if (!r->portable || r->pending[0] >= 0x40u || r->pending[1] >= 0x40u || r->pending[2] >= 0x40u ||
                r->user >= 0x40u || (i && t->dron[i - 1].portable >= r->portable)) {
                *why = "dron_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->ndoor; i++) { /* DOOR: keyed containers, sorted, each once */
            if (!t->door[i].portable || !t->door[i].flags || t->door[i].flags > 3u ||
                (i && t->door[i - 1].portable >= t->door[i].portable)) {
                *why = "door_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nkids;
             i++) { /* KIDS: by parent, bucket, index; a bucket's indices from 0 */
            const join_kids_rec *r = &t->kids[i], *p = i ? r - 1 : NULL;
            int same = p && p->parent == r->parent && p->bucket == r->bucket;
            if (!r->parent || !r->child || r->bucket >= 128u || r->index != (same ? p->index + 1u : 0u) ||
                (p && !same &&
                 (p->parent > r->parent || (p->parent == r->parent && p->bucket >= r->bucket)))) {
                *why = "kids_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nacct;
             i++) { /* ACCT: keyed containers, sorted, each once; never the default */
            if (!t->acct[i].portable || t->acct[i].account < 2u ||
                (i && t->acct[i - 1].portable >= t->acct[i].portable)) {
                *why = "acct_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nneed;
             i++) { /* NEED: a container's head, then its entries; sorted, each once */
            const join_need_rec *r = &t->need[i], *p = i ? r - 1 : NULL;
            int head = !p || p->portable != r->portable;
            if (!r->portable || r->which > 2u || r->pad || head != (r->which == 0u) ||
                (!r->which && (r->amount || r->flags > 7u || !r->ware)) ||
                (r->which && (r->flags || !r->ware)) ||
                (p && (p->portable > r->portable ||
                       (!head && (p->which > r->which || (p->which == r->which && p->ware >= r->ware)))))) {
                *why = "need_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->npmod; i++) { /* PMOD: keyed modules, sorted, each once */
            if (!t->pmod[i].portable || (i && t->pmod[i - 1].portable >= t->pmod[i].portable)) {
                *why = "pmod_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nsref; i++) { /* SREF: a rotation or a position, a position's rest 0 */
            const join_sref_rec *a = &t->sref[i];
            unsigned rest = 0;
            if (a->kind == 2u) {
                for (unsigned k = 16; k < 48u; k++) {
                    rest |= a->value[k];
                }
            }
            if ((a->kind != 1u && a->kind != 2u) || a->pad || rest) {
                *why = "sref_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nzref; i++) { /* ZREF: keyed zones, sorted, each once */
            const join_zref_rec *a = &t->zref[i], *p = i ? &t->zref[i - 1] : NULL;
            if (!a->zone || a->pad || (p && p->zone >= a->zone)) {
                *why = "zref_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nanis;
             i++) { /* ANIS: by (portable, part), each once; no stage, no first index */
            const join_anis_rec *a = &t->anis[i], *p = i ? &t->anis[i - 1] : NULL;
            if (!a->portable || a->stages > 64u || (!a->stages && a->first != UINT32_MAX) || a->w70 > 1u ||
                (p && (p->portable > a->portable || (p->portable == a->portable && p->part >= a->part)))) {
                *why = "anis_shape";
                return 0;
            }
        }
    }
    if (version >= 13) {
        for (uint32_t i = 0; i < t->nfobj;
             i++) { /* FOBJ: by (region, field, index), each once, the object 0 exactly when unmapped */
            const join_fobj_rec *a = &t->fobj[i];
            if (!a->region || (a->flags & ~1u) || a->reserved || !(a->flags & 1u) != !!a->object ||
                (i && join_fobj_cmp(&t->fobj[i - 1], a) >= 0)) {
                *why = "fobj_shape";
                return 0;
            }
        }
    }
    *why = "gate_header";
    if (t->gate.tick != tick || t->gate.game != game || t->gate.real != real || t->gate.slot != slot) {
        return 0;
    }
    unsigned char portable[16];
    *why = "portable_digest";
    if (!one_sum && (!join_portable(t, portable) || memcmp(portable, t->gate.portable, 16))) {
        return 0;
    }
    *why = "ok";
    return 1;
}
/* A join's package: one with one sum is none. */
static int join_package_parse(const unsigned char *data, size_t size, join_tables *t, const char **why) {
    if (join_package_has_one_sum(data, size)) {
        memset(t, 0, sizeof(*t));
        *why = "package_own";
        return 0;
    }
    return join_package_read(data, size, t, why);
}
/* A package another PC of this game made for these steps, with hashes or with one sum. */
static int join_package_parse_own(const unsigned char *data, size_t size, join_tables *t, const char **why) {
    return join_package_read(data, size, t, why);
}
#endif /* X4MP_RUST_JOIN */
