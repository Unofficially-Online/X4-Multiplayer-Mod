/* X4 code patches: one object type for every place the gate writes in X4's code (convention section 5b).
 * A site is aimed from its fact (x4_site): its X4 bytes and ours are built once per aim, so install, state,
 * restore and the original-bytes view are the same byte operations for every kind. A site is written only
 * while it holds X4's bytes, and put back only while it holds ours. Installed sites are kept in one list, so
 * a fingerprint over X4's code can read them as X4's original bytes (x4_patch_read_original).
 * Limits: bytes across two 16-byte blocks are two writes; another thread can run the code in between. */

/* ---- Writing X4's code ---- */

#define X4_JMP_SHORT 0xebu /* jmp rel8's first byte */
/* Writes n bytes at rva by compare-and-swap of each aligned 16-byte block they touch; every byte must hold
 * `expected` first. When a later block fails, the blocks already written are put back. 1 when all are
 * written. A span inside one memory page is made writable once, so its blocks are written back to back. */
static int x4_code_compare_and_swap(unsigned rva, const unsigned char *expected, const unsigned char *value,
                                    unsigned n) {
    rva = (unsigned)x4_rva(rva); /* the running build's own: its blocks are not always 9.00's */
    unsigned first = rva & ~15u, last = (rva + n - 1) & ~15u, done = 0;
    DWORD span_old = 0, span_ignored;
    unsigned char *const from = X4_OWN(image, first), *const to = X4_OWN(image, last);
    const int span = last != first && ((uintptr_t)from >> 12) == ((uintptr_t)to >> 12) &&
                     VirtualProtect(from, last + 16 - first, PAGE_EXECUTE_READWRITE, &span_old) != 0;
    for (unsigned block = first; block <= last; block += 16) {
        unsigned char *p = X4_OWN(image, block);
        DWORD old = PAGE_EXECUTE_READWRITE, ignored;
        int ok = span || VirtualProtect(p, 16, PAGE_EXECUTE_READWRITE, &old) != 0;
        if (ok) {
            unsigned __int128 current, desired;
            memcpy(&current, (const void *)p, 16);
            desired = current;
            for (unsigned i = 0; i < 16; i++) {
                unsigned at = block + i;
                if (at < rva || at >= rva + n) {
                    continue;
                }
                if (((unsigned char *)&current)[i] != expected[at - rva]) {
                    ok = 0;
                }
                ((unsigned char *)&desired)[i] = value[at - rva];
            }
            if (ok) {
                ok = __sync_val_compare_and_swap((unsigned __int128 *)p, current, desired) == current;
            }
            if (!span) {
                VirtualProtect(p, 16, old, &ignored);
                FlushInstructionCache(GetCurrentProcess(), p, 16);
            }
        }
        if (!ok) {
            for (unsigned back = first; back < block; back += 16) {
                unsigned char *q = X4_OWN(image, back);
                DWORD o2, i2;
                if (!VirtualProtect(q, 16, PAGE_EXECUTE_READWRITE, &o2)) {
                    continue;
                }
                unsigned __int128 c2, d2;
                memcpy(&c2, (const void *)q, 16);
                d2 = c2;
                for (unsigned i = 0; i < 16; i++) {
                    unsigned at = back + i;
                    if (at >= rva && at < rva + n) {
                        ((unsigned char *)&d2)[i] = expected[at - rva];
                    }
                }
                __sync_val_compare_and_swap((unsigned __int128 *)q, c2, d2);
                VirtualProtect(q, 16, o2, &i2);
                FlushInstructionCache(GetCurrentProcess(), q, 16);
            }
            if (span) {
                VirtualProtect(from, last + 16 - first, span_old, &span_ignored);
                FlushInstructionCache(GetCurrentProcess(), from, last + 16 - first);
            }
            return 0;
        }
        ++done;
    }
    if (span) {
        VirtualProtect(from, last + 16 - first, span_old, &span_ignored);
        FlushInstructionCache(GetCurrentProcess(), from, last + 16 - first);
    }
    return done == ((last - first) / 16 + 1);
}
/* The old name, used by the modules not converted yet (they declare it themselves). */
static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n) {
    return x4_code_compare_and_swap(rva, expected, value, n);
}

/* ---- Patch sites ---- */

/* How a site's bytes go in. Only X4_WRITE_BLOCKS is implemented yet; the others come with the first module
 * that writes that way (5b). */
typedef enum {
    X4_WRITE_BLOCKS, /* compare-and-swap of each aligned 16-byte block (x4_code_compare_and_swap) */
    X4_WRITE_ONE_BLOCK, /* the same, refused when the bytes cross a block */
    X4_WRITE_WORD, /* one interlocked compare-exchange of 2, 4 or 8 bytes */
    X4_WRITE_FROZEN, /* other threads suspended, none inside the bytes, then the blocks */
    X4_WRITE_SELF_JUMP, /* a jump to itself first, then the far block, then the near one */
    X4_WRITE_QUIET, /* a plain write; the caller guarantees nothing runs there */
} x4_patch_write;
typedef enum {
    X4_MEMORY_CODE, /* flushed after a write; hidden from fingerprints while installed */
    X4_MEMORY_DATA, /* never flushed, never hidden */
} x4_patch_memory;
/* x4_patch_state's answers. */
enum {
    X4_PATCH_FOREIGN = -1, /* anything else: someone else's bytes, or unreadable */
    X4_PATCH_X4 = 0, /* X4's bytes */
    X4_PATCH_OURS = 1, /* ours */
};
#define X4_PATCH_BYTES 16u /* the most bytes one site compares */

typedef struct x4_patch_site {
    const x4_site *site; /* the fact */
    const char *owner; /* the module's name: logs, the registry */
    unsigned char *base; /* the image written: NULL, X4's (the only one supported yet) */
    uint32_t at; /* the first byte compared, a 9.00 RVA */
    uint8_t length; /* bytes compared, 1..X4_PATCH_BYTES */
    uint8_t skip; /* leading bytes compared, never written (a load's opcode and ModRM) */
    uint8_t write; /* x4_patch_write */
    uint8_t memory; /* x4_patch_memory */
    uint8_t aimed; /* ours is built (aimed at a target) */
    uint8_t installed; /* ours went in and were not taken back */
    unsigned char original[X4_PATCH_BYTES]; /* X4's bytes in the running build */
    unsigned char ours[X4_PATCH_BYTES]; /* our bytes now */
    struct x4_patch_site *next; /* the list of installed sites */
} x4_patch_site;

static x4_patch_site *x4_patches_installed;

/* ---- Aiming: a site's bytes from its fact and our target (nothing is written) ---- */

/* The rel32 from the end of a site's instruction to `to`. */
static int32_t x4_patch_displacement(const x4_patch_site *site, const unsigned char *to) {
    return (int32_t)((intptr_t)to - (intptr_t)(X4P(site->at + site->length)));
}
/* What every kind shares: the fact, the owner, the span. The installed state and list link are kept. 0, and
 * an empty span that every call refuses, when the fact is of another kind or another length. */
static int x4_patch_aim_span(x4_patch_site *site, const x4_site *fact, const char *owner, unsigned kind,
                             unsigned length, unsigned skip) {
    const int fits = fact->kind == kind && (!fact->length || fact->length == length);
    site->site = fact;
    site->owner = owner;
    site->base = NULL;
    site->at = fact->rva;
    site->length = (uint8_t)(fits ? length : 0u);
    site->skip = (uint8_t)skip;
    site->write = X4_WRITE_BLOCKS;
    site->memory = X4_MEMORY_CODE;
    site->aimed = 0;
    return fits;
}
/* mov r64,[rip+d32] (48 8b modrm d32): X4's load of the fact's target becomes a load of the pointer at
 * `slot`. */
static void x4_patch_aim_load(x4_patch_site *site, const x4_site *fact, const char *owner,
                              const unsigned char *slot) {
    if (!x4_patch_aim_span(site, fact, owner, X4_SITE_LOAD, 7u, 3u)) {
        return;
    }
    const unsigned char head[3] = {0x48, 0x8b, fact->modrm};
    int32_t d = x4_patch_displacement(site, X4P(fact->target));
    memcpy(site->original, head, 3);
    memcpy(site->original + 3, &d, 4);
    if (slot) {
        d = x4_patch_displacement(site, slot);
        memcpy(site->ours, head, 3);
        memcpy(site->ours + 3, &d, 4);
        site->aimed = 1;
    }
}
/* call rel32 (e8 d32): X4's call of the fact's target becomes a call of `code`. */
static void x4_patch_aim_call(x4_patch_site *site, const x4_site *fact, const char *owner,
                              const unsigned char *code) {
    if (!x4_patch_aim_span(site, fact, owner, X4_SITE_CALL, 5u, 0u)) {
        return;
    }
    int32_t d = x4_patch_displacement(site, X4P(fact->target));
    site->original[0] = 0xe8;
    memcpy(site->original + 1, &d, 4);
    if (code) {
        d = x4_patch_displacement(site, code);
        site->ours[0] = 0xe8;
        memcpy(site->ours + 1, &d, 4);
        site->aimed = 1;
    }
}
/* call rel32 (e8 d32) whose answer nobody uses becomes one nop as long: X4 goes on without the call. */
static inline void x4_patch_aim_no_call(x4_patch_site *site, const x4_site *fact, const char *owner) {
    static const unsigned char none[5] = {0x0f, 0x1f, 0x44, 0x00, 0x00};
    x4_patch_aim_call(site, fact, owner, X4P(fact->target));
    memcpy(site->ours, none, sizeof(none));
}
/* A short conditional jump (7x d8) becomes the jump it makes (eb d8): X4 never runs what stands behind it. */
static inline void x4_patch_aim_always(x4_patch_site *site, const x4_site *fact, const char *owner) {
    if (x4_patch_aim_span(site, fact, owner, X4_SITE_BRANCH, 2u, 0u) && fact->original) {
        memcpy(site->original, fact->original, 2);
        site->ours[0] = 0xeb;
        site->ours[1] = fact->original[1];
        site->aimed = 1;
    }
}
/* A 6-byte call (the fact's bytes) becomes call [rip+d32] (ff 15 d32): it calls the address stored at
 * `slot`. */
static void x4_patch_aim_call_through(x4_patch_site *site, const x4_site *fact, const char *owner,
                                      const unsigned char *slot) {
    if (!x4_patch_aim_span(site, fact, owner, X4_SITE_CALL_THROUGH, 6u, 0u)) {
        return;
    }
    memcpy(site->original, fact->original, 6);
    if (slot) {
        int32_t d = x4_patch_displacement(site, slot);
        site->ours[0] = 0xff;
        site->ours[1] = 0x15;
        memcpy(site->ours + 2, &d, 4);
        site->aimed = 1;
    }
}
/* An instruction with a rip-relative operand (X4_SITE_RIP_REF: 5..16 bytes, its 4 displacement bytes at
 * offset modrm): the running build's displacement from the instruction's end to the fact's target in *disp. 0
 * when the fact is no such site or the target is beyond rel32. */
__attribute__((unused)) static int x4_patch_running_disp(const x4_site *fact, int32_t *disp) {
    if (fact->kind != X4_SITE_RIP_REF || fact->length < 5u || fact->length > X4_PATCH_BYTES ||
        !fact->original || !fact->target || fact->modrm + 4u > fact->length) {
        return 0;
    }
    const intptr_t d = (intptr_t)X4P(fact->target) - (intptr_t)X4P(fact->rva + fact->length);
    if (d < INT32_MIN || d > INT32_MAX) {
        return 0;
    }
    *disp = (int32_t)d;
    return 1;
}
/* An instruction with a rip-relative operand (X4_SITE_RIP_REF) becomes jmp rel32 to `stub`, int3 to its end:
 * the stub does the instruction's work and jumps back past it. X4's bytes: the fact's, with the running
 * build's displacement to the target. A stub beyond rel32 of the jump leaves the site not aimed. */
__attribute__((unused)) static void x4_patch_aim_jump_over(x4_patch_site *site, const x4_site *fact,
                                                           const char *owner, const unsigned char *stub) {
    int32_t d = 0;
    if (!x4_patch_aim_span(site, fact, owner, X4_SITE_RIP_REF, fact->length, 0u)) {
        return;
    }
    if (!x4_patch_running_disp(fact, &d)) {
        site->length = 0;
        return;
    }
    memcpy(site->original, fact->original, fact->length);
    memcpy(site->original + fact->modrm, &d, 4);
    if (stub) {
        const intptr_t j = (intptr_t)stub - (intptr_t)(X4P(site->at + 5u));
        if (j < INT32_MIN || j > INT32_MAX) {
            return;
        }
        const int32_t rel = (int32_t)j;
        site->ours[0] = 0xe9;
        memcpy(site->ours + 1, &rel, 4);
        memset(site->ours + 5, 0xcc, site->length - 5u);
        site->aimed = 1;
    }
}
/* 1 when the site's instruction can reach `target` with its 32-bit displacement. */
static int x4_patch_reaches(const x4_patch_site *site, const unsigned char *target) {
    intptr_t d = (intptr_t)target - (intptr_t)(X4P(site->at + site->length));
    return d >= INT32_MIN && d <= INT32_MAX;
}

/* ---- Install, state, restore ---- */

/* Nonzero while the library reads its own sites' bytes as they are in place: the gate's original-byte view
 * (core/gate/view.h, the registry row) leaves them alone then, so x4_patch_state sees our bytes, not X4's. */
static __attribute__((unused)) _Thread_local unsigned x4_patch_reading_in_place;
/* X4_PATCH_X4, X4_PATCH_OURS or X4_PATCH_FOREIGN. Compares every byte of the span, the skipped ones too. */
static int x4_patch_state(const x4_patch_site *site) {
    unsigned char now[X4_PATCH_BYTES];
    ++x4_patch_reading_in_place;
    const int read = site->length && read_local(X4P(site->at), now, site->length);
    --x4_patch_reading_in_place;
    if (!read) {
        return X4_PATCH_FOREIGN;
    }
    if (!memcmp(now, site->original, site->length)) {
        return X4_PATCH_X4;
    }
    if (site->aimed && !memcmp(now, site->ours, site->length)) {
        return X4_PATCH_OURS;
    }
    return X4_PATCH_FOREIGN;
}
/* 1 when the site is installed and holds our bytes. */
static inline int x4_patch_owned(const x4_patch_site *site) {
    return site->installed && x4_patch_state(site) == X4_PATCH_OURS;
}
/* The site joins the installed list: after x4_patch_install's write, or in tests that wrote the bytes. */
static void x4_patch_assume_installed(x4_patch_site *site) {
    site->installed = 1;
    for (const x4_patch_site *listed = x4_patches_installed; listed; listed = listed->next) {
        if (listed == site) {
            return;
        }
    }
    site->next = x4_patches_installed;
    x4_patches_installed = site;
}
/* The site leaves the installed list, its bytes untouched (x4_patch_restore after its write; tests). */
static void x4_patch_forget(x4_patch_site *site) {
    site->installed = 0;
    for (x4_patch_site **link = &x4_patches_installed; *link; link = &(*link)->next) {
        if (*link == site) {
            *link = site->next;
            break;
        }
    }
}
/* The bytes written: from the first byte past the skipped ones to the end of the span. */
static int x4_patch_swap(const x4_patch_site *site, const unsigned char *expected,
                         const unsigned char *value) {
    const unsigned skip = site->skip;
    if (site->write != X4_WRITE_BLOCKS || site->base) {
        return 0; /* not implemented yet: refused, never half done */
    }
    return x4_code_compare_and_swap(site->at + skip, expected + skip, value + skip, site->length - skip);
}
/* Write our bytes where X4's are; 1 when ours are in. */
static int x4_patch_install(x4_patch_site *site) {
    if (!site->aimed || !x4_patch_swap(site, site->original, site->ours)) {
        return 0;
    }
    x4_patch_assume_installed(site);
    return 1;
}
/* Put X4's bytes back where ours are; 1 when X4's bytes are in (also when they already were). A site someone
 * else changed is left as it is and stays installed. */
static int x4_patch_restore(x4_patch_site *site) {
    const int state = x4_patch_state(site);
    if (!(state == X4_PATCH_X4 ||
          (state == X4_PATCH_OURS && x4_patch_swap(site, site->ours, site->original)))) {
        return 0;
    }
    x4_patch_forget(site);
    return 1;
}

/* ---- Reading X4's code as X4 shipped it ---- */

/* X4's bytes of [rva, rva+size) at base into copy, with every installed site in the range read as X4's
 * original bytes. 0 when a site there holds anything but X4's bytes or ours. Displacements are
 * image-relative, so any base holding X4's bytes works. A site is looked for where it lies in the running
 * build: a function that GOG's X4 has compiled otherwise holds it at another distance from its start (the
 * save's call at 0x9f1a2b: 0xc5b bytes behind it in 9.00, 0x121e there). */
static int x4_patch_read_original(const unsigned char *base, unsigned rva, unsigned size,
                                  unsigned char *copy) {
    if (!base || !read_local(X4B(base, rva), copy, size)) {
        return 0;
    }
    const size_t from = x4_rva(rva);
    for (const x4_patch_site *site = x4_patches_installed; site; site = site->next) {
        const unsigned n = site->length - site->skip;
        const size_t at = x4_rva((size_t)site->at + site->skip);
        if (!site->installed || at < from || at + n > from + size) {
            continue;
        }
        if (!memcmp(copy + (at - from), site->original + site->skip, n)) {
            continue;
        }
        if (!site->aimed || memcmp(copy + (at - from), site->ours + site->skip, n)) {
            return 0;
        }
        memcpy(copy + (at - from), site->original + site->skip, n);
    }
    return 1;
}
