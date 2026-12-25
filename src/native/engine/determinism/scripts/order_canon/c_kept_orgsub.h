/* Order canon, kept C part: deterministic iteration order for JobEngine::OrganiseSubordinates's local
 * std::map<U::Job*, uint32_t> (base 9.00 RVA 0xeff400, hotfix 634655 RVA 0xeff520).
 *
 * Inside OrganiseSubordinates, GetMissingSubordinates populates a local Red-Black tree at [rbp - 0x19]
 * keyed by raw U::Job* heap pointers, then the loop at 0xeff560..0xeff7dc (634655: 0xeff680..0xeff8fc)
 * walks it in raw pointer order while assigning subordinate group indices, before freeing its node slabs
 * directly via [rbp + 0x1f] ([hdr + 0x38]) without any further key lookups.
 *
 * Detouring at the single loop entry (base 0xeff560, 634655 0xeff680, 8 RIP-free bytes -> resume
 * 0xeff568 / 0xeff688) relinks the local tree into a right-leaning chain ordered ascending by each job's
 * pre-computed 64-bit FNV-1a ID hash at [job + 0x08], breaking ties lexicographically by the MSVC
 * std::string job->id at [job + 0x10]. Verified byte-for-byte before patching, checked in oc_owned(),
 * and restored in oc_restore(). */

#define OC_ORGSUB_SITE X4_RVA_JOB_ENGINE_ORGANISE_SUBORDINATES_MAP_LOOP
#define OC_ORGSUB_BACK (OC_ORGSUB_SITE + 8u)
#define OC_ORGSUB_LEN 21u
#define OC_ORGSUB_SHA "1acdcc62bae50de3a362a530015e2cb9b491c379cebe1385f15cb88c3a42478a"
#define OC_ORGSUB_MAX_NODES 65536u
#define OC_STUB_ORGSUB 0x400u
#define OC_STUB_ORGSUB_SIZE 0x100u

typedef struct {
    unsigned char *node;
    uint64_t hash;
    uintptr_t job;
    int ok;
} oc_orgsub_item_t;

/* Decode an MSVC std::string at job + X4_OFF_JOB_ID safely via read_local: returns 1 on valid string
 * with its byte address in *data_out and length in *len_out (0..4096), else 0. */
static int oc_orgsub_job_id_span(uintptr_t job, uintptr_t *data_out, size_t *len_out) {
    if (!job || job > UINTPTR_MAX - (X4_OFF_JOB_ID + 0x20u)) {
        return 0;
    }
    unsigned char raw[0x20];
    if (!read_local((const unsigned char *)job + X4_OFF_JOB_ID, raw, sizeof(raw))) {
        return 0;
    }
    uint64_t size = 0, capacity = 0;
    memcpy(&size, raw + X4_OFF_STD_STRING_SIZE, 8);
    memcpy(&capacity, raw + X4_OFF_STD_STRING_CAPACITY, 8);
    if (size > 4096u || capacity < size) {
        return 0;
    }
    if (capacity < 16u) {
        *data_out = job + X4_OFF_JOB_ID;
    } else {
        uintptr_t ptr = 0;
        memcpy(&ptr, raw, 8);
        if (!ptr && size > 0) {
            return 0;
        }
        *data_out = ptr;
    }
    *len_out = (size_t)size;
    return 1;
}

/* Lexicographic comparison of two U::Job IDs (MSVC std::string, SSO and heap) via guarded reads. */
static int oc_orgsub_cmp_id(uintptr_t job_a, uintptr_t job_b) {
    uintptr_t data_a = 0, data_b = 0;
    size_t len_a = 0, len_b = 0;
    const int ok_a = oc_orgsub_job_id_span(job_a, &data_a, &len_a);
    const int ok_b = oc_orgsub_job_id_span(job_b, &data_b, &len_b);
    if (ok_a != ok_b) {
        return ok_a > ok_b ? -1 : 1;
    }
    if (!ok_a) {
        return 0;
    }
    const size_t common = len_a < len_b ? len_a : len_b;
    size_t off = 0;
    while (off < common) {
        unsigned char ba[256], bb[256];
        const size_t chunk = common - off < sizeof(ba) ? common - off : sizeof(ba);
        const int ra = read_local((const unsigned char *)data_a + off, ba, chunk);
        const int rb = read_local((const unsigned char *)data_b + off, bb, chunk);
        if (ra != rb) {
            return ra > rb ? -1 : 1;
        }
        if (!ra) {
            return 0;
        }
        const int c = memcmp(ba, bb, chunk);
        if (c != 0) {
            return c < 0 ? -1 : 1;
        }
        off += chunk;
    }
    if (len_a != len_b) {
        return len_a < len_b ? -1 : 1;
    }
    return 0;
}

static int oc_orgsub_cmp(const void *pa, const void *pb) {
    const oc_orgsub_item_t *a = (const oc_orgsub_item_t *)pa;
    const oc_orgsub_item_t *b = (const oc_orgsub_item_t *)pb;
    if (a->ok != b->ok) {
        return a->ok > b->ok ? -1 : 1;
    }
    if (a->hash != b->hash) {
        return a->hash < b->hash ? -1 : 1;
    }
    if (a->ok && a->job != b->job) {
        const int c = oc_orgsub_cmp_id(a->job, b->job);
        if (c != 0) {
            return c;
        }
    }
    if (a->job != b->job) {
        return a->job < b->job ? -1 : 1;
    }
    return 0;
}

/* Walk an X4 RB-tree in-order and relink it as a right-leaning chain ordered ascending by
 * (job->id_hash, job->id). Fails closed (leaves the tree untouched) on any unexpected link. */
static void oc_orgsub_canon_map(void *map_hdr) {
    if (oc_mode != OC_CANONICAL || !map_hdr) {
        return;
    }
    InterlockedIncrement64(&oc_orgsub_calls);
    unsigned char *hdr = (unsigned char *)map_hdr;
    unsigned char *first = NULL;
    uint64_t count = 0;
    if (!read_local(hdr + 0x20, &first, 8) || !read_local(hdr + 0x28, &count, 8)) {
        return;
    }
    if (count < 2 || count > OC_ORGSUB_MAX_NODES || !first || first == hdr) {
        return;
    }
    oc_orgsub_item_t stack_buf[64];
    oc_orgsub_item_t *items = stack_buf;
    if (count > 64) {
        items = (oc_orgsub_item_t *)malloc((size_t)count * sizeof(*items));
        if (!items) {
            return;
        }
    }
    uint64_t n = 0;
    unsigned char *cur = first;
    int valid = 1;
    while (cur != hdr && n < count) {
        uintptr_t job = 0;
        if (!read_local(cur + 0x20, &job, 8)) {
            valid = 0;
            break;
        }
        uint64_t hash = 0;
        const int ok = job != 0 && job <= UINTPTR_MAX - (X4_OFF_JOB_ID_HASH + 8u) &&
                       read_local((const unsigned char *)job + X4_OFF_JOB_ID_HASH, &hash, 8);
        items[n].node = cur;
        items[n].hash = hash;
        items[n].job = job;
        items[n].ok = ok;
        n++;
        /* Exact X4 RB-tree successor walk (mirrors 0xeff78a..0xeff7d6). */
        unsigned char *right = NULL;
        if (!read_local(cur + 0x10, &right, 8)) {
            valid = 0;
            break;
        }
        if (right) {
            unsigned char *next = right;
            unsigned steps = 0;
            for (;;) {
                unsigned char *left = NULL;
                if (!read_local(next + 0x08, &left, 8)) {
                    valid = 0;
                    break;
                }
                if (!left) {
                    break;
                }
                next = left;
                if (++steps > OC_ORGSUB_MAX_NODES) {
                    valid = 0;
                    break;
                }
            }
            if (!valid) {
                break;
            }
            cur = next;
        } else {
            unsigned char *child = cur;
            unsigned char *parent = NULL;
            unsigned steps = 0;
            if (!read_local(child, &parent, 8) || !parent) {
                valid = 0;
                break;
            }
            for (;;) {
                unsigned char *pleft = NULL;
                if (!read_local(parent + 0x08, &pleft, 8)) {
                    valid = 0;
                    break;
                }
                if (pleft == child) {
                    break;
                }
                child = parent;
                if (!read_local(child, &parent, 8) || !parent) {
                    valid = 0;
                    break;
                }
                if (++steps > OC_ORGSUB_MAX_NODES) {
                    valid = 0;
                    break;
                }
            }
            if (!valid) {
                break;
            }
            cur = parent;
        }
    }
    if (valid && n == count && cur == hdr) {
        qsort(items, (size_t)n, sizeof(*items), oc_orgsub_cmp);
        for (uint64_t i = 0; i < n; i++) {
            unsigned char *node = items[i].node;
            unsigned char *parent = i > 0 ? items[i - 1].node : hdr;
            unsigned char *right = (i + 1 < n) ? items[i + 1].node : NULL;
            unsigned char *left = NULL;
            memcpy(node + 0x00, &parent, 8);
            memcpy(node + 0x08, &left, 8);
            memcpy(node + 0x10, &right, 8);
        }
        unsigned char *head = items[0].node;
        memcpy(hdr + 0x08, &head, 8);
        memcpy(hdr + 0x20, &head, 8);
    }
    if (items != stack_buf) {
        free(items);
    }
}

static void oc_orgsub_fill_orig5(unsigned char orig[5]) {
    orig[0] = 0x48;
    orig[1] = 0x8b;
    orig[2] = 0x5d;
    orig[3] = 0x07;
    orig[4] = 0x48;
}

static int oc_orgsub_tail_ok(const unsigned char *b) {
    return b[5] == 0x8d && b[6] == 0x45 && b[7] == 0xe7 && b[8] == 0x4c && b[9] == 0x8b && b[10] == 0x4d &&
           b[11] == 0x97 && b[12] == 0x48 && b[13] == 0x3b && b[14] == 0xd8 && b[15] == 0x0f &&
           b[16] == 0x84 && b[17] == 0x67 && b[18] == 0x02 && b[19] == 0x00 && b[20] == 0x00;
}

static int32_t oc_orgsub_rel(void) {
    return (int32_t)((intptr_t)(oc_page + OC_STUB_ORGSUB) - (intptr_t)(X4P(OC_ORGSUB_SITE) + 5));
}

/* 0 original, 1 ours (jmp rel32 to stub + intact tail), -1 anything else. */
static int oc_orgsub_site_state(void) {
    unsigned char now[OC_ORGSUB_LEN], orig5[5];
    if (!read_local(X4P(OC_ORGSUB_SITE), now, OC_ORGSUB_LEN) || !oc_orgsub_tail_ok(now)) {
        return -1;
    }
    oc_orgsub_fill_orig5(orig5);
    if (!memcmp(now, orig5, 5)) {
        return hash_ok(X4P(OC_ORGSUB_SITE), OC_ORGSUB_LEN, OC_ORGSUB_SHA) ? 0 : -1;
    }
    if (oc_page && now[0] == 0xe9) {
        int32_t d = 0;
        memcpy(&d, now + 1, 4);
        if (d == oc_orgsub_rel()) {
            return 1;
        }
    }
    return -1;
}

/* Emit the OrganiseSubordinates detour stub (at oc_page + OC_STUB_ORGSUB, 0x100 bytes).
 * Preserves rcx, rdx, r8..r11 and xmm0..xmm5; calls oc_orgsub_canon_map(rbp - 0x19); then executes
 * the replaced mov rbx, [rbp + 7]; lea rax, [rbp - 0x19] and jumps to OC_ORGSUB_BACK. */
static void oc_orgsub_write_stub(unsigned char *p, const void *back) {
    const unsigned slot_helper = 0xe8u;
    const unsigned slot_back = 0xf0u;
    void *helper = (void *)oc_orgsub_canon_map;
    unsigned n = 0;
    int32_t d;
    memset(p, 0xcc, OC_STUB_ORGSUB_SIZE);
    /* push rcx; push rdx; push r8; push r9; push r10; push r11 (6 pushes = 48B; rsp stays 0 mod 16). */
    p[n++] = 0x51;
    p[n++] = 0x52;
    p[n++] = 0x41;
    p[n++] = 0x50;
    p[n++] = 0x41;
    p[n++] = 0x51;
    p[n++] = 0x41;
    p[n++] = 0x52;
    p[n++] = 0x41;
    p[n++] = 0x53;
    /* sub rsp, 0x80 (32B shadow + 96B xmm0..xmm5 -> rsp stays 0 mod 16). */
    p[n++] = 0x48;
    p[n++] = 0x81;
    p[n++] = 0xec;
    p[n++] = 0x80;
    p[n++] = 0x00;
    p[n++] = 0x00;
    p[n++] = 0x00;
    /* movups [rsp + 0x20..0x70], xmm0..xmm5 */
    for (unsigned r = 0; r <= 5; r++) {
        p[n++] = 0x0f;
        p[n++] = 0x11;
        p[n++] = (unsigned char)(0x44u + (r << 3));
        p[n++] = 0x24;
        p[n++] = (unsigned char)(0x20u + r * 0x10u);
    }
    /* lea rcx, [rbp - 0x19] */
    p[n++] = 0x48;
    p[n++] = 0x8d;
    p[n++] = 0x4d;
    p[n++] = 0xe7;
    /* call [rip + slot_helper] */
    p[n++] = 0xff;
    p[n++] = 0x15;
    d = (int32_t)(slot_helper - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4;
    /* movups xmm0..xmm5, [rsp + 0x20..0x70] */
    for (unsigned r = 0; r <= 5; r++) {
        p[n++] = 0x0f;
        p[n++] = 0x10;
        p[n++] = (unsigned char)(0x44u + (r << 3));
        p[n++] = 0x24;
        p[n++] = (unsigned char)(0x20u + r * 0x10u);
    }
    /* add rsp, 0x80 */
    p[n++] = 0x48;
    p[n++] = 0x81;
    p[n++] = 0xc4;
    p[n++] = 0x80;
    p[n++] = 0x00;
    p[n++] = 0x00;
    p[n++] = 0x00;
    /* pop r11; pop r10; pop r9; pop r8; pop rdx; pop rcx */
    p[n++] = 0x41;
    p[n++] = 0x5b;
    p[n++] = 0x41;
    p[n++] = 0x5a;
    p[n++] = 0x41;
    p[n++] = 0x59;
    p[n++] = 0x41;
    p[n++] = 0x58;
    p[n++] = 0x5a;
    p[n++] = 0x59;
    /* Replaced instructions: mov rbx, [rbp + 7]; lea rax, [rbp - 0x19] */
    p[n++] = 0x48;
    p[n++] = 0x8b;
    p[n++] = 0x5d;
    p[n++] = 0x07;
    p[n++] = 0x48;
    p[n++] = 0x8d;
    p[n++] = 0x45;
    p[n++] = 0xe7;
    /* jmp [rip + slot_back] */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(slot_back - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4;
    memcpy(p + slot_helper, &helper, 8);
    memcpy(p + slot_back, &back, 8);
}

static void oc_orgsub_write_code(void) {
    oc_orgsub_write_stub(oc_page + OC_STUB_ORGSUB, X4P(OC_ORGSUB_BACK));
}

static void oc_orgsub_arm(void) {
    if (!oc_page || oc_orgsub_site_state() != 0) {
        return;
    }
    unsigned char orig5[5], patch[5];
    oc_orgsub_fill_orig5(orig5);
    const int32_t rel = oc_orgsub_rel();
    patch[0] = 0xe9;
    memcpy(patch + 1, &rel, 4);
    if (view_cas_bytes(OC_ORGSUB_SITE, orig5, patch, 5)) {
        oc_orgsub_done = 1u;
    }
}

static int oc_orgsub_owned(void) {
    if (!oc_orgsub_done) {
        return 1;
    }
    if (oc_orgsub_site_state() != 1) {
        return 0;
    }
    unsigned char expected[OC_STUB_ORGSUB_SIZE];
    oc_orgsub_write_stub(expected, X4P(OC_ORGSUB_BACK));
    return memcmp(oc_page + OC_STUB_ORGSUB, expected, OC_STUB_ORGSUB_SIZE) == 0;
}

static void oc_orgsub_restore(void) {
    if (!oc_orgsub_done) {
        return;
    }
    if (oc_orgsub_site_state() == 1) {
        unsigned char orig5[5], now[5];
        oc_orgsub_fill_orig5(orig5);
        memcpy(now, X4P(OC_ORGSUB_SITE), 5);
        if (view_cas_bytes(OC_ORGSUB_SITE, now, orig5, 5)) {
            oc_orgsub_done = 0u;
        }
    }
}
