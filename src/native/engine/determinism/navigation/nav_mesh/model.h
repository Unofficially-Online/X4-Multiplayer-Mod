/* Nav meshes, part: the release model (pure; tested). */

/* ---- The release model ---- */

/* The model's hash in the receipt, with the 'pose' and 'agreed' bits. */
static uint32_t nmesh_model_hash(void) {
    const uint32_t *f = &nmesh_model.base_us;
    uint64_t h = 0xcbf29ce484222325ull;
    for (unsigned i = 0; i < sizeof(nmesh_model) / sizeof(uint32_t); i++) {
        h = nmesh_fnv(h, f[i]);
    }
    if (nmesh_pose_sim) {
        h = nmesh_fnv(h, 0x65736f70u); /* 'pose': the gather reads simulation poses */
    }
    if (nmesh_agreed) {
        h = nmesh_fnv(h, 0x64726761u); /* 'agrd': released when every client built it */
    }
    if (nmesh_agreed == NMESH_APART) {
        h = nmesh_fnv(h, 0x74727061u); /* 'aprt': or has nothing of its step */
    }
    return (uint32_t)(h ^ (h >> 32));
}
/* 'base:geom:tile:safety:kmin:kmax:sync:coalesce[:pair]' (decimal; no pair: 0); 0 refused. */
static int nmesh_model_parse(const char *text, size_t length, nmesh_model_t *out) {
    uint32_t v[9];
    unsigned n = 0;
    size_t i = 0;
    if (!text || !length || length > 180) {
        return 0;
    }
    while (i < length && n < 9) {
        uint64_t x = 0;
        size_t from = i;
        while (i < length && text[i] >= '0' && text[i] <= '9') {
            x = x * 10u + (uint64_t)(text[i] - '0');
            if (x > 0xffffffffull) {
                return 0;
            }
            i++;
        }
        if (i == from) {
            return 0;
        }
        v[n++] = (uint32_t)x;
        if (i < length) {
            if (text[i] != ':') {
                return 0;
            }
            i++;
            if (i == length) {
                return 0;
            }
        }
    }
    if ((n != 8 && n != 9) || i != length || v[3] < 100u || v[3] > 1000u || v[4] > v[5] || v[5] > 100000u ||
        v[7] > 1u) {
        return 0;
    }
    out->base_us = v[0];
    out->geom_us = v[1];
    out->tile_us = v[2];
    out->safety_pct = v[3];
    out->kmin = v[4];
    out->kmax = v[5];
    out->sync_us = v[6];
    out->coalesce = v[7];
    out->pair_us = n == 9 ? v[8] : 0u;
    return 1;
}
/* Saturating multiply and add. */
static uint64_t nmesh_mul_sat(uint64_t a, uint64_t b) {
    return a && b > UINT64_MAX / a ? UINT64_MAX : a * b;
}
static uint64_t nmesh_add_sat(uint64_t a, uint64_t b) {
    return a > UINT64_MAX - b ? UINT64_MAX : a + b;
}
/* The build's estimate from its snapshot: its parts, and the tile grid of the gathered bounds (half extents
 * +0, centre +0x10) at the config's tile size (+4, cells) and cell size (+0xc); a rebuild's tiles under its
 * boxes. */
static void nmesh_estimate(const unsigned char *list, const unsigned char *bounds,
                           const unsigned char *config) {
    uint64_t begin = 0, end = 0;
    memcpy(&begin, list, 8);
    memcpy(&end, list + 8, 8);
    nmesh_b.geoms = end >= begin ? (end - begin) / X4_NAV_MESH_GATHER_PART_SIZE : 0;
    float e[4];
    int ts = 0;
    float cs = 0;
    memcpy(e, bounds, 16);
    memcpy(&ts, config + 4, 4);
    memcpy(&cs, config + X4_OFF_NAV_CONFIG_CELL_SIZE, 4);
    uint64_t tx = 0, tz = 0;
    if (ts > 0 && cs > 0 && isfinite(e[0]) && isfinite(e[2]) && e[0] >= 0 && e[2] >= 0) {
        const float w = 2.0f * e[0] / cs + 0.5f, d = 2.0f * e[2] / cs + 0.5f;
        if (w < 1e8f && d < 1e8f) {
            tx = ((uint64_t)w + (uint64_t)ts - 1u) / (uint64_t)ts;
            tz = ((uint64_t)d + (uint64_t)ts - 1u) / (uint64_t)ts;
        }
    }
    uint64_t tiles = tx * tz;
    if (nmesh_b.kind == NMESH_K_REGENERATE && nmesh_b.members && ts > 0 && cs > 0) {
        const float tw = (float)ts * cs;
        uint64_t sum = 0;
        for (unsigned m = 0; m < nmesh_b.members; m++) {
            const float fx = (nmesh_b.hi[m][0] - nmesh_b.lo[m][0]) / tw,
                        fz = (nmesh_b.hi[m][1] - nmesh_b.lo[m][1]) / tw;
            uint64_t nx = fx < 1e6f ? (uint64_t)fx + 2u : tx, nz = fz < 1e6f ? (uint64_t)fz + 2u : tz;
            if (tx && nx > tx) {
                nx = tx;
            }
            if (tz && nz > tz) {
                nz = tz;
            }
            sum += nx * nz;
        }
        if (sum < tiles || !tiles) {
            tiles = sum;
        }
    }
    nmesh_b.tiles_est = tiles;
    /* Saturating: a broken object's tile or part count makes a long K (kmax), never a short wrapped one. */
    const uint64_t g = nmesh_b.geoms, m = nmesh_model.pair_us;
    uint64_t est = nmesh_add_sat(nmesh_model.base_us, nmesh_mul_sat(nmesh_model.geom_us, g));
    est = nmesh_add_sat(est, nmesh_mul_sat(nmesh_model.tile_us, tiles));
    nmesh_b.est_us = nmesh_add_sat(est, nmesh_mul_sat(nmesh_mul_sat(m, tiles), g));
}
/* 'async', under the lock: the build's K from its snapshot. */
static uint64_t nmesh_k_locked(void) {
    if (nmesh_win_on && nmesh_b.take >= nmesh_win_from && nmesh_b.take <= nmesh_win_until) {
        return 0;
    }
    if (nmesh_b.est_us <= nmesh_model.sync_us) {
        return 0;
    }
    const uint64_t tick_us = gate_tick_hz ? 1000000u / gate_tick_hz : 16667u;
    const uint64_t scaled = nmesh_mul_sat(nmesh_b.est_us, nmesh_model.safety_pct) / 100u;
    uint64_t k = scaled / tick_us + (scaled % tick_us ? 1u : 0u);
    if (k < nmesh_model.kmin) {
        k = nmesh_model.kmin;
    }
    if (k > nmesh_model.kmax) {
        k = nmesh_model.kmax;
    }
    return k;
}
