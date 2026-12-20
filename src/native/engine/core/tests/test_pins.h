/* hash_ok (core/gate/pins.h): a pin over a module's own bytes passes once by hashing, then by its kept
 * copy (equal bytes, no hash); changed bytes, another length or another hash fail; the kept record sits in
 * its probe run from the address's own slot (the table C keeps, whichever language wrote it). The test
 * runs on an empty table: the passes earlier tests kept fill probe runs, and whether the run of this
 * address's slot was full (then nothing is kept) depends on where the program was loaded. */
static void test_pins(void) {
    static unsigned char bytes[64] = "abc";
    static hash_kept_t others[HASH_KEPT_SLOTS];
    const char *abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    AcquireSRWLockExclusive(&hash_kept_lock);
    memcpy(others, hash_kept_table, sizeof(others));
    memset(hash_kept_table, 0, sizeof(hash_kept_table));
    const uint64_t others_bytes = hash_kept_bytes;
    hash_kept_bytes = 0;
    ReleaseSRWLockExclusive(&hash_kept_lock);
    const LONG64 hashed = hash_hashed, kept = hash_kept_hits, calls = hash_calls;
    const uint64_t total = hash_kept_bytes;
    assert(total + 3 <= HASH_KEPT_TOTAL);
    assert(hash_ok(bytes, 3, abc));
    assert(hash_hashed == hashed + 1 && hash_kept_hits == kept && hash_kept_bytes == total + 3);
    const uint64_t mix = ((uint64_t)(uintptr_t)bytes ^ ((uint64_t)3 << 48)) * 0x9e3779b97f4a7c15ULL;
    unsigned slot = (unsigned)(mix >> 52) & (HASH_KEPT_SLOTS - 1u), n = 0;
    for (; n < HASH_KEPT_PROBES && hash_kept_table[slot].data != bytes; n++) {
        assert(hash_kept_table[slot].bytes); /* a run has no hole before the record */
        slot = (slot + 1u) & (HASH_KEPT_SLOTS - 1u);
    }
    const hash_kept_t *e = &hash_kept_table[slot];
    assert(n < HASH_KEPT_PROBES && e->length == 3 && !strcmp(e->expected, abc));
    assert(!memcmp(e->bytes, "abc", 3) && e->bytes != bytes);
    assert(hash_ok(bytes, 3, abc)); /* kept: no hash */
    assert(hash_hashed == hashed + 1 && hash_kept_hits == kept + 1);
    bytes[1] = 'B';
    assert(!hash_ok(bytes, 3, abc)); /* changed bytes: hashed, and it fails */
    assert(hash_hashed == hashed + 2 && hash_kept_hits == kept + 1);
    bytes[1] = 'b';
    assert(!hash_ok(bytes, 2, abc)); /* another length at the same address */
    char other[65];
    memcpy(other, abc, 65);
    other[63] = 'e'; /* another hash of the same bytes */
    assert(!hash_ok(bytes, 3, other));
    assert(hash_hashed == hashed + 4 && hash_kept_hits == kept + 1 && hash_calls == calls + 5);
    assert(hash_ok(bytes, 3, abc) && hash_kept_hits == kept + 2 && hash_kept_bytes == total + 3);
    AcquireSRWLockExclusive(
            &hash_kept_lock); /* the earlier passes back (this test's 3-byte copy is let go) */
    memcpy(hash_kept_table, others, sizeof(others));
    hash_kept_bytes = others_bytes;
    ReleaseSRWLockExclusive(&hash_kept_lock);
    printf("x4 pins: hash_ok keeps a pass in its slot run; equal bytes pass unhashed; others fail PASS\n");
}
#ifndef X4MP_RUST_GATE /* the Rust twin's test: core/gate/pins_turn.rs */
/* Cut 3 (X4MP_PIN_STRIDE 8): 160 pins checked in each of 400 checked frames. A call that hashes or meets its kept
 * copy counts hash_calls (a full check); one answered from the pin's last pass does not. Every pin is checked in
 * full at least once in any 8 frames (also by pin_stride_gap), about 1 call in 8 is full, a code byte changed at
 * frame 200 is caught within 8 frames, and outside the frame's checks every call is full. */
static void test_pin_turns(void) {
    enum { PINS = 160, FRAMES = 400, N = 8, CHANGED = 77, AT = 200 };
    static unsigned char code[PINS][4];
    static char expected[PINS][65];
    static hash_kept_t others[HASH_KEPT_SLOTS];
    static unsigned last_full[PINS];
    AcquireSRWLockExclusive(&hash_kept_lock);
    memcpy(others, hash_kept_table, sizeof(others));
    memset(hash_kept_table, 0, sizeof(hash_kept_table));
    const uint64_t others_bytes = hash_kept_bytes;
    hash_kept_bytes = 0;
    ReleaseSRWLockExclusive(&hash_kept_lock);
    for (unsigned p = 0; p < PINS; p++) {
        code[p][0] = (unsigned char)p;
        code[p][1] = (unsigned char)(p ^ 0x5au);
        code[p][2] = 0x90;
        code[p][3] = 0xc3;
        assert(digest_hex(code[p], 4, expected[p]));
    }
    const uint64_t calls_saved = gate_check_calls;
    const LONG64 full0 = pin_stride_full, skipped0 = pin_stride_skipped, gap0 = pin_stride_gap;
    pin_stride_gap = 0;
    memset(pin_turns, 0, sizeof(pin_turns));
    int alternate = 1;
    assert(pin_stride_parse("8", &alternate) == 8 && !alternate);
    assert(pin_stride_parse("alt8", &alternate) == 8 && alternate);
    assert(!pin_stride_parse("1", &alternate) && !pin_stride_parse("65", &alternate) &&
           !pin_stride_parse("8x", &alternate) && !pin_stride_parse("", &alternate) && !alternate);
    pin_stride_setting = N;
    pin_stride_alternate = 0;
    pin_stride_read = 1;
    unsigned caught = 0;
    for (unsigned frame = 1; frame <= FRAMES; frame++) {
        if (frame == AT) {
            code[CHANGED][2] ^= 1u; /* a lost patch's byte */
        }
        ++gate_check_calls;
        pin_stride_open();
        assert(pin_stride == N);
        for (unsigned p = 0; p < PINS; p++) {
            const LONG64 before = hash_calls;
            const int ok = hash_ok(code[p], 4, expected[p]);
            if (hash_calls != before) {
                last_full[p] = frame;
            } else {
                assert(ok && frame - last_full[p] < N); /* answered: its last full check is under N frames old */
            }
            if (!ok) {
                assert(p == CHANGED && frame >= AT);
                caught = caught ? caught : frame;
            }
        }
        pin_stride_close();
    }
    assert(caught && caught - AT < N);
    assert(pin_stride_gap > 1 && pin_stride_gap <= N);
    const LONG64 full = pin_stride_full - full0, skipped = pin_stride_skipped - skipped0;
    assert(full + skipped == (LONG64)FRAMES * PINS && full < (LONG64)FRAMES * PINS / 6);
    const LONG64 before = hash_calls; /* outside the checks: full */
    assert(hash_ok(code[0], 4, expected[0]) && !hash_ok(code[CHANGED], 4, expected[CHANGED]) &&
           hash_calls == before + 2);
    /* alt8: the first block of checked frames is off (the control), the next on */
    pin_stride_alternate = 1;
    gate_check_calls = 0;
    pin_stride_open();
    assert(pin_stride == 0 && !pin_stride_thread);
    gate_check_calls = PIN_STRIDE_BLOCK;
    pin_stride_open();
    assert(pin_stride == N && pin_stride_thread);
    pin_stride_close();
    /* back as it was: the setting read again, no tail on FRAME_TIMING, the earlier passes */
    pin_stride_setting = 0;
    pin_stride_alternate = pin_stride_read = 0;
    pin_stride = 0;
    pin_stride_full = full0;
    pin_stride_skipped = skipped0;
    pin_stride_gap = gap0;
    memset(pin_turns, 0, sizeof(pin_turns));
    gate_check_calls = calls_saved;
    AcquireSRWLockExclusive(&hash_kept_lock);
    for (unsigned s = 0; s < HASH_KEPT_SLOTS; s++) {
        free(hash_kept_table[s].bytes);
    }
    memcpy(hash_kept_table, others, sizeof(others));
    hash_kept_bytes = others_bytes;
    ReleaseSRWLockExclusive(&hash_kept_lock);
    printf("x4 pins: stride 8: every pin in full within 8 frames, a changed byte caught within 8, PASS\n");
}
#endif
