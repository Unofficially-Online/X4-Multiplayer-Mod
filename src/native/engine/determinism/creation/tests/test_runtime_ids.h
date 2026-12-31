/* Two processes with different allocation histories must agree on the same load. */
#include "x4/tests/session/runtime_registry.h"

static void test_runtime_ids(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_world = world_identity_installed;
    world_identity_entry *saved_ids = world_identities;
    unsigned char *saved_map = test_rid_map();
    /* Slot layout: 3 slots per 32-byte bucket, IDs generation<<25 | slot. */
    test_rid_process a = test_rid_new(), b = test_rid_new();
    {
        unsigned entry;
        unsigned char *bucket = rid_bucket(a.map, 4, &entry);
        void *base;
        memcpy(&base, a.map + RID_F_BLOCKS, 8);
        assert(bucket == (unsigned char *)base + 0x20 && entry == 0);
        bucket = rid_bucket(a.map, 3, &entry);
        assert(bucket == (unsigned char *)base && entry == 2);
        assert(!rid_bucket(a.map, 0, &entry) && !rid_bucket(a.map, 0x100001, &entry) &&
               !rid_bucket(a.map, 0x2000001, &entry));
    }
    /* Different pre-load histories: 300 and 1500 transients, the same 40 live objects at different slots. */
    uint64_t old_a[40], old_b[40];
    test_rid_preload(&a, old_a, 40, 300);
    test_rid_preload(&b, old_b, 40, 1500);
    rid_base = 0x10000;
    assert(old_a[0] != old_b[0] && *(uint32_t *)(a.map + RID_F_HEAD) == 341 &&
           *(uint32_t *)(b.map + RID_F_HEAD) == 1541);
    /* Refusals leave the map as it was. */
    {
        const rid_counts_t before = rid_counts(b.map);
        assert(!rid_apply(b.map, 1000) && !strcmp(rid_stage, "head_past_base"));
        void *second = (void *)1;
        memcpy(b.map + 0x60, &second, 8);
        assert(!rid_apply(b.map, 0x10000) && !strcmp(rid_stage, "block_layout"));
        second = NULL;
        memcpy(b.map + 0x60, &second, 8);
        uint32_t saved = *(uint32_t *)(b.map + RID_F_FREE);
        *(uint32_t *)(b.map + RID_F_FREE) = 5;
        assert(!rid_apply(b.map, 0x10000) && !strcmp(rid_stage, "free_count"));
        *(uint32_t *)(b.map + RID_F_FREE) = saved;
        uint64_t *hole = test_rid_entry(b.map, 0x5000), keep = *hole;
        *hole = 0;
        assert(!rid_apply(b.map, 0x10000) && !strcmp(rid_stage, "fresh_run"));
        *hole = keep;
        *(uint32_t *)(b.map + RID_F_FREE) = saved + 1u;
        assert(!rid_apply(b.map, 0x10000) && !strcmp(rid_stage, "freed_run"));
        *(uint32_t *)(b.map + RID_F_FREE) = saved;
        const rid_counts_t after = rid_counts(b.map);
        assert(!memcmp(&before, &after, sizeof(before)));
    }
    /* The set: both lists start at the agreed slot and end after block 0; everything freed before is off the list. */
    assert(rid_apply(a.map, 0x10000) && rid_head_before == 341 && rid_cut == 300 &&
           rid_skipped == 0x10000 - 341);
    assert(rid_apply(b.map, 0x10000) && rid_head_before == 1541 && rid_cut == 1500);
    {
        const rid_counts_t x = rid_counts(a.map), y = rid_counts(b.map);
        assert(x.head == 0x10000 && x.tail == RID_BLOCK_LAST &&
               x.free == RID_BLOCK_LAST - RID_DEFAULT_BASE + 1u && y.head == x.head && y.tail == x.tail &&
               y.free == x.free);
        assert(!(uint32_t)*test_rid_entry(a.map, 0x10000) && !(*test_rid_entry(a.map, RID_BLOCK_LAST) >> 32));
        assert(rid_walk(a.map) && !rid_below_base);
    }
    /* The Remove wrapper: on, every freed slot leaves the tail again; the same load then hands out the same IDs, a plain counter
     * through block 0 into block 1. Without the wrapper the old and the freed slots come back, in the order they died. */
    rid_remove_native = test_rid_remove_native;
    InterlockedExchange(&rid_active, 1);
    rid_dropped = 0;
    static uint64_t keep_a[512], keep_b[512];
    test_rid_select(a.map);
    uint64_t digest_a = test_rid_load(&a, old_a, 39, 1100000, keep_a, 512);
    const LONG64 freed = 39 + (366667 - 64); /* the old objects, every third ID less the ring's first 64 */
    assert(rid_dropped == freed && !rid_failures);
    assert(rid_walk(a.map) && !rid_below_base);
    test_rid_select(b.map);
    uint64_t digest_b = test_rid_load(&b, old_b, 39, 1100000, keep_b, 512);
    assert(rid_dropped == 2 * freed && !rid_failures && digest_a == digest_b);
    assert(!memcmp(keep_a, keep_b, sizeof(keep_a)) && keep_a[0] == 0x10000 && keep_a[511] == 0x10000 + 511);
    {
        const rid_counts_t x = rid_counts(a.map), y = rid_counts(b.map);
        assert(x.head == y.head && x.tail == y.tail && x.free == y.free && x.live == y.live);
        assert(x.head == RID_DEFAULT_BASE + 1100000u && x.tail == 2u * RID_BLOCK_LAST &&
               x.free == x.tail - x.head + 1u && x.generation == y.generation);
    }
    /* Past block 0: the next slot in order, never a recycled one; the order objects died in does not matter. */
    {
        const uint64_t x = test_rid_insert(&a), y = test_rid_insert(&b);
        assert(x == y && x == RID_DEFAULT_BASE + 1100000u);
    }
    /* The limit: the head entering block 29 stops the gate, one block before the lists at the top of the table. */
    {
        rid_mode = RID_SET;
        test_rid_select(a.map);
        const uint32_t saved_head = *(uint32_t *)(a.map + RID_F_HEAD);
        *(uint32_t *)(a.map + RID_F_HEAD) = RID_BLOCK_LIMIT * RID_BLOCK_LAST;
        assert(rid_frame(1) && !rid_failures);
        *(uint32_t *)(a.map + RID_F_HEAD) = RID_BLOCK_LIMIT * RID_BLOCK_LAST + 1u;
        assert(!rid_frame(1) && !strcmp(rid_stage, "ids_exhausted"));
        assert(rid_limit == RID_LIMIT_MAX && RID_LIMIT_MAX == 29u * RID_BLOCK_LAST);
        /* The status names the limit (the probe's long-session notices read head= and limit=); 0
         * outside set mode. */
        {
            char text[900];
            assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " limit=30408704") &&
                   strstr(text, " head=30408705 "));
        }
        /* A test's lower limit (native_gate_runtime_ids_limit): N slots past the head at the seal;
         * set mode before the seal only. */
        rid_failures = 0;
        rid_stage = "set";
        rid_high =
                0; /* the limit counts the highest slot the head stood on (recycling moves the head back) */
        assert(!rid_limit_set(0) && !rid_limit_set(RID_LIMIT_MAX + 1u) && !rid_limit_after &&
               rid_limit == RID_LIMIT_MAX);
        rid_sealed = 1;
        assert(!rid_limit_set(1000u) && !rid_limit_after);
        rid_sealed = 0;
        rid_mode = RID_OBSERVE;
        assert(!rid_limit_set(1000u) && !rid_limit_after);
        rid_mode = RID_SET;
        assert(rid_limit_set(1000u) && rid_limit_after == 1000u &&
               rid_limit == RID_LIMIT_MAX); /* applied at the seal */
        *(uint32_t *)(a.map + RID_F_HEAD) = (RID_BLOCK_LAST * 2u);
        assert(rid_frame(1) && !rid_failures); /* not before */
        /* The seal (rid_seal calls it with the head there): that head plus N, the same on every
         * client (the head is). */
        rid_limit_seal((RID_BLOCK_LAST * 2u));
        assert(rid_limit == (RID_BLOCK_LAST * 2u) + 1000u);
        *(uint32_t *)(a.map + RID_F_HEAD) = (RID_BLOCK_LAST * 2u) + 1000u;
        assert(rid_frame(1) && !rid_failures);
        *(uint32_t *)(a.map + RID_F_HEAD) = (RID_BLOCK_LAST * 2u) + 1001u;
        assert(!rid_frame(1) && !strcmp(rid_stage, "ids_exhausted"));
        {
            char text[900];
            assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " limit=2098152"));
        }
        /* never past the table's limit */
        /* the highest slot counts, not the head: a head back on a recycled slot below the limit still
         * stops after a slot past it */
        *(uint32_t *)(a.map + RID_F_HEAD) = 0x1000u;
        assert(!rid_frame(1) && rid_high == (RID_BLOCK_LAST * 2u) + 1001u);
        {
            char text[900];
            assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " head=4096 ") &&
                   strstr(text, " high=2098153 recycle=off"));
        }
        rid_failures = 0;
        rid_stage = "set";
        rid_high = 0;
        rid_limit_after = RID_LIMIT_MAX;
        rid_limit_seal((RID_BLOCK_LAST * 2u));
        assert(rid_limit == RID_LIMIT_MAX);
        rid_limit_after = 5;
        rid_limit_seal(RID_LIMIT_MAX + 3u);
        assert(rid_limit == RID_LIMIT_MAX);
        rid_limit_after = 0;
        rid_limit = 1234u;
        rid_limit_seal((RID_BLOCK_LAST * 2u));
        assert(rid_limit == 1234u); /* no test limit: nothing changes */
        rid_limit = RID_LIMIT_MAX;
        rid_limit_after = 0;
        /* The free-set digest (fdigest=): the same slots freed in an epoch, in any order and on any
         * thread, fold the same; a slot below the agreed base (a process's own object) does not
         * count; another set, or the same free an epoch later, differs. */
        {
            const uint32_t at =
                    saved_head + 16u; /* fresh slots of a and b (the same head): generation 0 on both */
            assert(saved_head == *(uint32_t *)(b.map + RID_F_HEAD) && !rid_slot_generation(a.map, at) &&
                   !rid_slot_generation(b.map, at + 2u));
            const uint32_t saved_base = rid_base;
            rid_base = RID_DEFAULT_BASE;
            uint64_t d[3];
            uint32_t epochs[3];
            for (unsigned run = 0; run < 3; run++) {
                rid_free_total = rid_free_sum = rid_free_digest = rid_free_epoch = 0;
                rid_free_count = rid_free_last = 0;
                unsigned char *map = run == 1 ? b.map : a.map;
                if (run == 1) {
                    rid_free_note(map, at + 2u);
                    rid_free_note(map, at);
                    rid_free_note(map, 0x500u);
                    rid_free_note(map, at + 1u);
                } /* b: another order, one pre-arm slot */
                else {
                    rid_free_note(map, at);
                    rid_free_note(map, at + 1u);
                    if (run == 0) {
                        rid_free_note(map, at + 2u);
                    }
                }
                rid_free_close(599);
                assert(!rid_free_digest &&
                       rid_free_count == (run == 2 ? 2u : 3u)); /* not an epoch boundary */
                rid_free_close(600);
                if (run == 2) {
                    rid_free_note(map, at + 2u);
                    rid_free_close(1200);
                } /* run 2: the last free one epoch later */
                else {
                    rid_free_close(1200);
                } /* an empty epoch folds too */
                d[run] = rid_free_digest;
                epochs[run] = (uint32_t)rid_free_epoch;
                assert(!rid_free_sum && !rid_free_count);
            }
            assert(d[0] == d[1] && d[0] != d[2] && epochs[0] == 2 && epochs[1] == 2 && epochs[2] == 2 &&
                   rid_free_total == 3);
            {
                char text[900];
                rid_mode = RID_SET;
                assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " frees=3 fepoch=2:1 fdigest="));
            }
            rid_free_total = rid_free_sum = rid_free_digest = rid_free_epoch = 0;
            rid_free_count = rid_free_last = 0;
            rid_base = saved_base;
        }
        *(uint32_t *)(a.map + RID_F_HEAD) = saved_head;
        rid_failures = 0;
        rid_stage = "set";
        rid_mode = RID_OFF;
        rid_digest = 0;
        rid_next_id = 0;
        rid_frames_done = 0;
        rid_high = 0;
        {
            char text[900];
            assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " limit=0"));
        }
    }
    /* What the digest and the word mean: the next ID only. The pre-load history (+0x38 counts, here 300 and 1500 transients) and frees
     * landing on other ticks (tail, free, live) do not move it; a creation on one client only does, and the rolling digest keeps it. */
    {
        rid_mode = RID_SET;
        uint64_t digest_one = 7, digest_two = 7, next_one, next_two;
        assert(*(uint64_t *)(a.map + 0x38) != *(uint64_t *)(b.map + 0x38)); /* the histories differ */
        test_rid_select(a.map);
        rid_digest = digest_one;
        assert(rid_frame(100));
        digest_one = rid_digest;
        next_one = rid_next_id;
        test_rid_select(b.map);
        rid_digest = digest_two;
        assert(rid_frame(100));
        digest_two = rid_digest;
        next_two = rid_next_id;
        assert(digest_one == digest_two && next_one == next_two &&
               (next_one & 0x1ffffffu) == *(uint32_t *)(a.map + RID_F_HEAD) &&
               (next_one >> 25) == rid_slot_generation(a.map, *(uint32_t *)(a.map + RID_F_HEAD)));
        /* A free on one client now, on the other later: the head stays, so nothing differs. */
        const uint32_t saved_tail = *(uint32_t *)(b.map + RID_F_TAIL),
                       saved_free = *(uint32_t *)(b.map + RID_F_FREE),
                       saved_live = *(uint32_t *)(b.map + RID_F_LIVE);
        *(uint32_t *)(b.map + RID_F_TAIL) = saved_tail - 1u;
        *(uint32_t *)(b.map + RID_F_FREE) = saved_free + 391u;
        *(uint32_t *)(b.map + RID_F_LIVE) = saved_live - 391u;
        test_rid_select(a.map);
        rid_digest = digest_one;
        assert(rid_frame(101));
        digest_one = rid_digest;
        test_rid_select(b.map);
        rid_digest = digest_two;
        assert(rid_frame(101));
        digest_two = rid_digest;
        assert(digest_one == digest_two);
        *(uint32_t *)(b.map + RID_F_TAIL) = saved_tail;
        *(uint32_t *)(b.map + RID_F_FREE) = saved_free;
        *(uint32_t *)(b.map + RID_F_LIVE) = saved_live;
        const uint64_t extra = test_rid_insert(&b);
        assert(extra);
        test_rid_select(a.map);
        rid_digest = digest_one;
        assert(rid_frame(102));
        digest_one = rid_digest;
        next_one = rid_next_id;
        test_rid_select(b.map);
        rid_digest = digest_two;
        assert(rid_frame(102));
        digest_two = rid_digest;
        next_two = rid_next_id;
        assert(digest_one != digest_two && next_one != next_two);
        /* The other client catches up: the word agrees again, the digest stays different. */
        const uint64_t late = test_rid_insert(&a);
        assert(late);
        test_rid_select(a.map);
        rid_digest = digest_one;
        assert(rid_frame(103));
        digest_one = rid_digest;
        next_one = rid_next_id;
        test_rid_select(b.map);
        rid_digest = digest_two;
        assert(rid_frame(103));
        digest_two = rid_digest;
        next_two = rid_next_id;
        assert(digest_one != digest_two && next_one == next_two);
        rid_mode = RID_OFF;
        rid_digest = 0;
        rid_next_id = 0;
        rid_frames_done = 0;
    }
    /* Failing loud: an object from before the set freed behind the wrapper's back is found by the walk; a removed slot that is
     * not at the tail stops the gate; another map passes through untouched. */
    {
        test_rid_select(a.map);
        rid_failures = 0;
        assert(test_rid_remove_native(a.map, old_a[39]));
        assert(!rid_walk(a.map) && !strcmp(rid_stage, "below_base") && rid_below_base == 1 &&
               rid_failures == 1);
        rid_failures = 0;
        assert(rid_remove_call(test_rid_remove_stub, (unsigned char *)b.map, 5) == 0 &&
               !rid_failures); /* another map */
        test_rid_stub_result = 1;
        assert(rid_remove_call(test_rid_remove_stub, a.map, 5) == 1 && rid_failures == 1 &&
               !strcmp(rid_stage, "remove_not_tail"));
        rid_failures = 0;
        test_rid_stub_result = 0;
    }
    InterlockedExchange(&rid_active, 0);
    rid_remove_native = NULL;
    test_rid_free_process(&a);
    test_rid_free_process(&b);
    /* Saved map digest: independent of the table's order, sensitive to one ID. */
    {
        world_identity_entry *table = VirtualAlloc(NULL, sizeof(*table) * WORLD_IDENTITY_CAPACITY,
                                                   MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(table);
        world_identities = table;
        table[5] = (world_identity_entry){.runtime = 0x10000, .saved = 0x2d};
        table[900] = (world_identity_entry){.runtime = 0x12345, .saved = 0xa214c};
        table[901] = (world_identity_entry){.runtime = (1ULL << 25) | 7, .saved = 0x176cef};
        rid_map_fold();
        const uint64_t sum = rid_map_sum;
        uint32_t buckets[RID_BUCKETS];
        memcpy(buckets, rid_buckets, sizeof(buckets));
        assert(rid_map_count == 3 && rid_map_min == 0x10000 && rid_map_max == ((1ULL << 25) | 7) &&
               rid_map_generations == 1);
        world_identity_entry t = table[5];
        table[5] = table[900];
        table[900] = t;
        rid_map_fold();
        assert(rid_map_sum == sum && !memcmp(buckets, rid_buckets, sizeof(buckets)));
        table[5].runtime += 1;
        rid_map_fold();
        assert(rid_map_sum != sum && memcmp(buckets, rid_buckets, sizeof(buckets)));
        char row[640];
        rid_sealed = 1;
        assert(rid_map_row(row, sizeof(row)) > 0 && strstr(row, "count=3 sum=") && strstr(row, " buckets="));
        unsigned commas = 0;
        for (const char *c = row; *c; c++) {
            commas += *c == ',';
        }
        assert(commas == RID_BUCKETS - 1u);
        VirtualFree(table, 0, MEM_RELEASE);
        world_identities = saved_ids;
    }
    /* Who allocates: load phase by direct caller, play phase by X4 return addresses; one row per distinct stack. */
    {
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
        rid_caller_overflow = 0;
        rid_sealed = 0;
        uint32_t frames[RID_STACK];
        unsigned n = rid_frames_of(X4P(0x3d2431), frames);
        assert(n == 1 && frames[0] == 0x3d2431);
        rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
        rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
        n = rid_frames_of(X4P(0xc0039), frames);
        assert(n == 1);
        rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_OTHER);
        n = rid_frames_of((void *)1, frames);
        assert(!n);
        rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_MAIN); /* outside the image: no frames */
        assert(rid_caller_count == 3);
        char row[512];
        unsigned found = 0; /* the Lua binding's buffer */
        for (unsigned i = 0; rid_caller_row(i, row, sizeof(row)); i++) {
            if (strstr(row,
                       "phase=load thread=moveworker route=shared count=2 frames=3d2431,0,0,0,0,0,0,0")) {
                ++found;
            }
            if (strstr(row, "phase=load thread=other route=shared count=1 frames=c0039,0,0,0,0,0,0,0")) {
                ++found;
            }
            if (strstr(row, "phase=load thread=main route=shared count=1 frames=0,0,0,0,0,0,0,0")) {
                ++found;
            }
        }
        assert(found == 3 && !rid_caller_row(3, row, sizeof(row)));
        /* An MD cue instance: the same stack with another cue is another row, the name at the row's end. */
        {
            const uint32_t cue_frames[RID_FRAMES] = {
                    RID_CUE_HANDLER, RID_CUE_CREATE, 0x111c477, 0x111e50a, 0, 0, 0, 0};
            assert(rid_is_cue(cue_frames, 8) && !rid_is_cue(cue_frames, 1) && !rid_is_cue(cue_frames + 1, 7));
            static __attribute__((aligned(16))) unsigned char inline_cue[0x100], heap_cue[0x100],
                    bad_cue[0x100];
            static char long_name[40];
            char name[RID_CUE];
            uint64_t size = 21, capacity = 15;
            void *p = long_name;
            memset(inline_cue, 0, sizeof(inline_cue));
            memcpy(inline_cue + RID_CUE_NAME, "Hull", 4);
            size = 4;
            memcpy(inline_cue + RID_CUE_NAME + 0x10, &size, 8);
            memcpy(inline_cue + RID_CUE_NAME + 0x18, &capacity, 8);
            rid_cue_of_static(inline_cue, name);
            assert(!strcmp(name, "Hull"));
            strcpy(long_name, "PlayerShipHullDamaged");
            size = 21;
            capacity = 31;
            memset(heap_cue, 0, sizeof(heap_cue));
            memcpy(heap_cue + RID_CUE_NAME, &p, 8);
            memcpy(heap_cue + RID_CUE_NAME + 0x10, &size, 8);
            memcpy(heap_cue + RID_CUE_NAME + 0x18, &capacity, 8);
            rid_cue_of_static(heap_cue, name);
            assert(!strcmp(name, "PlayerShipHullDamaged"));
            memcpy(bad_cue, inline_cue, sizeof(bad_cue));
            bad_cue[RID_CUE_NAME + 1] = ' ';
            rid_cue_of_static(bad_cue, name);
            assert(!name[0]);
            size = RID_CUE;
            memcpy(bad_cue + RID_CUE_NAME + 0x10, &size, 8);
            rid_cue_of_static(bad_cue, name);
            assert(!name[0]);
            rid_cue_of_static(NULL, name);
            assert(!name[0]);
            /* A name past 47 bytes (issue 120: setup.xml's 50-byte achievement cue read as unnamed), one past RID_CUE (its
             * first RID_CUE-1 bytes), one of RID_CUE_SANE (not a name), a long one with a space (not a name). */
            {
                static char wide_name[RID_CUE_SANE + 8];
                void *w = wide_name;
                strcpy(wide_name, "DestroyShips_ExternalViewAchievement_ShipDestroyed");
                size = 50;
                capacity = 63;
                memcpy(heap_cue + RID_CUE_NAME, &w, 8);
                memcpy(heap_cue + RID_CUE_NAME + 0x10, &size, 8);
                memcpy(heap_cue + RID_CUE_NAME + 0x18, &capacity, 8);
                rid_cue_of_static(heap_cue, name);
                assert(!strcmp(name, "DestroyShips_ExternalViewAchievement_ShipDestroyed"));
                memset(wide_name, 'q', RID_CUE + 20);
                wide_name[RID_CUE + 20] = 0;
                size = RID_CUE + 20;
                capacity = RID_CUE + 31;
                memcpy(heap_cue + RID_CUE_NAME + 0x10, &size, 8);
                memcpy(heap_cue + RID_CUE_NAME + 0x18, &capacity, 8);
                rid_cue_of_static(heap_cue, name);
                assert(strlen(name) == RID_CUE - 1 && name[0] == 'q' && name[RID_CUE - 2] == 'q');
                memset(wide_name, 'q', RID_CUE_SANE);
                wide_name[RID_CUE_SANE] = 0;
                size = RID_CUE_SANE;
                capacity = RID_CUE_SANE + 7;
                memcpy(heap_cue + RID_CUE_NAME + 0x10, &size, 8);
                memcpy(heap_cue + RID_CUE_NAME + 0x18, &capacity, 8);
                rid_cue_of_static(heap_cue, name);
                assert(!name[0]);
                wide_name[3] = ' ';
                size = RID_CUE + 20;
                capacity = RID_CUE + 31;
                memcpy(heap_cue + RID_CUE_NAME + 0x10, &size, 8);
                memcpy(heap_cue + RID_CUE_NAME + 0x18, &capacity, 8);
                rid_cue_of_static(heap_cue, name);
                assert(!name[0]);
                p = long_name;
                memcpy(heap_cue + RID_CUE_NAME, &p, 8);
            }
            unsigned before = rid_caller_count;
            rid_sealed = 1;
            rid_note_caller_cue(cue_frames, 8, RID_ROUTE_SHARED, CREATED_MOVEWORKER, "PlayerShipHullDamaged");
            rid_note_caller_cue(cue_frames, 8, RID_ROUTE_SHARED, CREATED_MOVEWORKER, "PlayerShipHullDamaged");
            rid_note_caller_cue(cue_frames, 8, RID_ROUTE_SHARED, CREATED_MOVEWORKER, "Hull");
            rid_note_caller(cue_frames, 8, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
            assert(rid_caller_count == before + 3);
            unsigned named = 0;
            for (unsigned i = 0; rid_caller_row(i, row, sizeof(row)); i++) {
                if (strstr(row,
                           "count=2 frames=caab18,1111aaa,111c477,111e50a,0,0,0,0 cue=PlayerShipHullDamaged")) {
                    ++named;
                }
                if (strstr(row, "count=1 frames=caab18,1111aaa,111c477,111e50a,0,0,0,0 cue=Hull")) {
                    ++named;
                }
                if (strstr(row, "count=1 frames=caab18,1111aaa,111c477,111e50a,0,0,0,0") &&
                    !strstr(row, "cue=")) {
                    ++named;
                }
            }
            assert(named == 3);
            /* From a stack that is not X4's cue path: no name, no fault. */
            rid_cue_name(name);
            assert(!name[0]);
            /* An AI script context (issue 117): the script's name with "ai.", inline or behind the pointer; not from this stack. */
            {
                const uint32_t ai_frames[RID_FRAMES] = {
                        RID_CUE_HANDLER, RID_AI_CREATE, 0x106f549, 0x106ed25, 0, 0, 0, 0};
                assert(rid_is_ai(ai_frames, 8) && !rid_is_cue(ai_frames, 8) && !rid_is_ai(cue_frames, 8) &&
                       !rid_is_ai(ai_frames, 1));
                static __attribute__((aligned(16))) unsigned char script[0x80];
                static char script_name[40];
                void *sp = script_name;
                memset(script, 0, sizeof(script));
                memcpy(script + RID_AI_NAME, "move.die", 8);
                size = 8;
                capacity = 15;
                memcpy(script + RID_AI_NAME + 0x10, &size, 8);
                memcpy(script + RID_AI_NAME + 0x18, &capacity, 8);
                rid_ai_of_script(script, name);
                assert(!strcmp(name, "ai.move.die"));
                strcpy(script_name, "order.fight.attack.object");
                size = 25;
                capacity = 31;
                memcpy(script + RID_AI_NAME, &sp, 8);
                memcpy(script + RID_AI_NAME + 0x10, &size, 8);
                memcpy(script + RID_AI_NAME + 0x18, &capacity, 8);
                rid_ai_of_script(script, name);
                assert(!strcmp(name, "ai.order.fight.attack.object"));
                script_name[5] = ' ';
                rid_ai_of_script(script, name);
                assert(!name[0]);
                size = 0;
                memcpy(script + RID_AI_NAME + 0x10, &size, 8);
                rid_ai_of_script(script, name);
                assert(!name[0]);
                rid_ai_of_script(NULL, name);
                assert(!name[0]);
                rid_ai_name(name);
                assert(!name[0]);
            }
            memset(rid_callers, 0, sizeof(rid_callers));
            rid_caller_count = 0;
            rid_sealed = 0;
            rid_note_caller(frames, 1, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
            rid_note_caller(frames, 1, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
            n = rid_frames_of(X4P(0xc0039), frames);
            rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_OTHER);
            n = rid_frames_of((void *)1, frames);
            rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_MAIN);
            n = rid_frames_of(X4P(0x3d2431), frames);
        }
        rid_sealed = 1;
        n = rid_frames_of(X4P(0x3d2431), frames);
        assert(!n); /* the test's own stack is outside the image */
        rid_note_caller(frames, n, RID_ROUTE_SHARED, CREATED_MOVEWORKER);
        assert(rid_caller_count == 4);
        /* The same stack on another route is another row; only the first frames show. */
        rid_note_caller(frames, n, RID_ROUTE_UI, CREATED_MOVEWORKER);
        assert(rid_caller_count == 5);
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
        {
            const uint32_t deep[] = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10};
            rid_note_caller(deep, 10, RID_ROUTE_VIEW, CREATED_MOVEWORKER);
            assert(rid_caller_row(0, row, sizeof(row)) > 0 &&
                   strstr(row, "phase=play thread=moveworker route=view count=1 frames=1,2,3,4,5,6,7,8") &&
                   !strstr(row, ",9"));
            /* The widest row fits the Lua buffer. */
            memset(rid_callers, 0, sizeof(rid_callers));
            rid_caller_count = 0;
            uint32_t wide[RID_FRAMES];
            memset(wide, 0xff, sizeof(wide));
            char longest[RID_CUE];
            memset(longest, 'x', RID_CUE - 1);
            longest[RID_CUE - 1] = 0;
            rid_caller_add_cue(wide, 1, CREATED_MOVEWORKER, RID_ROUTE_SHARED, longest);
            for (unsigned i = 0; i < RID_CALLERS; i++) {
                if (rid_callers[i].count) {
                    rid_callers[i].count = UINT64_MAX;
                }
            }
            assert(rid_caller_row(0, row, sizeof(row)) > 0 && strstr(row, "count=18446744073709551615") &&
                   strstr(row, longest));
        }
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
        for (unsigned i = 0; i < RID_CALLERS; i++) {
            uint32_t f[RID_FRAMES] = {i + 1000u, 0, 0, 0, 0, 0};
            rid_caller_add(f, 1, 0, RID_ROUTE_SHARED);
        }
        assert(rid_caller_count == RID_CALLERS / 2u && rid_caller_overflow > 0);
        /* Late callers (soak 11 Dec: the stack of the moved allocations came after the table was full
         * on one PC): the stacks that miss the full table get a late entry, listed after the table's
         * rows, key= then late=1. */
        {
            assert(rid_caller_late_count > 0 && rid_caller_late_count <= RID_CALLERS_LATE &&
                   rid_caller_late_count + rid_caller_late_replaced == RID_CALLERS / 2u);
            const int64_t over = rid_caller_overflow;
            const uint32_t first[RID_FRAMES] = {1000u, 0, 0, 0, 0, 0};
            rid_caller_add(first, 1, 0, RID_ROUTE_SHARED); /* a table stack stays there */
            assert(rid_caller_overflow == over && rid_caller_count == RID_CALLERS / 2u);
            const uint32_t junction[RID_FRAMES] = {0x5c0017u, 0x5c7a99u, 0x5c805bu, 0x5c8435u,
                                                   0x5ca2d6u, 0xc08120u, 0xb58ca9u, 0x106e3fbu};
            rid_caller_add(junction, 1, 0, RID_ROUTE_SHARED);
            rid_caller_add(junction, 1, 0, RID_ROUTE_SHARED);
            assert(rid_caller_overflow == over + 2);
            const uint64_t key = rid_caller_hash(junction, 1, 0, RID_ROUTE_SHARED, NULL);
            { /* a ui stack of the same bucket does not replace it */
                uint32_t ui[RID_FRAMES] = {0};
                const unsigned bucket = (unsigned)(key >> 32) & (RID_CALLERS_LATE - 1u);
                for (ui[0] = 1; ((unsigned)(rid_caller_hash(ui, 1, 0, RID_ROUTE_UI, NULL) >> 32) &
                                 (RID_CALLERS_LATE - 1u)) != bucket;
                     ui[0]++) {
                }
                const uint64_t replaced = rid_caller_late_replaced;
                rid_caller_add(ui, 1, 0, RID_ROUTE_UI);
                assert(rid_caller_late_replaced == replaced && rid_callers_late[bucket].hash == key &&
                       rid_caller_overflow == over + 3);
            }
            const int rows_were = rid_rows_on;
            rid_rows_on = 1;
            char want[48];
            snprintf(want, sizeof(want), " key=%08x late=1", (uint32_t)key);
            char row[512];
            unsigned listed = 0, late_rows = 0, hits = 0, first_hits = 0;
            for (unsigned i = 0; rid_caller_row(i, row, sizeof(row)); i++) {
                ++listed;
                if (strstr(row, " late=1")) {
                    ++late_rows;
                    assert(listed > RID_CALLERS / 2u);
                } /* after every table row */
                if (strstr(row, "phase=play thread=moveworker route=shared count=2 frames=5c0017,5c7a99,"
                                "5c805b,5c8435,5ca2d6,c08120,b58ca9,106e3fb key=") &&
                    strstr(row, want)) {
                    ++hits;
                }
                if (strstr(row, " count=2 frames=3e8,0,0,0,0,0,0,0 key=")) {
                    ++first_hits;
                }
            }
            assert(hits == 1 && first_hits == 1 && late_rows == rid_caller_late_count &&
                   listed == RID_CALLERS / 2u + rid_caller_late_count);
            assert(rid_caller_row(listed - 1u, row, sizeof(row)) > 0 &&
                   strstr(row, " late=1")); /* by index, outside a pass */
            assert(!rid_caller_row(listed, row, sizeof(row)));
            char text[1200];
            assert(rid_status(text, sizeof(text)) > 0);
            char counts[64];
            snprintf(counts, sizeof(counts), " caller_late=%u/%llu", rid_caller_late_count,
                     (unsigned long long)rid_caller_late_replaced);
            assert(strstr(text, counts));
            rid_rows_on = rows_were;
        }
        memset(rid_callers_late, 0, sizeof(rid_callers_late));
        rid_caller_late_count = 0;
        rid_caller_late_replaced = 0;
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
        rid_caller_overflow = 0;
        rid_sealed = 0;
    }
    /* Arming: only before the load, on the UI thread, with the identities; rerun accepted only with the same base. */
    {
        stats.active = 1;
        stats.issued = 0;
        ui_thread = GetCurrentThreadId();
        boot_mode = 1;
        boot_phase = 0;
        world_identity_installed = 1;
        rid_mode = RID_OFF;
        boot_phase = 1;
        assert(!rid_arm(0) && !strcmp(rid_stage, "phase"));
        boot_phase = 0;
        world_identities = NULL;
        assert(!rid_arm(0) && !strcmp(rid_stage, "identities"));
        world_identities = saved_ids ? saved_ids : (world_identity_entry *)image;
        assert(!rid_arm(RID_BASE_MAX + 1u) && !strcmp(rid_stage, "base_range"));
        assert(!rid_arm(0) && !strcmp(rid_stage, "pins")); /* the plain image has no pinned code */
        world_identities = saved_ids;
    }
    /* Status at the widest values fits the Lua buffer. */
    {
        rid_mode = RID_SET;
        rid_base = RID_BASE_MAX;
        rid_installed = rid_restored = 1;
        rid_stage = "remove_not_tail";
        rid_failures = INT64_MAX;
        rid_frames_done = UINT64_MAX;
        rid_head_before = rid_cut = rid_skipped = rid_below_base = UINT32_MAX;
        memset(&rid_now, 0xff, sizeof(rid_now));
        rid_dropped = rid_caller_overflow = INT64_MAX;
        rid_digest = UINT64_MAX;
        rid_map_count = rid_map_generations = rid_load_count = rid_caller_count = UINT32_MAX;
        rid_map_sum = rid_load_sum = rid_map_min = rid_map_max = UINT64_MAX;
        rid_next_id = UINT64_MAX;
        memset(&rid_before, 0, sizeof(rid_before));
        memset(rid_local_now, 0xff, sizeof(rid_local_now));
        char text[900];
        assert(rid_status(text, sizeof(text)) > 0 &&
               strstr(text, "mode=set base=524288 installed=1 restored=1 stage=remove_not_tail ") &&
               strstr(text, " next=ffffffffffffffff allocs="));
        /* with the late callers at their widest: the Windows binding's buffer
         * (lua_runtime_ids_status, 1,200 bytes) */
        {
            rid_caller_late_count = UINT32_MAX;
            rid_caller_late_replaced = UINT64_MAX;
            char wide[1200];
            assert(rid_status(wide, sizeof(wide)) > 0 &&
                   strstr(wide, " caller_late=4294967295/18446744073709551615"));
            rid_caller_late_count = 0;
            rid_caller_late_replaced = 0;
        }
        memset(rid_local_now, 0, sizeof(rid_local_now));
        rid_mode = RID_OFF;
        rid_base = 0;
        rid_installed = rid_restored = 0;
        rid_stage = "idle";
        rid_failures = 0;
        rid_frames_done = 0;
        rid_head_before = rid_cut = rid_skipped = rid_below_base = 0;
        memset(&rid_now, 0, sizeof(rid_now));
        rid_next_id = 0;
        rid_dropped = rid_caller_overflow = 0;
        rid_digest = 0;
        rid_map_count = rid_map_generations = rid_load_count = rid_caller_count = 0;
        rid_map_sum = rid_load_sum = rid_map_min = rid_map_max = 0;
        assert(rid_status(text, sizeof(text)) > 0 && strstr(text, "mode=off base=0 "));
    }
    test_rid_select(saved_map);
    world_identities = saved_ids;
    world_identity_installed = saved_world;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("runtime IDs list/set/remove/digest/callers/arming/status tests PASS\n");
}
/* Local allocations: two clients whose cameras differ. */
static test_rid_process *test_rid_current;
static struct {
    unsigned assign_calls, setatt_calls;
    unsigned char *setatt;
} rid_mock;
static uint64_t test_rid_assign_stub(void *object) {
    const uint64_t id = test_rid_insert(test_rid_current);
    memcpy((unsigned char *)object + 8, &id, 8);
    ++rid_mock.assign_calls;
    return id;
}
/* As X4's own: the ID stands in the object, and the answer is none. */
static uint64_t test_rid_assign_silent(void *object) {
    (void)test_rid_assign_stub(object);
    return 0;
}
static void *test_rid_allocate(size_t size) {
    return VirtualAlloc(NULL, size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
}
static void *test_rid_allocate_null(size_t size) {
    (void)size;
    return NULL;
}
static void test_rid_use(test_rid_process *p, rid_local_t *from, rid_local_t *to) {
    if (from) {
        memcpy(from, rid_local, sizeof(rid_local));
    }
    memcpy(rid_local, to, sizeof(rid_local));
    test_rid_select(p->map);
    test_rid_current = p;
}
#define TEST_RID_ROUTE(expected, ...)                                  \
    do {                                                               \
        const uint32_t f[] = {__VA_ARGS__};                            \
        assert(rid_route_of(f, sizeof(f) / sizeof(*f)) == (expected)); \
    } while (0)
static void test_runtime_ids_local(void) {
    uint32_t saved_active = stats.active;
    DWORD saved_ui = ui_thread;
    unsigned char *saved_map = test_rid_map();
    int saved_created = created_installed;
    test_rid_process a = test_rid_new(), b = test_rid_new();
    uint64_t old[8];
    unsigned char object[16];
    static rid_local_t lists_a[RID_ROUTES], lists_b[RID_ROUTES];
    test_rid_preload(&a, old, 8, 300);
    test_rid_preload(&b, old, 8, 1500);
    assert(rid_apply(a.map, 0x10000) && rid_apply(b.map, 0x10000));
    rid_base = 0x10000;
    rid_failures = 0;
    rid_dropped = 0;
    rid_remove_native = test_rid_remove_native;
    rid_assign_native = test_rid_assign_stub;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    /* The refusals: not set mode, after the seal, no hook, the wrong build, a taken block, no memory. */
    {
        test_rid_select(a.map);
        rid_mode = RID_OBSERVE;
        assert(!rid_local_arm() && !strcmp(rid_stage, "local_phase"));
        rid_mode = RID_SET;
        rid_sealed = 1;
        assert(!rid_local_arm() && !strcmp(rid_stage, "local_phase"));
        rid_sealed = 0;
        created_installed = 0;
        assert(!rid_local_arm() && !strcmp(rid_stage, "local_hook"));
        created_installed = 1;
        assert(!rid_local_arm() && !strcmp(rid_stage, "local_pins")); /* the plain image has no pinned code */
        rid_allocate_native = test_rid_allocate_null;
        assert(!rid_local_build(a.map) && !strcmp(rid_stage, "local_allocate") && !rid_local_built);
        void *taken = (void *)1;
        memcpy(a.map + RID_F_BLOCKS + RID_LOCAL_VIEW_BLOCK * 8u, &taken, 8);
        assert(!rid_local_build(a.map) && !strcmp(rid_stage, "local_blocks"));
        taken = NULL;
        memcpy(a.map + RID_F_BLOCKS + RID_LOCAL_VIEW_BLOCK * 8u, &taken, 8);
        rid_allocate_native = test_rid_allocate;
        rid_stage = "set";
    }
    /* The lists: the map's own two last blocks, every slot free, in order. */
#ifdef X4MP_RUST_RUNTIME_IDS
    char locks_saved[64];
    const DWORD locks_len = GetEnvironmentVariableA("X4MP_UI_LOCKS", locks_saved, sizeof(locks_saved));
    assert(locks_len < sizeof(locks_saved));
    assert(SetEnvironmentVariableA("X4MP_UI_LOCKS", "1"));
#endif
    assert(rid_local_build(a.map));
    memcpy(lists_a, rid_local, sizeof(rid_local));
    test_rid_select(b.map);
    assert(rid_local_build(b.map));
#ifdef X4MP_RUST_RUNTIME_IDS
    assert(SetEnvironmentVariableA("X4MP_UI_LOCKS", locks_len ? locks_saved : NULL));
#endif
    memcpy(lists_b, rid_local, sizeof(rid_local));
    {
        const rid_local_t *u = &rid_local[RID_ROUTE_UI], *v = &rid_local[RID_ROUTE_VIEW];
        assert(u->head == 0x1f00001u && u->tail == 0x1ffffffu && u->free == 0xfffffu &&
               v->head == 0x1e00001u && v->tail == 0x1f00000u && v->free == RID_BLOCK_LAST);
        assert(!(uint32_t)*test_rid_entry(b.map, u->head) &&
               (*test_rid_entry(b.map, u->head) >> 32) == u->head + 1u &&
               !(*test_rid_entry(b.map, u->tail) >> 32) &&
               (uint32_t)*test_rid_entry(b.map, u->tail) == u->tail - 1u);
        assert(!(*test_rid_entry(b.map, v->tail) >> 32) && !rid_slot_used(b.map, v->head) &&
               !rid_slot_generation(b.map, v->head));
        assert(rid_local_of(0x1f00001u) == u && rid_local_of(0x1ffffffu) == u &&
               rid_local_of(0x1f00000u) == v && rid_local_of(0x1e00001u) == v && !rid_local_of(0x1e00000u) &&
               !rid_local_of(RID_DEFAULT_BASE) && !rid_local_of(0));
        /* The shared list did not see them: the walk and the set still hold. */
        rid_counts_t c = rid_counts(b.map);
        assert(c.head == RID_DEFAULT_BASE && c.tail == RID_BLOCK_LAST && rid_walk(b.map));
    }
    /* Routing. */
    InterlockedExchange(&rid_active, 1);
    InterlockedExchange(&rid_local_on, 1);
    rid_sealed = 1;
    rid_mode = RID_SET;
    {
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x3d2431, 0x7429dc, 0x5152f2, 0x812932,
                       0x8e2716); /* U::Destructible */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xcaab18, 0x106321a, 0x106f549); /* ScriptEventHandler */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x3d2431, 0x7429dc, 0x80d42e, 0x8e26ca, 0x86936c,
                       0xaf0fc0); /* the play23 stack */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x3d1dd1, 0x7426f8, 0x80d1c7); /* the other constructor */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x997000, 0xaf0fc0); /* whatever the instance factory makes */
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xaddb73, 0xada912, 0xadab6e,
                       0x9bd5f9); /* ICom::Message, from the simulation's events */
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0x350ecb, 0x7c7f9e, 0x7da1c1, 0xada8d5,
                       0xadaa42); /* the action a message start makes */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0xaddb73, 0xada912, 0xb3bb00); /* the same from the UI's own slot */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x116e538, 0x75529d);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0xb1feab);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0xac472d);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x779302, 0xe186d2);
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0x3d2431, 0x7429dc, 0x8e1b44, 0x95bb77, 0xd72456); /* EffectObject */
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xd7313c, 0xd74acb, 0x818cb9, 0x818193,
                       0x81345c); /* EffectObjectCreator, from the simulation */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0xd7313c, 0xd74acb, 0x89a7d0,
                       0x121c225); /* the same in the render walk: the camera's */
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xc0039, 0xb839a, 0x706261, 0x99c5b0, 0x99c3d6,
                       0x9fdf8b); /* the camera's sphere: external view (cap0) */
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xc0039, 0xb839a, 0x70608e, 0x99c5b0); /* ... and a cutscene camera */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xc0039, 0xb839a, 0x51ba5b,
                       0x841060); /* a body's own sphere stays shared */
        /* Before the seal, only known local display work and load effects take local IDs. */
        rid_sealed = 0;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x3d2431, 0x7429dc, 0x8e1b44, 0x95bb77, 0xd72456, 0xd7346a, 0xd74acb,
                       0x522978, 0x51ab3b);
        rid_load_effect_depth = 0;
#include "x4/runtime_ids/test_load_views.h"
#include "x4/runtime_ids/test_load_instances.h"
#include "x4/runtime_ids/test_junctions.h"
        rid_load_effect_depth = 1;
        TEST_RID_ROUTE(RID_ROUTE_VIEW, 0x3d2431, 0x7429dc, 0x8e1b44, 0x95bb77, 0xd72456, 0xd7346a, 0xd74acb,
                       0x522978, 0x51ab3b);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x3d2431, 0x7429dc, 0x5152f2, 0x812932,
                       0x8e2716); /* not a view site */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xd7313c, 0xd74acb, 0x89a7d0,
                       0x121c225); /* a UI site: shared at the load */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x3d2431); /* one frame: no site */
        InterlockedExchange(&rid_local_on, 0);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x3d2431, 0x7429dc, 0x8e1b44, 0x95bb77, 0xd72456);
        InterlockedExchange(&rid_local_on, 1);
        rid_load_effect_depth = 0;
        rid_sealed = 1;
        /* Body ends are exact. */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x121c1ef);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x121c1f0);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x121c259);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x121c25a);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x80d42d);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x80d42f);
        /* Slot 6, and the probe's own frame in it: stays shared, except what the table knows. */
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x997000, 0xb3bb00);
        InterlockedExchange(&rid_probe_frame, 1);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x997000, 0xb3bb00);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x80d42e, 0xb3bb00);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x997000, 0x121c225);
        InterlockedExchange(&rid_probe_frame, 0);
        /* The HUD part runs the probe's step inside the UI move's entry, before X4's function (c1kp-1-02: a ship's
         * action list asked as player 1's click took the world's numbers): the entry's depth stands for its frames,
         * outside the probe's mark and on its own thread only. */
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x350ecb, 0x7c7f9e, 0x7da1c1, 0x199fb7, 0xef46b6, 0x14b779a);
        InterlockedExchange(&uirep_ui_depth, 1);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x350ecb, 0x7c7f9e, 0x7da1c1, 0x199fb7, 0xef46b6, 0x14b779a);
        InterlockedExchange(&rid_probe_frame, 1);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x350ecb, 0x7c7f9e, 0x7da1c1, 0x199fb7, 0xef46b6, 0x14b779a);
        InterlockedExchange(&rid_probe_frame, 0);
        ui_thread = GetCurrentThreadId() + 1u;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x350ecb, 0x7c7f9e, 0x7da1c1, 0x199fb7, 0xef46b6, 0x14b779a);
        ui_thread = GetCurrentThreadId();
        InterlockedExchange(&uirep_ui_depth, 0);
        /* A presentation scope is all local, on its own thread only. */
        InterlockedExchange(&pres_open, 1);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x5c0017, 0x5c7a99);
        ui_thread = GetCurrentThreadId() + 1u;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x5c0017, 0x5c7a99);
        ui_thread = GetCurrentThreadId();
        InterlockedExchange(&pres_open, 0);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x5c0017, 0x5c7a99);
        /* The stock dispatch of this client's presentation ids (a key of its own), on its own thread only. */
        InterlockedExchange(&uirep_dispatch_depth, 1);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x5c0017, 0x5c7a99);
        ui_thread = GetCurrentThreadId() + 1u;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x5c0017, 0x5c7a99);
        ui_thread = GetCurrentThreadId();
        InterlockedExchange(&uirep_dispatch_depth, 0);
        /* A view call of this client's alone, on its own thread only. */
        rid_scope(1);
        TEST_RID_ROUTE(RID_ROUTE_UI, 0x5c0017, 0x5c7a99);
        const DWORD me = rid_scope_thread;
        rid_scope_thread = me + 1u;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x5c0017, 0x5c7a99);
        rid_scope_thread = me;
        rid_scope(0);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x5c0017, 0x5c7a99);
        assert(!rid_scope_thread);
        /* Off, and before the seal: everything shared. */
        InterlockedExchange(&rid_local_on, 0);
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x80d42e);
        InterlockedExchange(&rid_local_on, 1);
        rid_sealed = 0;
        TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x80d42e);
        rid_sealed = 1;
    }
    /* The case: client a's camera makes 25 more UI elements, on both the same simulation allocations and effects. */
    const rid_counts_t before_a = rid_counts(a.map), before_b = rid_counts(b.map);
    static uint64_t shared_a[100], shared_b[100], view_a[10], view_b[10], ui_a[25];
    test_rid_use(&a, NULL, lists_a);
#ifdef X4MP_RUST_RUNTIME_IDS
    /* Only a non-probe Move acquires a measured lock. Vary both brackets independently.
     * The unchanged comparisons below require identical shared IDs and digest on both clients. */
    const LONG saved_move = InterlockedExchange(&uirep_ui_depth, 0);
    uint32_t lock_seed = 9013u;
    unsigned measured = 0;
#endif
    for (unsigned i = 0; i < 100; i++) {
        shared_a[i] = test_rid_insert(&a);
        if (!(i % 4)) {
#ifdef X4MP_RUST_RUNTIME_IDS
            lock_seed = 1664525u * lock_seed + 1013904223u;
            const unsigned bits = i < 16 ? i / 4u : lock_seed >> 24;
            InterlockedExchange(&uirep_ui_depth, bits & 1);
            InterlockedExchange(&rid_probe_frame, (bits >> 1) & 1);
            measured += (bits & 3) == 1;
#endif
            ui_a[i / 4] = rid_assign_ui(object);
#ifdef X4MP_RUST_RUNTIME_IDS
            InterlockedExchange(&rid_probe_frame, 0);
            InterlockedExchange(&uirep_ui_depth, 0);
#endif
            assert((ui_a[i / 4] & 0x1ffffffu) == 0x1f00001u + i / 4);
        }
        if (!(i % 10)) {
            view_a[i / 10] = rid_assign_view(object);
        }
    }
    rid_before = before_a;
    assert(rid_frame(5));
    const uint64_t next_a = rid_next_id, digest_a = rid_digest;
    char text[900];
    assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " allocs=100 ") &&
           strstr(text, " local=1,ui:25/0/1048550,view:10/0/1048566"));
    assert(rid_now.inserts - before_a.inserts == 135);
#ifdef X4MP_RUST_RUNTIME_IDS
    char count[40];
    snprintf(count, sizeof(count), " ui_locks=%u ", measured);
    assert(strstr(text, count) && strstr(text, " ui_hold_ns=") && strstr(text, " ui_wait_ns="));
    InterlockedExchange(&uirep_ui_depth, saved_move);
    rid_restore();
    assert(rid_status(text, sizeof(text)) > 0 && !strstr(text, " ui_locks="));
    InterlockedExchange(&rid_active, 1);
#endif
    test_rid_use(&b, lists_a, lists_b);
    rid_digest = 0;
    for (unsigned i = 0; i < 100; i++) {
        shared_b[i] = test_rid_insert(&b);
        if (!(i % 10)) {
            view_b[i / 10] = rid_assign_view(object);
        }
    }
    rid_before = before_b;
    assert(rid_frame(5));
    assert(rid_next_id == next_a && rid_digest == digest_a && !memcmp(shared_a, shared_b, sizeof(shared_a)) &&
           !memcmp(view_a, view_b, sizeof(view_a)));
    assert(shared_a[0] == RID_DEFAULT_BASE && shared_a[99] == RID_DEFAULT_BASE + 99u &&
           view_a[0] == 0x1e00001u && view_a[9] == 0x1e00001u + 9u);
    assert(rid_status(text, sizeof(text)) > 0 && strstr(text, " allocs=100 ") &&
           strstr(text, " local=1,ui:0/0/1048575,view:10/0/1048566"));
    assert(a.blocks == 1u && b.blocks == 1u);
#include "x4/runtime_ids/test_route_boundary.h"
#include "x4/runtime_ids/test_instance_boundary.h"
    /* A simulation allocation the table does not know on one client only still shows: the barrier's word moves. */
    {
        const uint64_t extra = test_rid_insert(&b);
        assert(extra);
        rid_digest = digest_a;
        assert(rid_frame(6));
        const uint64_t moved = rid_next_id, digest_moved = rid_digest;
        test_rid_use(&a, lists_b, lists_a);
        rid_digest = digest_a;
        assert(rid_frame(6));
        assert(rid_next_id != moved && rid_digest != digest_moved);
    }
    /* Local frees go back on their own list, generation up, FIFO; the shared fields do not move. */
    {
        rid_counts_t c = rid_counts(a.map);
        const LONG64 dropped = rid_dropped;
        const rid_local_t before = rid_local[RID_ROUTE_UI];
        assert(rid_remove(a.map, ui_a[3]) & 1u);
        rid_counts_t d = rid_counts(a.map);
        const rid_local_t *u = &rid_local[RID_ROUTE_UI];
        const uint32_t slot = (uint32_t)ui_a[3];
        assert(d.head == c.head && d.tail == c.tail && d.free == c.free && rid_dropped == dropped);
        assert(u->tail == slot && u->free == before.free + 1u && u->frees == before.frees + 1u &&
               u->head == before.head && !rid_slot_used(a.map, slot) &&
               rid_slot_generation(a.map, slot) == 1u);
        assert((*test_rid_entry(a.map, before.tail) >> 32) == slot &&
               (uint32_t)*test_rid_entry(a.map, slot) == before.tail);
        assert(!rid_remove(a.map, ui_a[3])); /* a stale ID changes nothing */
        assert(rid_local[RID_ROUTE_UI].frees == before.frees + 1u);
        /* An emptied list takes a freed slot natively. */
        const rid_local_t held = rid_local[RID_ROUTE_VIEW];
        rid_local[RID_ROUTE_VIEW].head = rid_local[RID_ROUTE_VIEW].tail = rid_local[RID_ROUTE_VIEW].free = 0;
        assert(rid_remove(a.map, view_a[1]) & 1u);
        assert(rid_local[RID_ROUTE_VIEW].head == (uint32_t)view_a[1] &&
               rid_local[RID_ROUTE_VIEW].tail == (uint32_t)view_a[1] && rid_local[RID_ROUTE_VIEW].free == 1u);
        rid_local[RID_ROUTE_VIEW] = held;
    }
    /* Shared frees: off the tail, nothing recycled, the walk still counts every slot. */
    {
        rid_counts_t c = rid_counts(a.map);
        const LONG64 dropped = rid_dropped;
        assert(rid_remove(a.map, shared_a[3]) & 1u);
        rid_counts_t d = rid_counts(a.map);
        assert(d.head == c.head && d.tail == c.tail && d.free == c.free && d.live == c.live - 1u &&
               rid_dropped == dropped + 1 && rid_walk(a.map));
    }
    /* A list running out: no block is due while it lasts, then the shared list and a stop at the boundary. */
    {
        const uint32_t held = rid_local[RID_ROUTE_UI].free;
        rid_counts_t c = rid_counts(a.map);
        rid_local[RID_ROUTE_UI].free = RID_LOCAL_MIN;
        const uint32_t blocks = a.blocks;
        const uint64_t last_local = rid_assign_ui(object);
        assert((last_local & 0x1ffffffu) >= 0x1f00001u && a.blocks == blocks &&
               rid_local[RID_ROUTE_UI].free == RID_LOCAL_MIN - 1u);
        rid_counts_t d = rid_counts(a.map);
        assert(d.head == c.head && d.tail == c.tail && d.free == c.free);
        assert(!rid_failures);
        const uint64_t fallback = rid_assign_ui(object);
        assert(fallback == c.head && rid_failures == 1 && !strcmp(rid_stage, "local_exhausted"));
        assert(!rid_frame(7));
        rid_local[RID_ROUTE_UI].free = held - 1u;
        rid_failures = 0;
        rid_stage = "set";
    }
    /* The hook end to end: the original once, the row names the route; before the seal the direct caller only. */
    {
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
        rid_caller_overflow = 0;
        char row[192];
        const uint64_t calls = created_calls;
        rid_mock.assign_calls = 0;
        rid_rows_on = 1;
        memset(&rid_row_open, 0, sizeof(rid_row_open));
        InterlockedExchange(&pres_open, 1);
        const uint64_t local = rid_assign(object, X4P(0x3d2431));
        InterlockedExchange(&pres_open, 0);
        assert((local & 0x1ffffffu) >= 0x1f00001u && rid_mock.assign_calls == 1 &&
               (uint64_t)created_calls == calls + 1u);
        assert(rid_caller_count == 1 && rid_caller_row(0, row, sizeof(row)) > 0 &&
               strstr(row, "phase=play ") && strstr(row, " route=ui count=1 frames=0,0,0,0,0,0,0,0 key="));
        assert(!rid_row_open.count); /* a local allocation moves no shared ID: no row entry */
        const uint32_t head = *(uint32_t *)(a.map + RID_F_HEAD);
        const uint64_t shared = rid_assign(object, X4P(0x3d2431));
        assert(shared == head && rid_mock.assign_calls == 2 && rid_caller_count == 2);
        {
            const uint32_t none[RID_FRAMES] = {0};
            const uint32_t key =
                    (uint32_t)rid_caller_hash(none, 1, created_thread_class(), RID_ROUTE_SHARED, NULL);
            assert(rid_row_open.count == 1 && rid_row_open.keys == 1 && rid_row_open.key[0] == key &&
                   rid_row_open.first == (uint32_t)shared && rid_row_open.last == (uint32_t)shared);
            char want[16];
            snprintf(want, sizeof(want), " key=%08x", key);
            unsigned seen = 0;
            for (unsigned i = 0; rid_caller_row(i, row, sizeof(row)); i++) {
                seen += strstr(row, " route=shared ") != NULL && strstr(row, want) != NULL;
            }
            assert(seen == 1);
        }
        const uint32_t silent = *(uint32_t *)(a.map + RID_F_HEAD);
        rid_assign_native = test_rid_assign_silent;
        assert(rid_assign(object, X4P(0x3d2431)) == silent && rid_row_open.last == silent);
        rid_assign_native = test_rid_assign_stub;
        rid_rows_on = 0;
        memset(&rid_row_open, 0, sizeof(rid_row_open));
        rid_sealed = 0;
        const uint32_t next_head = *(uint32_t *)(a.map + RID_F_HEAD);
        const uint64_t load = rid_assign(object, X4P(0x3d2431));
        assert(load == next_head && rid_caller_count == 3);
        unsigned loads = 0;
        for (unsigned i = 0; rid_caller_row(i, row, sizeof(row)); i++) {
            loads += strstr(row, "phase=load") != NULL &&
                     strstr(row, " route=shared count=1 frames=3d2431,0,0,0,0,0,0,0") != NULL;
        }
        assert(loads == 1);
        memset(rid_callers, 0, sizeof(rid_callers));
        rid_caller_count = 0;
    }
    /* The status shows a set, armed run; a rerun of the arming is accepted only in set mode. */
    rid_sealed = 0;
    assert(rid_local_arm());
    rid_mode = RID_OBSERVE;
    assert(!rid_local_arm());
    rid_mode = RID_SET;
    InterlockedExchange(&rid_active, 0);
    InterlockedExchange(&rid_local_on, 0);
    InterlockedExchange(&rid_probe_frame, 0);
    rid_remove_native = NULL;
    rid_assign_native = NULL;
    rid_allocate_native = NULL;
    rid_local_built = 0;
    memset(rid_local, 0, sizeof(rid_local));
    memset(rid_local_now, 0, sizeof(rid_local_now));
    rid_mode = RID_OFF;
    rid_base = 0;
    rid_sealed = 0;
    rid_failures = 0;
    rid_dropped = 0;
    rid_stage = "idle";
    rid_digest = 0;
    rid_next_id = 0;
    rid_frames_done = 0;
    rid_cut = rid_skipped = rid_head_before = rid_below_base = 0;
    memset(&rid_now, 0, sizeof(rid_now));
    memset(&rid_before, 0, sizeof(rid_before));
    test_rid_free_process(&a);
    test_rid_free_process(&b);
    test_rid_select(saved_map);
    stats.active = saved_active;
    ui_thread = saved_ui;
    created_installed = saved_created;
    printf("runtime IDs local lists/routing/no-recycle tests PASS\n");
}
/* native_gate_runtime_ids_rows: one row per tick with shared allocations, closed at the gate boundary. */
/* native_gate_runtime_ids_ui_elements: an allocation under SetAttention's handler takes the UI list when that SetAttention's
 * object is a U::UIElement; anything else, or a stack without that frame, stays where the table put it. */
static void *test_rid_setatt_object(void) {
    ++rid_mock.setatt_calls;
    return rid_mock.setatt;
}
/* Before the seal (a load) the same as in play: a view object's parts take its view list, a ship's stay
 * shared, a lone frame (no walk) never asks. rqB1: the same parts made before the seal on one PC (shared)
 * and after it on the other (view) split a resync at step 1. The stacks, objects and IDs: the caller's. */
static void test_runtime_ids_ui_elements_load(const uint32_t *under, const uint32_t *elsewhere,
                                              unsigned char *element, unsigned char *other, uint64_t view_id,
                                              uint64_t shared_id) {
    const int saved_sealed = rid_sealed;
    const unsigned saved_depth = rid_load_effect_depth;
    const LONG saved_local = InterlockedCompareExchange(&rid_local_on, 0, 0);
    const uint32_t lone[] = {RID_ATTENTION_PART_RVA};
    rid_sealed = 0;
    rid_load_effect_depth = 1; /* the rqB1 stack: inside a load effect */
    InterlockedExchange(&rid_local_on, 1);
    rid_mock.setatt = other;
    memcpy(other + 8, &view_id, 8);
    assert(rid_route_of(under, 8) == RID_ROUTE_VIEW);
    rid_load_effect_depth = 0; /* the attention part's own walk */
    assert(rid_route_of(under, 8) == RID_ROUTE_VIEW);
    assert(rid_route_of(elsewhere, 5) == RID_ROUTE_SHARED && rid_route_of(lone, 1) == RID_ROUTE_SHARED);
    memcpy(other + 8, &shared_id, 8);
    assert(rid_route_of(under, 8) == RID_ROUTE_SHARED); /* a shared object's parts */
    memset(other + 8, 0, 8);
    rid_mock.setatt = element;
    assert(rid_route_of(under, 8) == RID_ROUTE_UI);
    rid_ui_elements_on = 0;
    assert(rid_route_of(under, 8) == RID_ROUTE_SHARED); /* the rule off: as before */
    rid_ui_elements_on = 1;
    rid_mock.setatt = NULL;
    InterlockedExchange(&rid_local_on, saved_local);
    rid_load_effect_depth = saved_depth;
    rid_sealed = saved_sealed;
}
static void test_runtime_ids_ui_elements(void) {
    void *(*finder)(void) = rid_setatt_object;
    rid_setatt_object = test_rid_setatt_object;
    static _Alignas(16) unsigned char element[0x40], other[0x40];
    uintptr_t vt = (uintptr_t)(X4P(RID_UI_ELEMENT_VT));
    memcpy(element, &vt, 8);
    vt = (uintptr_t)(X4P(0x2b7feb8u));
    memcpy(other, &vt, 8);
    const uint32_t under[] = {
            0x116922du, 0x115e3bcu, 0x1164552u, 0x75529du, 0x754fffu, 0x7534b0u, RID_SETATT_HANDLER_RET,
            0x3d6fc2u};
    const uint32_t elsewhere[] = {0x116922du, 0x115e3bcu, 0x1164552u, 0x75529du, 0x754fffu};
    const LONG64 allocs = rid_ui_element_allocs, misses = rid_ui_element_misses;
    const uint64_t view_id = RID_LOCAL_VIEW_BLOCK * 0x100000ull + 5u, shared_id = 0x162568u;
    rid_ui_elements_on = 0;
    rid_mock.setatt = element;
    rid_mock.setatt_calls = 0;
    assert(!rid_ui_element_route(under, 8) && !rid_mock.setatt_calls); /* off */
    rid_ui_elements_on = 1;
    assert(!rid_ui_element_route(elsewhere, 5) && !rid_mock.setatt_calls); /* no SetAttention handler frame */
    assert(rid_ui_element_route(under, 8) == RID_ROUTE_UI && rid_mock.setatt_calls == 1 &&
           rid_ui_element_allocs == allocs + 1);
    rid_mock.setatt = other;
    assert(!rid_ui_element_route(under, 8) && rid_ui_element_allocs == allocs + 1); /* a ship: shared */
    {
        uint64_t id = view_id;
        memcpy(other + 8, &id, 8); /* an effect: its view ID's list */
        assert(rid_ui_element_route(under, 8) == RID_ROUTE_VIEW && rid_ui_element_allocs == allocs + 2);
        id = RID_LOCAL_UI_BLOCK * 0x100000ull + 7u;
        memcpy(other + 8, &id, 8);
        assert(rid_ui_element_route(under, 8) == RID_ROUTE_UI);
        id = shared_id;
        memcpy(other + 8, &id, 8);
        assert(!rid_ui_element_route(under, 8));
        memset(other + 8, 0, 8);
    } /* a shared ID: shared */
    rid_mock.setatt = NULL;
    assert(!rid_ui_element_route(under, 8) && rid_ui_element_misses == misses + 1); /* no frame found */
    test_runtime_ids_ui_elements_load(under, elsewhere, element, other, view_id, shared_id);
    rid_ui_elements_on = 0;
    rid_setatt_object = finder;
    printf("runtime IDs UI elements: under SetAttention's handler a U::UIElement's allocation takes the UI list, others and other stacks stay; the same in a load PASS\n");
}
static void test_runtime_ids_rows(void) {
    const int saved_mode = rid_mode, saved_sealed = rid_sealed;
    char row[1024];
    rid_rows_on = 0;
    rid_mode = RID_OBSERVE;
    rid_sealed = 0;
    assert(!rid_rows_arm());
    rid_mode = RID_SET;
    rid_sealed = 1;
    assert(!rid_rows_arm());
    rid_sealed = 0;
    assert(rid_rows_arm() && rid_rows_on && !rid_rows && rid_rows_arm());
    /* Before the seal and on a local route: nothing. */
    rid_row_note(0x11, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10001);
    assert(!rid_row_open.count);
    rid_sealed = 1;
    rid_row_note(0x11, CREATED_MOVEWORKER, RID_ROUTE_UI, 0x3e00001);
    rid_row_note(0x11, CREATED_MOVEWORKER, RID_ROUTE_VIEW, 0x3c00001);
    assert(!rid_row_open.count);
    /* A tick: keys sorted, counted, the slots' range, thread classes; the upper hash bits do not count. */
    rid_row_note(0xab00000000000022ULL, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10001);
    rid_row_note(0x11, CREATED_OTHER, RID_ROUTE_SHARED, (9ULL << 25) | 0x10002);
    rid_row_note(0xcd00000000000022ULL, CREATED_MAIN, RID_ROUTE_SHARED, 0x10003);
    const uint64_t seq = rid_row_open.seq, sum = rid_row_open.sum;
    rid_row_close(12689, 0x1a8f00);
    assert(rid_rows == 1 && !rid_row_open.count);
    assert(rid_row(0, row, sizeof(row)) > 0);
    char want[160];
    snprintf(
            want, sizeof(want),
            "index=0 tick=12689 next=00000000001a8f00 count=3 first=10001 last=10003 threads=1/1/1 seq=%016llx sum=%016llx keys=00000011:1,00000022:2",
            (unsigned long long)seq, (unsigned long long)sum);
    assert(!strcmp(row, want));
    /* No allocation: no row. Order counts in seq, not in sum. */
    rid_row_close(12690, 0x1a8f00);
    assert(rid_rows == 1);
    rid_row_note(0x11, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10004);
    rid_row_note(0x22, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10005);
    rid_row_note(0x22, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10006);
    assert(rid_row_open.seq != seq && rid_row_open.sum == sum);
    rid_row_close(12691, 0x1a8f03);
    assert(rid_rows == 2 && rid_row(1, row, sizeof(row)) > 0 && strstr(row, " keys=00000011:1,00000022:2") &&
           strstr(row, " threads=3/0/0 "));
    assert(!rid_row(2, row, sizeof(row)));
    /* More keys than a row holds: the rest are counted apart; the widest row fits the Lua buffer. */
    for (uint32_t k = 0; k < RID_ROW_KEYS + 3u; k++) {
        rid_row_note(0xffffffff - k, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x1ffffff);
    }
    rid_row_close(UINT64_MAX, UINT64_MAX);
    rid_row_ring[2].count = rid_row_ring[2].first = rid_row_ring[2].last = UINT32_MAX;
    for (unsigned i = 0; i < RID_ROW_KEYS; i++) {
        rid_row_ring[2].key_count[i] = UINT32_MAX;
    }
    assert(rid_row(2, row, sizeof(row)) > 0 && strstr(row, " keys_other=3") &&
           strstr(row, "keys=ffffffe0:4294967295,ffffffe1:") && rid_row_ring[2].keys == RID_ROW_KEYS);
    /* ...and the row names the first and the last four in allocation order (the count was overwritten above: put it back) */
    rid_row_ring[2].count = RID_ROW_KEYS + 3u;
    assert(rid_row(2, row, sizeof(row)) > 0 &&
           strstr(row,
                  " keys_other=3 head=ffffffff,fffffffe,fffffffd,fffffffc tail=ffffffe0,ffffffdf,ffffffde,ffffffdd"));
    /* The ring keeps the last RID_ROW_RING rows. */
    rid_rows = RID_ROW_RING + 5;
    assert(rid_row(4, row, sizeof(row)) > 0 && !strcmp(row, "index=4 evicted=1") &&
           rid_row(5, row, sizeof(row)) > 0 && strncmp(row, "index=5 evicted", 15));
    /* Off: nothing is noted or closed. */
    rid_rows_on = 0;
    rid_rows = 0;
    rid_row_note(0x11, CREATED_MOVEWORKER, RID_ROUTE_SHARED, 0x10007);
    assert(!rid_row_open.count);
    rid_row_close(1, 1);
    assert(!rid_rows);
    memset(rid_row_ring, 0, sizeof(rid_row_ring));
    rid_mode = saved_mode;
    rid_sealed = saved_sealed;
    printf("runtime IDs rows tick/keys/order/overflow/ring tests PASS\n");
}
static void test_runtime_ids_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(rid_pins() && hash_ok(X4P(RID_REMOVE_ENTRY), 414,
                                 "2ace935f514d696f4be0acbcb538baa81c82ebd95c2839d0f3906a73b340a921"));
    /* The route table: every call goes where the table says, every body is this build's; each one tampered refuses. */
    assert(rid_local_pins());
    for (unsigned i = 0; i < RID_SITES; i++) {
        if (rid_sites[i].target) {
            X4P(rid_sites[i].lo - 1u)[0] ^= 1;
            assert(!rid_local_pins());
            X4P(rid_sites[i].lo - 1u)[0] ^= 1;
        }
    }
    for (unsigned i = 0; i < RID_LOCAL_BODIES; i++) {
        unsigned char *first = X4P(rid_local_bodies[i].rva), *last = first + rid_local_bodies[i].size - 1u;
        *first ^= 1;
        assert(!rid_local_pins());
        *first ^= 1;
        *last ^= 1;
        assert(!rid_local_pins());
        *last ^= 1;
    }
    assert(rid_local_pins());
    /* native_gate_runtime_ids_ui_elements: SetAttention's prologue and body around the handler call; one byte off refuses */
    assert(rid_ui_element_pins() && !memcmp(X4P(0x3d5740u), "\x41\xff\x92\xe8\x15\x00\x00", 7) &&
           !memcmp(X4P(0x3d5669u), "\x48\x8b\xf1", 3));
    X4P(0x3d5669u)[0] ^= 1;
    assert(!rid_ui_element_pins());
    X4P(0x3d5669u)[0] ^= 1;
    X4P(0x3d5740u)[0] ^= 1;
    assert(!rid_ui_element_pins());
    X4P(0x3d5740u)[0] ^= 1;
    /* session/join/join_ids.h: the import's three sites and the ID import, the constructors' returns; one byte off refuses. */
    assert(join_ids_pins());
    /* native_gate_join_cue_ids: the cue import up to its handler call (the node in r15), and the integer attribute reader */
    assert(join_cue_ids_pins() && !memcmp(X4P(0x11121fcu), "\x4d\x8b\xf8", 3) && X4P(0x111224eu)[0] == 0xe8);
    X4P(0x11121fcu)[0] ^= 1;
    assert(!join_cue_ids_pins());
    X4P(0x11121fcu)[0] ^= 1;
    X4P(0x125360u)[0] ^= 1;
    assert(!join_cue_ids_pins());
    X4P(0x125360u)[0] ^= 1;
    {
        const unsigned tamper[] = {0x8e3210, 0x8e3205, 0x8e573c, 0x8e5765, 0x8e5672, 0x8e576a,
                                   0x3d242d, 0x3d1dcd, 0x9972ef, 0x7a9b50, 0xccff0};
        for (unsigned i = 0; i < sizeof(tamper) / sizeof(*tamper); i++) {
            X4P(tamper[i])[0] ^= 1;
            assert(!join_ids_pins());
            X4P(tamper[i])[0] ^= 1;
        }
        /* The fallback the import passes, and the call each site makes. */
        assert(X4REL(0x8e5671u, *(int32_t *)(X4P(0x8e566d))) == JOIN_IDS_EMPTY &&
               X4REL(0x8e5778u, *(int32_t *)(X4P(0x8e5774))) == JOIN_IDS_EMPTY);
        assert(join_ids_call_is(JOIN_IDS_NODE_SITE, JOIN_IDS_NODE_ENTRY) &&
               join_ids_call_is(JOIN_IDS_CONN_SITE, JOIN_IDS_ATTRIBUTE) &&
               join_ids_call_is(JOIN_IDS_MADE_SITE, JOIN_IDS_MADE_ENTRY) &&
               join_ids_call_is(0x8e5685u, 0x79f720u) && join_ids_call_is(0x8e578bu, 0x79f720u));
        /* AssignNewID hands InsertAtSlot {bucket, entry} at rsp+0x20 (r9), the slot in r8d, and writes the result to +8. */
        assert(!memcmp(X4P(0xcc2c2), "\x4c\x8d\x4c\x24\x20\x48\x8b\xd6\x48\x8b\xcf\xe8", 12) &&
               X4REL(0xcc2d2u, *(int32_t *)(X4P(0xcc2ce))) == JOIN_IDS_INSERT &&
               !memcmp(X4P(0xcc2df), "\x48\x89\x7e\x08", 4));
    }
    /* The block EnsureFreeSlots allocates, exactly as rid_allocate does; the play23 stack through the table. */
    assert(!memcmp(X4P(0xcc6ea), "\xc7\x44\x24\x20\x10\x00\x00\x00\xb9\xc0\xaa\xaa\x00\xe8", 14) &&
           X4REL(0xcc6fcu, *(int32_t *)(X4P(0xcc6f8))) == RID_ALLOCATE &&
           *(uint32_t *)(X4P(0xcc6f3)) == RID_BLOCK_BYTES);
    assert(X4P(0xaf0fc0 - 5)[0] == 0xe8 && X4CALLED(0xaf0fc0 - 5) == 0x868e00u);
    assert(X4P(0x86936c - 5)[0] == 0xe8 && X4CALLED(0x86936c - 5) == 0x8e0250u &&
           X4P(0x8e26ca - 5)[0] == 0xe8 && X4CALLED(0x8e26ca - 5) == 0x80d420u);
    /* Block 31's last slot and block size as rid_local_link has them: EnsureFreeSlots' count, 0xfffff + (block != 31). */
    assert(!memcmp(X4P(0xcc751), "\x83\xfb\x1f\x41\x0f\x95\xc0\x41\x81\xc0\xff\xff\x0f\x00", 14));
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    const unsigned tamper[]={0xcc228,0xcc32b,0xcc500,0xcc660,0xcc670,0xcc843,0xced70,0xcee27};
    for(unsigned i=0;i<sizeof(tamper)/sizeof(*tamper);i++) {X4P(tamper[i])[0]^=1;assert(!rid_pins());X4P(tamper[i])[0]^=1;}
    /* The prefix the thunk relocates, and the entry word rid_install expects. */
    assert(!memcmp(X4P(RID_REMOVE_ENTRY),"\x48\x89\x5c\x24\x08\x48\x89\x6c",8));
    /* AssignNewID: g_UniverseIDMap, its lock +0x10, EnsureFreeSlots, the head +0x50; InsertAtSlot's return (generation<<25 | slot). */
    // clang-format on
    assert(X4REL(0xcc239u, *(int32_t *)(X4P(0xcc235))) == RID_MAP &&
           !memcmp(X4P(0xcc239), "\x48\x8d\x5f\x10", 4) && X4P(0xcc24f)[0] == 0xe8 &&
           X4REL(0xcc254u, *(int32_t *)(X4P(0xcc250))) == 0xcc670u &&
           !memcmp(X4P(0xcc254), "\x44\x8b\x47\x50", 4));
    /* Slot arithmetic as rid_bucket does it: block = (slot-1)>>20 against 0x20, +0x58, low 20 bits / 3 * 0x20. */
    assert(!memcmp(X4P(0xcc27d), "\x8b\xc1\xc1\xe8\x14\x83\xf8\x20", 8) &&
           !memcmp(X4P(0xcc287), "\x4c\x8b\x54\xc7\x58", 5) &&
           !memcmp(X4P(0xcc291), "\x81\xe1\xff\xff\x0f\x00", 6) &&
           !memcmp(X4P(0xcc2a2), "\x48\xc1\xe0\x05", 4));
    /* EnsureFreeSlots' threshold and block size; Find's slot and generation fields. */
    {
        unsigned threshold = 0, size = 0;
        for (unsigned at = 0xcc670; at < 0xcc670 + 468 - 4; at++) {
            if (*(uint32_t *)(X4P(at)) == RID_FREE_MIN) {
                threshold = at;
            }
            if (*(uint32_t *)(X4P(at)) == 0xaaaac0u) {
                size = at;
            }
        }
        assert(threshold && size);
    }
    assert(!memcmp(X4P(0xced87), "\x25\xff\xff\xff\x01", 5) && !memcmp(X4P(0xcede9), "\x49\xc1\xe9\x19", 4));
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("runtime IDs native pins, map layout and Remove entry verified");
}

/* Return low slots for the menu and check that the next load agrees with a fresh process. */
static void test_rid_all_gone(test_rid_process *p, uint32_t from) {
    for (uint32_t slot = from; slot <= p->blocks * RID_BLOCK_LAST; slot++) {
        if (rid_slot_used(p->map, slot)) {
            assert(test_rid_remove_native(p->map,
                                          ((uint64_t)rid_slot_generation(p->map, slot) << 25) | slot));
        }
    }
}
static uint64_t test_rid_first_session(test_rid_process *a, test_rid_process *b, uint64_t old[40],
                                       uint64_t keep_a[512], uint64_t keep_b[512]) {
    test_rid_preload(a, old, 40, 300);
    test_rid_preload(b, old, 40, 900);
    rid_remove_native = test_rid_remove_native;
    InterlockedExchange(&rid_active, 1);
    InterlockedExchange(&rid_local_on, 0);
    rid_failures = 0;
    /* The fresh X4's load. */
    rid_base = 0x10000;
    rid_again_on = 0;
    assert(rid_apply(b->map, 0x10000));
    test_rid_select(b->map);
    const uint64_t fresh = test_rid_load(b, old, 0, 1100000, keep_b, 512);
    /* The first session returns its skipped slots at stop. */
    assert(rid_apply(a->map, 0x10000));
    test_rid_select(a->map);
    rid_mode = RID_SET;
    test_rid_load(a, old, 0, 1200000, keep_a, 512);
    return fresh;
}
static void *test_rid_freed_bank;
static void test_rid_freed(void *bank) {
    test_rid_freed_bank = bank;
}
static void test_rid_finish_reuse(test_rid_process *a, test_rid_process *b, unsigned char *saved_map) {
    while (rid_spare_take()) { /* a test map's own bank */
    }
    rid_spare_back = 0;
    InterlockedExchange(&rid_active, 0);
    rid_remove_native = NULL;
    rid_again_on = 0;
    rid_low_given = rid_low_room = rid_again_used = rid_again_blocks = 0;
    rid_mode = RID_OFF;
    rid_base = 0;
    rid_head_before = rid_cut = rid_skipped = rid_below_base = 0;
    rid_dropped = rid_failures = 0;
    rid_stage = "idle";
    test_rid_select(saved_map);
    test_rid_free_process(a);
    test_rid_free_process(b);
}
static void test_runtime_ids_again(void) {
    unsigned char *saved_map = test_rid_map();
    test_rid_process a = test_rid_new(), b = test_rid_new();
    uint64_t old[40], menu[200];
    static uint64_t keep_a[512], keep_b[512];
    const uint64_t fresh = test_rid_first_session(&a, &b, old, keep_a, keep_b);
    assert(!rid_give_low(a.map)); /* off by default */
    rid_again_on = 1;
    const rid_counts_t before = rid_counts(a.map);
    assert(rid_give_low(a.map) && !rid_give_low(a.map));
    {
        const rid_counts_t now = rid_counts(a.map);
        /* Every free slot below the base: all but the 40 at 301..340. */
        assert(now.head == 1 && now.tail == before.tail && now.free == before.free + 0xffffu - 40u &&
               rid_low_given == 0xffffu - 40u);
    }
    InterlockedExchange(&rid_active, 0);
    for (unsigned i = 0; i < 200; i++) {
        menu[i] = test_rid_insert(&a);
        assert((uint32_t)(menu[i] % (1u << 25)) == 1 + i);
    } /* the start menu's */
    /* Set while the first session's objects are there: refused, the table as it was. */
    {
        const rid_counts_t x = rid_counts(a.map);
        assert(!rid_apply(a.map, 0x10000) && !strcmp(rid_stage, "again_used") && rid_again_used &&
               rid_again_blocks == 1);
        const rid_counts_t y = rid_counts(a.map);
        assert(!memcmp(&x, &y, sizeof(x)));
    }
    test_rid_all_gone(&a, 0x10000);
    assert(test_rid_remove_native(a.map, menu[3]));
    assert(rid_apply(a.map, 0x10000) && !strcmp(rid_stage, "set") && rid_head_before == 201 &&
           !rid_again_used && a.map);
    {
        void *one;
        memcpy(&one, a.map + 0x60, 8);
        assert(!one);
    }
    for (uint32_t slot = 0x10000; slot <= RID_BLOCK_LAST; slot += 4097) {
        assert(!rid_slot_used(a.map, slot) && !rid_slot_generation(a.map, slot));
    }
    a.blocks = 1;
    InterlockedExchange(&rid_active, 1);
    rid_below_base = 0;
    assert(rid_walk(a.map));
    const uint64_t second = test_rid_load(&a, old, 0, 1100000, keep_a, 512);
    assert(second == fresh && !memcmp(keep_a, keep_b, sizeof(keep_a)) && !rid_failures);
    for (unsigned i = 0; i < 200; i++) {
        if (i != 3) {
            assert(rid_slot_used(a.map, (uint32_t)menu[i]));
        }
    }
    /* A start menu that used the low slots up: refused. */
    *(uint32_t *)(a.map + RID_F_HEAD) = 0x10001;
    assert(!rid_apply(a.map, 0x10000) && !strcmp(rid_stage, "again_head"));
    test_rid_finish_reuse(&a, &b, saved_map);

    /* Regression: session 1 stayed inside block 0 (SECOND_BANK == NULL), give_low returned
     * the low range, menu moved head to 5112 <= base, and free < BLOCK_LAST - head + 1. */
    {
        test_rid_process s = test_rid_new(), f = test_rid_new();
        uint64_t old_s[40], old_f[40];
        static uint64_t ks[512], kf[512];
        test_rid_preload(&s, old_s, 40, 300);
        test_rid_preload(&f, old_f, 40, 900);
        rid_remove_native = test_rid_remove_native;
        InterlockedExchange(&rid_active, 1);
        InterlockedExchange(&rid_local_on, 0);
        rid_failures = 0;
        rid_base = 0x10000;
        rid_again_on = 0;
        rid_again_foreign = 0;
        assert(rid_apply(f.map, 0x10000));
        test_rid_select(f.map);
        const uint64_t fresh_b0 = test_rid_load(&f, old_f, 0, 50000, kf, 512);
        assert(rid_apply(s.map, 0x10000));
        test_rid_select(s.map);
        rid_mode = RID_SET;
        test_rid_load(&s, old_s, 0, 50000, ks, 512);
        /* Session 1 stayed inside block 0: block 1 is NULL. */
        void *second = NULL;
        memcpy(&second, s.map + RID_F_BLOCK1, 8);
        assert(s.blocks == 1 && !second);
        rid_again_on = 1;
        assert(rid_give_low(s.map));
        InterlockedExchange(&rid_active, 0);
        /* Advance menu head from 1 to 5112 (matching the report's head_before=5112 <= base), over the 40 at 301..340. */
        for (uint32_t slot = 1; slot < 5112u; slot += slot == 300u ? 41u : 1u) {
            assert((uint32_t)(test_rid_insert(&s) % (1u << 25)) == slot);
        }
        assert(rid_counts(s.map).head == 5112u);
        /* Live session 1 objects in block 0 still refused cleanly with again_used. */
        {
            const rid_counts_t x = rid_counts(s.map);
            assert(!rid_apply(s.map, 0x10000) && !strcmp(rid_stage, "again_used") && rid_again_used &&
                   rid_again_blocks == 0);
            const rid_counts_t y = rid_counts(s.map);
            assert(!memcmp(&x, &y, sizeof(x)));
        }
        /* Destroy session 1 objects; dropped shared slots leave free < BLOCK_LAST - 5112 + 1. */
        test_rid_all_gone(&s, 0x10000);
        assert(rid_counts(s.map).free < RID_BLOCK_LAST - 5112u + 1u);
        /* Without again_on, virgin check still refuses at free_count. */
        rid_again_on = 0;
        assert(!rid_apply(s.map, 0x10000) && !strcmp(rid_stage, "free_count"));
        /* With again_on = 1 and again_foreign = 0, rebuild recovers block 0 cleanly. */
        rid_again_on = 1;
        assert(rid_apply(s.map, 0x10000) && !strcmp(rid_stage, "set") && rid_head_before == 5112u &&
               !rid_again_used);
        for (uint32_t slot = 0x10000; slot <= 0x10000 + 50000u; slot += 997u) {
            assert(!rid_slot_used(s.map, slot) && !rid_slot_generation(s.map, slot));
        }
        InterlockedExchange(&rid_active, 1);
        rid_below_base = 0;
        assert(rid_walk(s.map));
        const uint64_t second_b0 = test_rid_load(&s, old_s, 0, 50000, ks, 512);
        assert(second_b0 == fresh_b0 && !memcmp(ks, kf, sizeof(ks)) && !rid_failures);
        test_rid_finish_reuse(&s, &f, saved_map);
    }
    puts("runtime IDs after menu reuse PASS");
}

/* native_gate_again_evict keeps the same ID sequence when the previous world leaves objects behind. */
static void test_rid_keep_four(unsigned char *map, uint64_t left[4]) {
    unsigned n = 0;
    for (uint32_t slot = 0x10000; slot <= RID_BLOCK_LAST && n < 3; slot += 0x3001) {
        if (rid_slot_used(map, slot)) {
            left[n++] = ((uint64_t)rid_slot_generation(map, slot) << 25) | slot;
        }
    }
    for (uint32_t slot = RID_BLOCK_LAST + 1; slot <= 2u * RID_BLOCK_LAST && n < 4; slot++) {
        if (rid_slot_used(map, slot)) {
            left[n++] = ((uint64_t)rid_slot_generation(map, slot) << 25) | slot;
        }
    }
    assert(n == 4);
    for (uint32_t slot = 0x10000; slot <= 2u * RID_BLOCK_LAST; slot++) {
        if (rid_slot_used(map, slot)) {
            const uint64_t id = ((uint64_t)rid_slot_generation(map, slot) << 25) | slot;
            if (id != left[0] && id != left[1] && id != left[2] && id != left[3]) {
                assert(test_rid_remove_native(map, id));
            }
        }
    }
}
static void test_runtime_ids_again_evict(void) {
    unsigned char *saved_map = test_rid_map();
    test_rid_process a = test_rid_new(), b = test_rid_new();
    uint64_t old[40];
    static uint64_t keep_a[512], keep_b[512];
    rid_again_evict = 0;
    rid_again_evicted = 0;
    const uint64_t fresh = test_rid_first_session(&a, &b, old, keep_a, keep_b);
    rid_again_on = 1;
    assert(rid_give_low(a.map));
    InterlockedExchange(&rid_active, 0);
    for (unsigned i = 0; i < 200; i++) {
        assert((uint32_t)(test_rid_insert(&a) % (1u << 25)) == 1 + i); /* the start menu's */
    }
    /* Keep three slots in block zero and one in the second block. */
    uint64_t left[4] = {0};
    test_rid_keep_four(a.map, left);
    const uint32_t live = *(uint32_t *)(a.map + RID_F_LIVE);
    {
        const rid_counts_t x = rid_counts(a.map);
        assert(!rid_apply(a.map, 0x10000) && !strcmp(rid_stage, "again_used") && rid_again_used == 4 &&
               !rid_again_evicted);
        const rid_counts_t y = rid_counts(a.map);
        assert(!memcmp(&x, &y, sizeof(x)));
    }
    void *second_bank = NULL;
    memcpy(&second_bank, a.map + RID_F_BLOCKS + 8u, 8);
    rid_again_evict = 1;
    assert(rid_apply(a.map, 0x10000) && rid_again_used == 4 && rid_again_evicted == 4 &&
           *(uint32_t *)(a.map + RID_F_LIVE) == live - 4u && !strcmp(rid_stage, "set"));
    for (unsigned i = 0; i < 3; i++) {
        assert(!rid_slot_used(a.map, (uint32_t)left[i] & 0x1ffffffu));
    }
    {
        char s[1024];
        assert(rid_status(s, sizeof(s)) && strstr(s, "again=1/low:") &&
               strstr(s, "/used:4/kept:1/evicted:4/back:0"));
    }
    /* The detached second bank goes back to X4's heap once. */
    rid_free_native = test_rid_freed;
    rid_spares_free();
    assert(test_rid_freed_bank == second_bank && rid_spare_back == 1 && !rid_spare_take());
    rid_free_native = NULL;
    a.blocks = 1;
    InterlockedExchange(&rid_active, 1);
    rid_below_base = 0;
    assert(rid_walk(a.map));
    const uint64_t second = test_rid_load(&a, old, 0, 1100000, keep_a, 512);
    assert(second == fresh && !memcmp(keep_a, keep_b, sizeof(keep_a)) && !rid_failures);
    rid_again_evict = 0;
    rid_again_evicted = 0;
    test_rid_finish_reuse(&a, &b, saved_map);
    puts("runtime IDs after eviction PASS");
}

/* One return: the stop, a menu that used `drain` low slots and kept every `keep`th, the old world gone but for
 * `left` slots, the next start (a new gate copy: its counters start at 0). */
static int test_rid_return(test_rid_process *p, uint32_t base, uint32_t drain, uint32_t keep, uint32_t left) {
    rid_mode = RID_SET;
    rid_low_given = 0;
    assert(rid_give_low(p->map));
    InterlockedExchange(&rid_active, 0);
    for (uint32_t i = 0; i < drain; i++) {
        const uint64_t id = test_rid_insert(p);
        if (!keep || i % keep) {
            assert(test_rid_remove_native(p->map, id));
        }
    }
    for (uint32_t slot = base; slot <= p->blocks * RID_BLOCK_LAST; slot++) {
        if (rid_slot(p->map, slot) && rid_slot_used(p->map, slot)) {
            const uint32_t gone = left ? 0u : 1u;
            left -= !gone;
            assert(!gone || test_rid_remove_native(p->map,
                                                   ((uint64_t)rid_slot_generation(p->map, slot) << 25) | slot));
        }
    }
    rid_again_foreign = 1; /* as the launcher asks it of every kept X4 */
    rid_again_evicted = 0;
    const int ok = rid_apply(p->map, base);
    if (ok) {
        p->blocks = 1;
        InterlockedExchange(&rid_active, 1);
        rid_below_base = 0;
        assert(rid_walk(p->map));
    }
    return ok;
}
/* Player reports and game c1igate-3-01: the second resync of one X4 was refused. Each return used 17,000 to 35,000
 * of the 65,536 low slots, and only the rest came back at the next stop. */
static void test_runtime_ids_again_many(void) {
    unsigned char *saved_map = test_rid_map();
    test_rid_process a = test_rid_new(), b = test_rid_new();
    uint64_t old[40], menu[40];
    static uint64_t keep_a[512], keep_b[512];
    const uint32_t base = RID_DEFAULT_BASE;
    test_rid_preload(&a, menu, 40, 300);
    test_rid_preload(&b, old, 40, 900);
    rid_remove_native = test_rid_remove_native;
    InterlockedExchange(&rid_active, 1);
    InterlockedExchange(&rid_local_on, 0);
    rid_failures = 0;
    rid_base = base;
    rid_again_on = rid_again_evict = 1;
    assert(rid_apply(b.map, base) && rid_low_room == base - 941u);
    test_rid_select(b.map);
    const uint64_t fresh = test_rid_load(&b, old, 0, 50000, keep_b, 512);
    assert(rid_apply(a.map, base));
    test_rid_select(a.map);
    assert(test_rid_load(&a, old, 0, 50000, keep_a, 512) == fresh);
    uint32_t kept = 40;
    for (unsigned round = 0; round < 8; round++) {
        /* What the return keeps: every 100th of 35,000. */
        assert(test_rid_return(&a, base, 35000, 100, 100) && !strcmp(rid_stage, "set"));
        assert(rid_low_given == base - 1u - kept && rid_low_room == rid_low_given - 35000u);
        assert(rid_again_used == 100 && rid_again_evicted == 100 && rid_again_foreign == 2);
        kept += 350;
        for (unsigned i = 0; i < 40; i++) {
            assert(rid_slot_used(a.map, (uint32_t)(menu[i] % (1u << 25))));
        }
        char s[1024], want[96];
        snprintf(want, sizeof(want), "/foreign:1:%u->65536/room:%u", (unsigned)rid_head_before,
                 (unsigned)rid_low_room);
        assert(rid_status(s, sizeof(s)) && strstr(s, want));
        assert(test_rid_load(&a, old, 0, 50000, keep_a, 512) == fresh && !rid_failures);
        assert(!memcmp(keep_a, keep_b, sizeof(keep_a)));
    }
    /* A return that uses more than the whole range: the menu's own may stand past it, so nothing is cleared. */
    assert(!test_rid_return(&a, base, 70000, 100, 100) && !strcmp(rid_stage, "again_foreign_used"));
    assert(rid_again_used == 100 && !rid_again_evicted && !rid_low_room && rid_counts(a.map).head > base);
    /* From the highest base a session can agree on there is room for 400,000 a return. */
    test_rid_process c = test_rid_new();
    test_rid_preload(&c, menu, 40, 300);
    InterlockedExchange(&rid_active, 1);
    rid_base = RID_BASE_MAX;
    rid_again_foreign = 0;
    assert(rid_apply(c.map, RID_BASE_MAX));
    test_rid_select(c.map);
    for (unsigned round = 0; round < 3; round++) {
        test_rid_load(&c, old, 0, 50000, keep_a, 512);
        assert(test_rid_return(&c, RID_BASE_MAX, 400000, 100, 100) && !strcmp(rid_stage, "set"));
        assert(rid_low_room == RID_BASE_MAX - 1u - 40u - round * 4000u - 400000u && !rid_failures);
    }
    test_rid_free_process(&c);
    test_rid_finish_reuse(&a, &b, saved_map);
    rid_again_foreign = rid_again_evict = 0;
    rid_again_evicted = 0;
    rid_floor_heads = 0;
    puts("runtime IDs after many returns PASS");
}

/* native_gate_again_foreign: the host's own X4 made a universe without runtime IDs before its session.
 * A head past the base restarts at the base; the load then matches a fresh X4. */
static void test_rid_universe(test_rid_process *p, uint32_t count) {
    for (uint32_t i = 0; i < count; i++) {
        test_rid_insert(p);
    }
    for (uint32_t slot = 1; slot <= p->blocks * RID_BLOCK_LAST; slot++) {
        if ((slot < 301u || slot > 340u) && rid_slot_used(p->map, slot)) { /* the menu's 301..340 stay */
            const uint64_t id = ((uint64_t)rid_slot_generation(p->map, slot) << 25) | slot;
            assert(test_rid_remove_native(p->map, id));
        }
    }
}
/* Mode 2 as today, then a live object in a high slot (a menu object after the quit): refused, unchanged. */
static void test_rid_foreign_refused(test_rid_process *a, uint32_t base) {
    const rid_counts_t x = rid_counts(a->map);
    assert(!rid_apply(a->map, base) && !strcmp(rid_stage, "again_head") && !rid_again_foreign);
    rid_counts_t now = rid_counts(a->map);
    assert(!memcmp(&x, &now, sizeof(x)));
    rid_again_foreign = 1;
    const uint64_t late = test_rid_insert(a);
    const rid_counts_t y = rid_counts(a->map);
    assert(!rid_apply(a->map, base) && !strcmp(rid_stage, "again_foreign_used") && rid_again_used == 1);
    assert(!rid_again_evicted && rid_again_foreign == 3 && rid_floor_heads == (uint64_t)y.head << 32);
    now = rid_counts(a->map);
    assert(!memcmp(&y, &now, sizeof(y)) && rid_slot_used(a->map, (uint32_t)(late % (1u << 25))));
    assert(test_rid_remove_native(a->map, late));
}
static void test_runtime_ids_again_foreign(void) {
    unsigned char *saved_map = test_rid_map();
    test_rid_process a = test_rid_new(), b = test_rid_new(), c = test_rid_new();
    const uint32_t base = 65536u;
    uint64_t old[40], menu_a[40], menu_c[40];
    static uint64_t keep_a[512], keep_b[512];
    test_rid_preload(&a, menu_a, 40, 300);
    test_rid_universe(&a, 1500000);
    test_rid_preload(&c, menu_c, 40, 300);
    test_rid_universe(&c, 900000); /* a universe that stayed in block 0 */
    assert(a.blocks == 2 && c.blocks == 1 && rid_counts(a.map).head > RID_BLOCK_LAST);
    assert(rid_counts(c.map).head > base);
    test_rid_preload(&b, old, 40, 900);
    rid_remove_native = test_rid_remove_native;
    InterlockedExchange(&rid_active, 1);
    InterlockedExchange(&rid_local_on, 0);
    rid_failures = 0;
    rid_base = base;
    rid_again_on = 0;
    assert(rid_apply(b.map, base)); /* the fresh X4's load */
    test_rid_select(b.map);
    const uint64_t fresh = test_rid_load(&b, old, 0, 1100000, keep_b, 512);
    test_rid_select(a.map);
    rid_again_on = rid_again_evict = 1; /* the kit's switches (mode 6) */
    test_rid_foreign_refused(&a, base);
    const uint32_t before = rid_counts(a.map).head; /* none left: the run from the base */
    assert(rid_apply(a.map, base) && !strcmp(rid_stage, "set") && rid_head_before == base && !rid_again_used);
    assert(rid_again_foreign == 3 && rid_floor_heads == ((uint64_t)before << 32 | base) && !rid_low_room);
    {
        char s[1024], want[64];
        snprintf(want, sizeof(want), "/foreign:2:%u->65536/room:0", (unsigned)before);
        assert(rid_status(s, sizeof(s)) && strstr(s, want));
    }
    for (unsigned i = 0; i < 40; i++) {
        assert(rid_slot_used(a.map, (uint32_t)(menu_a[i] % (1u << 25))));
    }
    a.blocks = 1;
    rid_mode = RID_SET;
    rid_below_base = 0;
    assert(rid_walk(a.map));
    const uint64_t second = test_rid_load(&a, old, 0, 1100000, keep_a, 512);
    assert(second == fresh && !memcmp(keep_a, keep_b, sizeof(keep_a)) && !rid_failures);
    rid_again_foreign = 1; /* block 0 only: the floor without a second block */
    assert(rid_apply(c.map, base) && !strcmp(rid_stage, "set") && rid_head_before == base);
    assert(rid_again_foreign == 3);
    rid_again_foreign = rid_again_evict = 0;
    rid_floor_heads = 0;
    test_rid_free_process(&c);
    test_rid_finish_reuse(&a, &b, saved_map);
    puts("runtime IDs after a foreign universe PASS");
}
