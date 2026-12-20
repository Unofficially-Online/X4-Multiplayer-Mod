/* Gate, part: pins: X4's original bytes for every module's pin (hash_ok, the kept passes), gate.sha256's
 * digest (digest_hex). */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (pins_check) */
/* While a module's code patch is in place, reads through hash_ok, read_local and sample_read see X4's
 * original bytes, so other modules' pins keep passing in either arming order. Defined after the modules. */
static int fp_patch_overlaps(const void *source, size_t bytes);
static void fp_patch_view(const void *source, void *copy, size_t bytes);
static unsigned hash_kept_slot(const void *data, ULONG length) {
    const uint64_t x = ((uint64_t)(uintptr_t)data ^ ((uint64_t)length << 48)) * 0x9e3779b97f4a7c15ULL;
    return (unsigned)(x >> 52) & (HASH_KEPT_SLOTS - 1u);
}
/* 1: bytes [data, data+length) equal a kept copy that hashed to expected. */
static int hash_kept_match(const void *where, const void *bytes, ULONG length, const char *expected) {
    int ok = 0;
    AcquireSRWLockShared(&hash_kept_lock);
    for (unsigned n = 0, h = hash_kept_slot(where, length); n < HASH_KEPT_PROBES;
         n++, h = (h + 1u) & (HASH_KEPT_SLOTS - 1u)) {
        const hash_kept_t *e = &hash_kept_table[h];
        if (!e->bytes) {
            break;
        }
        if (e->data == where && e->length == length && !strcmp(e->expected, expected)) {
            ok = !memcmp(e->bytes, bytes, length);
            break;
        }
    }
    ReleaseSRWLockShared(&hash_kept_lock);
    return ok;
}
static void hash_kept_add(const void *where, const void *bytes, ULONG length, const char *expected) {
    if (!length || length > HASH_KEPT_BYTES || strlen(expected) != 64) {
        return;
    }
    unsigned char *copy = malloc(length);
    if (!copy) {
        return;
    }
    memcpy(copy, bytes, length);
    AcquireSRWLockExclusive(&hash_kept_lock);
    for (unsigned n = 0, h = hash_kept_slot(where, length); n < HASH_KEPT_PROBES;
         n++, h = (h + 1u) & (HASH_KEPT_SLOTS - 1u)) {
        hash_kept_t *e = &hash_kept_table[h];
        if (e->bytes && e->data == where && e->length == length && !strcmp(e->expected, expected)) {
            break; /* kept already */
        }
        if (e->bytes) {
            continue;
        }
        if (hash_kept_bytes + length > HASH_KEPT_TOTAL) {
            break;
        }
        e->data = where;
        e->length = length;
        memcpy(e->expected, expected, 65);
        e->bytes = copy;
        copy = NULL;
        hash_kept_bytes += length;
        break;
    }
    ReleaseSRWLockExclusive(&hash_kept_lock);
    if (copy) {
        free(copy);
        InterlockedIncrement64(&hash_kept_full);
    }
}
/* ---- Cut 3: the frame's pin checks in turns (X4MP_PIN_STRIDE=<N> or alt<N>, N 2..64; unset: off) ----
 * X4's code bytes do not change in a game. Inside the frame's checks (pin_stride_open .. pin_stride_close, the
 * main thread only) a pin that passed a full check answers 1 again for its next N-1 calls, then is checked in full.
 * Each pin counts its own calls, so whichever turn its module checks on, every pin is checked in full at least once
 * in any N of its calls; its first full pass is offset by its slot, which spreads one frame's full checks over N
 * frames. A failed pin is checked in full at every call; outside the frame's checks every call is full. The
 * modules' failure flags are not pins: they stay checked every frame. 'alt<N>' takes blocks of PIN_STRIDE_BLOCK
 * checked frames off and on in turn, off first (the control). */
#define PIN_STRIDE_SLOTS 1024u
#define PIN_STRIDE_PROBES 32u
#define PIN_STRIDE_BLOCK 300u
#define PIN_STRIDE_MAX 64u
typedef struct {
    const void *data;
    const char *expected; /* the caller's text (its address) */
    ULONG length;
    unsigned left;  /* calls still answered from the last full pass */
    unsigned since; /* calls answered since the last full check */
    int passed;     /* the last full check passed */
} pin_turn_t;
static pin_turn_t pin_turns[PIN_STRIDE_SLOTS];
static unsigned pin_stride_setting; /* N; 0 off */
static int pin_stride_alternate, pin_stride_read;
static DWORD pin_stride_thread; /* the thread inside the frame's checks; 0 outside */
/* N from "8" or "alt8" (2..PIN_STRIDE_MAX), else 0; *alternate 1 for alt. */
static unsigned pin_stride_parse(const char *text, int *alternate) {
    *alternate = !strncmp(text, "alt", 3);
    const char *digits = text + (*alternate ? 3 : 0);
    unsigned n = 0, k = 0;
    for (; *digits >= '0' && *digits <= '9' && k < 3; digits++, k++) {
        n = n * 10u + (unsigned)(*digits - '0');
    }
    if (*digits || n < 2 || n > PIN_STRIDE_MAX) { /* at most 3 digits, as the Rust twin */
        *alternate = 0;
        return 0;
    }
    return n;
}
/* The frame's checks begin: the stride of this checked frame (the setting read at the first one).
 * Unset defaults to 16 (matching Rust pins_turn.rs); "0" turns striding off. */
static void pin_stride_open(void) {
    if (!pin_stride_read) {
        char value[16];
        const DWORD got = GetEnvironmentVariableA("X4MP_PIN_STRIDE", value, sizeof(value));
        if (!got) {
            pin_stride_alternate = 0;
            pin_stride_setting = 16u;
        } else {
            pin_stride_setting = got < sizeof(value) ? pin_stride_parse(value, &pin_stride_alternate) : 0;
        }
        pin_stride_read = 1;
    }
    pin_stride = pin_stride_alternate && !((gate_check_calls / PIN_STRIDE_BLOCK) & 1u) ? 0 : pin_stride_setting;
    pin_stride_thread = pin_stride ? GetCurrentThreadId() : 0;
}
static void pin_stride_close(void) {
    pin_stride_thread = 0;
}
/* The pin's turn record inside the frame's checks; NULL outside them, with the stride off, or with no free slot. */
static pin_turn_t *pin_turn_of(const void *data, ULONG length, const char *expected) {
    if (!pin_stride_thread || GetCurrentThreadId() != pin_stride_thread) {
        return NULL;
    }
    /* The address is mixed before the XOR: an address and its expected text's address that share low bits would
       otherwise cancel them, and many pins would meet in one probe run. */
    const uint64_t x = ((uint64_t)(uintptr_t)data * 0xff51afd7ed558ccdULL ^ ((uint64_t)length << 48) ^
                        (uint64_t)(uintptr_t)expected) * 0x9e3779b97f4a7c15ULL;
    for (unsigned n = 0, h = (unsigned)(x >> 54) & (PIN_STRIDE_SLOTS - 1u); n < PIN_STRIDE_PROBES;
         n++, h = (h + 1u) & (PIN_STRIDE_SLOTS - 1u)) {
        pin_turn_t *t = &pin_turns[h];
        if (!t->data) {
            t->data = data;
            t->length = length;
            t->expected = expected;
            return t;
        }
        if (t->data == data && t->length == length && t->expected == expected) {
            return t;
        }
    }
    return NULL;
}
/* A full check of the pin ended with ok: its gap is counted, its next full check is due in N calls (the first one's
 * offset by its slot). */
static void pin_turn_checked(pin_turn_t *t, int ok) {
    InterlockedIncrement64(&pin_stride_full);
    if (t->passed && (LONG64)t->since + 1 > pin_stride_gap) {
        pin_stride_gap = (LONG64)t->since + 1;
    }
    t->left = !ok ? 0 : t->passed ? pin_stride - 1u : (unsigned)(t - pin_turns) % pin_stride;
    t->passed = ok;
    t->since = 0;
}
static int hash_ok_full(const void *data, ULONG length, const char *expected);
static int hash_ok(const void *data, ULONG length, const char *expected) {
    pin_turn_t *turn = pin_turn_of(data, length, expected);
    if (turn && turn->passed && turn->left) {
        turn->left--;
        turn->since++;
        InterlockedIncrement64(&pin_stride_skipped);
        return 1;
    }
    const int ok = hash_ok_full(data, length, expected);
    if (turn) {
        pin_turn_checked(turn, ok);
    }
    return ok;
}
static int hash_ok_full(const void *data, ULONG length, const char *expected) {
    BCRYPT_ALG_HANDLE a = NULL;
    BCRYPT_HASH_HANDLE h = NULL;
    unsigned char raw[32];
    char hex[65];
    int ok = 0;
    unsigned char *view = NULL;
    const void *where = data;
    InterlockedIncrement64(&hash_calls);
    /* A pin inside the image: the running build's hash of it (x4/builds.h; the 9.00 hash on 9.00). */
    if (x4_build && image && (const unsigned char *)data >= image &&
        (const unsigned char *)data < image + x4_builds[x4_build].image_size) {
        expected = x4_pin_sha((size_t)((const unsigned char *)data - image), length, expected);
    } else if (x4_build) { /* a module's own copy of image bytes */
        expected = x4_pin_sha_copy(length, expected);
    }
    if (fp_patch_overlaps(data, length)) {
        if (!(view = malloc(length))) {
            return 0;
        }
        memcpy(view, data, length);
        fp_patch_view(data, view, length);
        data = view;
    }
    if (expected && hash_kept_match(where, data, length, expected)) {
        InterlockedIncrement64(&hash_kept_hits);
        free(view);
        return 1;
    }
    InterlockedIncrement64(&hash_hashed);
    if (BCryptOpenAlgorithmProvider(&a, BCRYPT_SHA256_ALGORITHM, NULL, 0) < 0) {
        goto done;
    }
    if (BCryptCreateHash(a, &h, NULL, 0, NULL, 0, 0) < 0) {
        goto done;
    }
    if (BCryptHashData(h, (PUCHAR)data, length, 0) < 0 || BCryptFinishHash(h, raw, 32, 0) < 0) {
        goto done;
    }
    hex32(raw, hex);
    ok = strcmp(hex, expected) == 0;
    if (ok) {
        hash_kept_add(where, data, length, expected);
    }
done:
    if (h) {
        BCryptDestroyHash(h);
    }
    if (a) {
        BCryptCloseAlgorithmProvider(a, 0);
    }
    free(view);
    return ok;
}
/* ---- The declared state's digest ---- */

/* gate.sha256: the probe's per-tick digest, as X4LAN_SHA256.digest, without pure Lua's cost.
 * UI thread only; the algorithm handle stays open for the process. */
static int digest_hex(const void *data, size_t length, char out[65]) {
    BCRYPT_HASH_HANDLE h = NULL;
    unsigned char raw[32];
    int ok = 0;
    if (length > 0xffffffffu) {
        return 0;
    }
    if (!digest_alg && BCryptOpenAlgorithmProvider(&digest_alg, BCRYPT_SHA256_ALGORITHM, NULL, 0) < 0) {
        digest_alg = NULL;
        return 0;
    }
    if (BCryptCreateHash(digest_alg, &h, NULL, 0, NULL, 0, 0) >= 0 &&
        BCryptHashData(h, (PUCHAR)data, (ULONG)length, 0) >= 0 && BCryptFinishHash(h, raw, 32, 0) >= 0) {
        hex32(raw, out);
        ok = 1;
    }
    if (h) {
        BCryptDestroyHash(h);
    }
    return ok;
}
#endif
