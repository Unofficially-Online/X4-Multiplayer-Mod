/* Order canon, kept C part: deterministic iteration order for Galaxy::PatchUniverse's local
 * std::set<U::Component*> (base 9.00 RVA 0x3e5d50, hotfix 634655 RVA 0x3e5e70).
 *
 * Inside PatchUniverse, two post-patch loops walk a local Red-Black tree (rbp - 0x70) whose keys are
 * raw U::Component* heap pointers:
 *   Loop 1 (0x3e626b..0x3e630c): calls 0x8e2c50, vtable[+0x1260], vtable[+0x1210], 0x3d3170 on each
 *     component, creating and destroying hundreds of shared-pool runtime IDs during phase=load.
 *   Loop 2 (0x3e6315..0x3e6376): calls vtable[+0x1568] on each component.
 *   Cleanup (0x3e640a..0x3e6448): frees the tree's node slabs via [rbp - 0x38] without key lookups.
 *
 * Because the tree is keyed by heap address, clients traverse it in different orders, permuting
 * shared runtime IDs and component initialization state before tick 1. Detouring at the single entry
 * to both loops (base 0x3e626b, 634655 0x3e638b, 8 replaced bytes -> resume 0x3e6273 / 0x3e6393)
 * relinks the local tree into a right-leaning chain ordered by ascending Component::runtime_id
 * (every component in the set was created before this point, with identical runtime IDs across peers).
 * Verified byte-for-byte before patching, checked in oc_owned(), and restored in oc_restore(). */

#define OC_PATCH_SITE 0x3e626bu
#define OC_PATCH_BACK 0x3e6273u
#define OC_PATCH_LEN 17u
#define OC_PATCH_MAX_NODES 65536u
#define OC_STUB_PATCH 0x300u
#define OC_STUB_PATCH_SIZE 0x100u

static unsigned oc_patch_done;

typedef struct {
    unsigned char *node;
    uint64_t rid;
    uintptr_t comp;
    int ok;
} oc_patch_item_t;

static int oc_patch_cmp(const void *pa, const void *pb) {
    const oc_patch_item_t *a = (const oc_patch_item_t *)pa;
    const oc_patch_item_t *b = (const oc_patch_item_t *)pb;
    if (a->ok != b->ok) {
        return a->ok > b->ok ? -1 : 1;
    }
    if (a->rid != b->rid) {
        return a->rid < b->rid ? -1 : 1;
    }
    if (a->comp != b->comp) {
        return a->comp < b->comp ? -1 : 1;
    }
    return 0;
}

/* Walk an X4 RB-tree in-order and relink it as a right-leaning chain ordered by Component::runtime_id.
 * The local set at PatchUniverse (rbp - 0x70) is never searched after 0x3e626b and is freed by its
 * slab list at [hdr + 0x38]. Fails closed (leaves the tree untouched) on any unexpected link. */
static void oc_patch_canon_set(void *set_hdr) {
    if (oc_mode != OC_CANONICAL || !set_hdr) {
        return;
    }
    unsigned char *hdr = (unsigned char *)set_hdr;
    unsigned char *first = NULL;
    uint64_t count = 0;
    if (!read_local(hdr + 0x20, &first, 8) || !read_local(hdr + 0x28, &count, 8)) {
        return;
    }
    if (count < 2 || count > OC_PATCH_MAX_NODES || !first || first == hdr) {
        return;
    }
    oc_patch_item_t stack_buf[256];
    oc_patch_item_t *items = stack_buf;
    if (count > 256) {
        items = (oc_patch_item_t *)malloc((size_t)count * sizeof(*items));
        if (!items) {
            return;
        }
    }
    uint64_t n = 0;
    unsigned char *cur = first;
    int valid = 1;
    while (cur != hdr && n < count) {
        uintptr_t comp = 0;
        if (!read_local(cur + 0x20, &comp, 8)) {
            valid = 0;
            break;
        }
        uint64_t rid = 0;
        const int ok = comp != 0 && read_local((const unsigned char *)comp + 8, &rid, 8) && rid != 0;
        items[n].node = cur;
        items[n].rid = rid;
        items[n].comp = comp;
        items[n].ok = ok;
        n++;
        /* Exact X4 RB-tree successor walk (mirrors 0x3e62b8..0x3e6306). */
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
                if (++steps > OC_PATCH_MAX_NODES) {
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
                if (++steps > OC_PATCH_MAX_NODES) {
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
        qsort(items, (size_t)n, sizeof(*items), oc_patch_cmp);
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

static void oc_patch_fill_orig5(unsigned char orig[5]) {
    orig[0] = 0x48;
    orig[1] = 0x8b;
    orig[2] = 0x7d;
    orig[3] = 0xb0;
    orig[4] = 0x48;
}

static int oc_patch_tail_ok(const unsigned char *b) {
    return b[5] == 0x8d && b[6] == 0x45 && b[7] == 0x90 && b[8] == 0x48 && b[9] == 0x3b && b[10] == 0xf8 &&
           b[11] == 0x0f && b[12] == 0x84 && b[13] == 0x99 && b[14] == 0x00 && b[15] == 0x00 && b[16] == 0x00;
}

static int32_t oc_patch_rel(void) {
    return (int32_t)((intptr_t)(oc_page + OC_STUB_PATCH) - (intptr_t)(X4P(OC_PATCH_SITE) + 5));
}

/* 0 original, 1 ours (jmp rel32 to stub + intact tail), -1 anything else. */
static int oc_patch_site_state(void) {
    unsigned char now[OC_PATCH_LEN], orig5[5];
    if (!read_local(X4P(OC_PATCH_SITE), now, OC_PATCH_LEN) || !oc_patch_tail_ok(now)) {
        return -1;
    }
    oc_patch_fill_orig5(orig5);
    if (!memcmp(now, orig5, 5)) {
        return 0;
    }
    if (oc_page && now[0] == 0xe9) {
        int32_t d = 0;
        memcpy(&d, now + 1, 4);
        if (d == oc_patch_rel()) {
            return 1;
        }
    }
    return -1;
}

/* Emit the PatchUniverse detour stub (at oc_page + OC_STUB_PATCH, 0x100 bytes).
 * Preserves rcx, rdx, r8..r11 and xmm0..xmm5; calls oc_patch_canon_set(rbp - 0x70); then executes the
 * replaced mov rdi, [rbp - 0x50]; lea rax, [rbp - 0x70] and jumps to OC_PATCH_BACK. */
static void oc_patch_write_stub(unsigned char *p, const void *back) {
    const unsigned slot_helper = 0xe8u;
    const unsigned slot_back = 0xf0u;
    void *helper = (void *)oc_patch_canon_set;
    unsigned n = 0;
    int32_t d;
    memset(p, 0xcc, OC_STUB_PATCH_SIZE);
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
    /* lea rcx, [rbp - 0x70] */
    p[n++] = 0x48;
    p[n++] = 0x8d;
    p[n++] = 0x4d;
    p[n++] = 0x90;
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
    /* Replaced instructions: mov rdi, [rbp - 0x50]; lea rax, [rbp - 0x70] */
    p[n++] = 0x48;
    p[n++] = 0x8b;
    p[n++] = 0x7d;
    p[n++] = 0xb0;
    p[n++] = 0x48;
    p[n++] = 0x8d;
    p[n++] = 0x45;
    p[n++] = 0x90;
    /* jmp [rip + slot_back] */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(slot_back - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4;
    memcpy(p + slot_helper, &helper, 8);
    memcpy(p + slot_back, &back, 8);
}

static void oc_patch_write_code(void) {
    oc_patch_write_stub(oc_page + OC_STUB_PATCH, X4P(OC_PATCH_BACK));
}

static void oc_patch_arm(void) {
    if (!oc_page || oc_patch_site_state() != 0) {
        return;
    }
    unsigned char orig5[5], patch[5];
    oc_patch_fill_orig5(orig5);
    const int32_t rel = oc_patch_rel();
    patch[0] = 0xe9;
    memcpy(patch + 1, &rel, 4);
    if (view_cas_bytes(OC_PATCH_SITE, orig5, patch, 5)) {
        oc_patch_done = 1u;
    }
}

static int oc_patch_owned(void) {
    if (!oc_patch_done) {
        return 1;
    }
    if (oc_patch_site_state() != 1) {
        return 0;
    }
    unsigned char expected[OC_STUB_PATCH_SIZE];
    oc_patch_write_stub(expected, X4P(OC_PATCH_BACK));
    return memcmp(oc_page + OC_STUB_PATCH, expected, OC_STUB_PATCH_SIZE) == 0;
}

static void oc_patch_restore(void) {
    if (!oc_patch_done) {
        return;
    }
    if (oc_patch_site_state() == 1) {
        unsigned char orig5[5], now[5];
        oc_patch_fill_orig5(orig5);
        memcpy(now, X4P(OC_PATCH_SITE), 5);
        if (view_cas_bytes(OC_PATCH_SITE, now, orig5, 5)) {
            oc_patch_done = 0u;
        }
    }
}
