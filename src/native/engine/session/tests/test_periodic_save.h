/* session/periodic_save.h: the arming and the boundary with the engine's side replaced (synthetic: the checks and the save
 * are stand-ins that write a file where X4 would; nothing here shows what X4's save does). */
static int test_psave_checks_ok = 1, test_psave_save_ok = 1, test_psave_write = 1, test_psave_saves,
           test_psave_flag_seen = -1, test_psave_level_seen = -1;
static char test_psave_file[64], test_psave_title[64];
/* The hot-join save's stand-in (join_save_call): the level and controls-enabled byte its call sees. */
static int test_join_level_seen = -1, test_join_controls_seen = -1;
static unsigned char test_join_save_seen(const char *file, const char *title) {
    (void)file;
    (void)title;
    test_join_level_seen = psave_level_test ? (psave_level_test[0] == 0xbe ? psave_level_test[1] : 0) : -1;
    test_join_controls_seen =
            pnat_base ? (int)*(volatile unsigned char *)X4B(pnat_base, PFOOT_CONTROLS_ENABLED) : -1;
    return 1;
}
static WCHAR test_psave_dir[MAX_PATH];
static int test_psave_checks(char *why, size_t capacity) {
    if (!test_psave_checks_ok) {
        snprintf(why, capacity, "is_saving_possible_8");
    }
    return test_psave_checks_ok;
}
static int test_psave_save(const char *file, const char *title) {
    snprintf(test_psave_file, sizeof(test_psave_file), "%s", file);
    snprintf(test_psave_title, sizeof(test_psave_title), "%s", title);
    ++test_psave_saves;
    /* As X4's save: compresssaves (the stand-in byte) picks .xml.gz or .xml. */
    test_psave_flag_seen = psave_flag_test ? *psave_flag_test : -1;
    /* deflateInit2_'s level choice as the save sees it: L when it is 'mov esi,L', 0 when X4's own. */
    test_psave_level_seen = psave_level_test ? (psave_level_test[0] == 0xbe ? psave_level_test[1] : 0) : -1;
    if (test_psave_save_ok && test_psave_write) {
        WCHAR path[MAX_PATH];
        _snwprintf(path, MAX_PATH, L"%ls%hs.%ls", test_psave_dir, file,
                   test_psave_flag_seen == 0 ? L"xml" : L"xml.gz");
        static const unsigned char body[] = "periodic save";
        assert(join_file_write(path, body, sizeof(body) - 1));
    }
    return test_psave_save_ok;
}
/* A result whose ms (the save's own time: the stand-in writes a file, which can take a millisecond or more) reads '*'. */
static int test_psave_result_is(uint64_t tick, const char *want) {
    char out[256], masked[256];
    const char *bar = out;
    if (!psave_result(tick, out, sizeof(out))) {
        return 0;
    }
    for (int k = 0; k < 4 && bar; k++) {
        bar = strchr(bar, '|') ? strchr(bar, '|') + 1 : NULL;
    }
    const char *end = bar ? strchr(bar, '|') : NULL;
    if (!end) {
        return 0;
    }
    snprintf(masked, sizeof(masked), "%.*s*%s", (int)(bar - out), out, end);
    return !strcmp(masked, want);
}
/* Until every job's thread is over (ms each), 1 when they are. */
static int psave_hash_wait(DWORD ms) {
    for (int i = 0; i <= PSAVE_JOBS; i++) {
        if (psave_jobs[i].thread && WaitForSingleObject(psave_jobs[i].thread, ms) != WAIT_OBJECT_0) {
            return 0;
        }
    }
    return 1;
}
static void test_periodic_save(void) {
    WCHAR temp[MAX_PATH], path[MAX_PATH];
    char out[256], sha[65], expected[65];
    assert(GetTempPathW(MAX_PATH, temp));
    assert(_snwprintf(test_psave_dir, MAX_PATH, L"%lsx4lan-psave-%lu\\", temp,
                      (unsigned long)GetCurrentProcessId()) > 0);
    assert(CreateDirectoryW(test_psave_dir, NULL) || GetLastError() == ERROR_ALREADY_EXISTS);
    int (*const checks)(char *, size_t) = psave_checks;
    int (*const save)(const char *, const char *) = psave_save;
    psave_checks = test_psave_checks;
    psave_save = test_psave_save;
    memset(&psave, 0, sizeof(psave));
    psave_saves = psave_failures = 0;
    assert(psave_result(0, out, sizeof(out)) && !strcmp(out, "idle|0|0|-|0|-"));
    psave_boundary(5);
    assert(psave.state == PSAVE_IDLE && !test_psave_saves); /* nothing armed */
    /* Armed for 1800 (the folder without its separator): nothing before it, the save right after step 1800. */
    {
        WCHAR folder[MAX_PATH];
        wcscpy(folder, test_psave_dir);
        folder[wcslen(folder) - 1] = 0;
        psave_arm_at(1800, 0, folder, 0);
    }
    assert(psave.state == PSAVE_ARMED && !strcmp(psave.name, "s1800") &&
           psave.folder[wcslen(psave.folder) - 1] == L'\\');
    assert(psave_result(0, out, sizeof(out)) && !strcmp(out, "armed|1800|0|-|0|-") &&
           psave_result(1800, out, sizeof(out)) && !strcmp(out, "armed|1800|0|-|0|-"));
    psave_boundary(1798);
    psave_boundary(1799);
    assert(psave.state == PSAVE_ARMED && !test_psave_saves);
    /* X4's save at the boundary; its hash on the job's thread (held here by the test's event): the arming says 'saved'
     * at once, the job 'hashing' without bytes, hash or file until it is done; a new save can be armed meanwhile. */
    {
        char file[64];
        psave_hold_test = CreateEventW(NULL, TRUE, FALSE, NULL);
        assert(psave_hold_test);
        psave_boundary(1800);
        assert(psave.state == PSAVE_SAVED && test_psave_saves == 1 && !psave_saves && psave_jobs[0].thread &&
               !psave_file(1800, file, sizeof(file)) && !psave_file(0, file, sizeof(file)));
        assert(test_psave_result_is(0, "saved|1800|0|-|*|-"));
        assert(test_psave_result_is(1800, "hashing|1800|0|-|*|-"));
        assert(psave_result(1799, out, sizeof(out)) && !strcmp(out, "idle|1799|0|-|0|-"));
        psave_boundary(1801);
        assert(psave.state == PSAVE_SAVED && test_psave_saves == 1 && !psave_hash_wait(50));
        SetEvent(psave_hold_test);
        assert(psave_hash_wait(10000));
        CloseHandle(psave_hold_test);
        psave_hold_test = NULL;
        assert(test_psave_result_is(0, "saved|1800|0|-|*|-")); /* the arming's: as before the hash */
        assert(psave_file(1800, file, sizeof(file)) && !strcmp(file, "mpsave/s1800.xml.gz") &&
               psave_file(0, file, sizeof(file)));
    }
    assert(psave.state == PSAVE_SAVED && test_psave_saves == 1 && psave_saves == 1 && !psave_failures &&
           psave_jobs[0].bytes == 13);
    assert(!strcmp(test_psave_file, "mpsave\\s1800") && !strcmp(test_psave_title, "MP save 1800"));
    {
        static const unsigned char body[] = "periodic save";
        assert(digest_hex(body, sizeof(body) - 1, expected));
    }
    hex32(psave_jobs[0].sha, sha);
    assert(!strcmp(sha, expected));
    assert(psave_result(1800, out, sizeof(out)) && !strncmp(out, "done|1800|13|", 13) &&
           !strncmp(out + 13, expected, 64) && !strcmp(out + strlen(out) - 2, "|-"));
    psave_boundary(1800);
    psave_boundary(1801);
    assert(test_psave_saves == 1 && psave.state == PSAVE_SAVED); /* once */
    /* Refusals: the session runs on, the result names the reason. */
    psave_arm_at(3600, 0, test_psave_dir, 0);
    test_psave_checks_ok = 0;
    psave_boundary(3600);
    test_psave_checks_ok = 1;
    assert(psave.state == PSAVE_FAILED && !strcmp(psave.why, "is_saving_possible_8") &&
           test_psave_saves == 1 && psave_failures == 1);
    assert(psave_result(0, out, sizeof(out)) && !strcmp(out, "failed|3600|0|-|0|is_saving_possible_8"));
    assert(psave_result(3600, out, sizeof(out)) && !strcmp(out, "failed|3600|0|-|0|is_saving_possible_8"));
    psave_arm_at(5400, 0, test_psave_dir, 0);
    test_psave_save_ok = 0;
    psave_boundary(5400);
    test_psave_save_ok = 1;
    assert(psave.state == PSAVE_FAILED && !strcmp(psave.why, "engine_save") && test_psave_saves == 2);
    /* No file where X4 said it saved: the arming 'saved' (X4's save was made), the job failed (save_file). */
    psave_arm_at(7200, 0, test_psave_dir, 0);
    test_psave_write = 0;
    psave_boundary(7200);
    assert(psave_hash_wait(10000));
    test_psave_write = 1;
    assert(psave.state == PSAVE_SAVED && test_psave_saves == 3 &&
           test_psave_result_is(7200, "failed|7200|0|-|*|save_file"));
    psave_arm_at(9000, 0, test_psave_dir, 0);
    psave_boundary(9001); /* its tick went by without the boundary */
    assert(psave.state == PSAVE_FAILED && !strcmp(psave.why, "tick_passed") && test_psave_saves == 3 &&
           psave_failures == 4 && psave_saves == 1);
    /* The next arming after a failure saves again. */
    psave_arm_at(10800, 1800, test_psave_dir, 0);
    psave_boundary(10800);
    assert(psave_hash_wait(10000));
    assert(psave.state == PSAVE_SAVED && psave_saves == 2 && !psave.why[0] &&
           psave_result(10800, out, sizeof(out)) && !strncmp(out, "done|10800|13|", 14));
    /* ...and the save named as drop went with it (a drop that is not older is none). */
    _snwprintf(path, MAX_PATH, L"%lsmpsave\\s1800.xml.gz", test_psave_dir);
    assert(GetFileAttributesW(path) == INVALID_FILE_ATTRIBUTES);
    _snwprintf(path, MAX_PATH, L"%lsmpsave\\s10800.xml.gz", test_psave_dir);
    assert(GetFileAttributesW(path) != INVALID_FILE_ATTRIBUTES);
    psave_arm_at(12600, 12600, test_psave_dir, 0);
    assert(!psave.drop);
    psave.state = PSAVE_IDLE;
    _snwprintf(path, MAX_PATH, L"%lsmpsave\\s1800.xml.gz", test_psave_dir);
    DeleteFileW(path);
    _snwprintf(path, MAX_PATH, L"%lsmpsave\\s10800.xml.gz", test_psave_dir);
    DeleteFileW(path);
    /* Raw: X4's compresssaves byte is 0 for the save's call alone and back after it; the file is s<T>.xml, its hash the XML's,
     * even beside a stale s<T>.xml.gz of an older session. Not raw: the byte untouched, the .xml.gz. A profile whose byte is
     * off already: the .xml either way. No byte where the pin says: the save compressed as before, counted. */
    {
        static unsigned char flag;
        flag = 1;
        psave_flag_test = &flag;
        char file[64];
        static const unsigned char stale[] = "stale";
        _snwprintf(path, MAX_PATH, L"%lsmpsave\\s14400.xml.gz", test_psave_dir);
        assert(join_file_write(path, stale, sizeof(stale) - 1));
        assert(!psave_file(14400, file, sizeof(file))); /* nothing done */
        psave_arm_at(14400, 0, test_psave_dir, 0);
        psave.raw = 1;
        psave_boundary(14400);
        assert(psave_hash_wait(10000));
        psave_job *j = psave_job_of(14400);
        assert(j && psave_job_state(j) == PSAVE_DONE && test_psave_flag_seen == 0 && flag == 1 &&
               j->written_raw && j->bytes == 13 && !psave_raw_missing);
        hex32(j->sha, sha);
        assert(!strcmp(sha, expected));
        assert(psave_file(14400, file, sizeof(file)) && !strcmp(file, "mpsave/s14400.xml"));
        psave_arm_at(16200, 0, test_psave_dir, 0);
        psave_boundary(16200);
        assert(psave_hash_wait(10000));
        j = psave_job_of(16200);
        assert(j && psave_job_state(j) == PSAVE_DONE && test_psave_flag_seen == 1 && flag == 1 &&
               !j->written_raw);
        assert(psave_file(16200, file, sizeof(file)) && !strcmp(file, "mpsave/s16200.xml.gz") &&
               psave_file(0, file, sizeof(file)) && !strcmp(file, "mpsave/s16200.xml.gz"));
        assert(psave_file(14400, file, sizeof(file)) &&
               !strcmp(file, "mpsave/s14400.xml")); /* each save's own */
        flag = 0;
        psave_arm_at(18000, 0, test_psave_dir, 0);
        psave.raw = 1;
        psave_boundary(18000);
        assert(psave_hash_wait(10000));
        j = psave_job_of(18000);
        assert(j && psave_job_state(j) == PSAVE_DONE && test_psave_flag_seen == 0 && flag == 0 &&
               j->written_raw);
        psave_flag_test = NULL;
        psave_arm_at(19800, 0, test_psave_dir, 0);
        psave.raw = 1;
        psave_boundary(19800); /* the synthetic image has no such read */
        assert(psave_hash_wait(10000));
        j = psave_job_of(19800);
        assert(j && psave_job_state(j) == PSAVE_DONE && test_psave_flag_seen == -1 && !j->written_raw &&
               psave_raw_missing == 1);
        static const wchar_t *const made[] = {L"s14400.xml.gz", L"s14400.xml", L"s16200.xml.gz",
                                              L"s18000.xml", L"s19800.xml.gz"};
        for (unsigned i = 0; i < sizeof(made) / sizeof(*made); i++) {
            _snwprintf(path, MAX_PATH, L"%lsmpsave\\%ls", test_psave_dir, made[i]);
            assert(DeleteFileW(path));
        }
        psave_raw_missing = 0;
    }
    /* Gzip off the step: X4 writes the XML (the byte off for the call alone), the job compresses it with the gate's gzip writer
     * into s<T>.xml.gz (the same bytes as gzd_gzip of the XML, whatever its thread count), hashes the .gz and lets the XML go;
     * the file and the result name the .xml.gz. A profile whose byte is off already: a raw save, as before. */
    {
        static unsigned char flag;
        flag = 1;
        psave_flag_test = &flag;
        char file[64];
        static const unsigned char body[] = "periodic save";
        gzd_out z;
        assert(gzd_gzip(body, sizeof(body) - 1, 1, &z));
        unsigned char want[32];
        char wanthex[65];
        lockstep_sha256(z.data, z.size, want);
        hex32(want, wanthex);
        const LONG made = psave_gzip_saves;
        psave_arm_at(20700, 0, test_psave_dir, 0);
        psave.raw = 1;
        psave.gzip = 1;
        psave_boundary(20700);
        assert(psave_hash_wait(10000));
        psave_job *j = psave_job_of(20700);
        assert(j && psave_job_state(j) == PSAVE_DONE && test_psave_flag_seen == 0 && flag == 1 && j->gzip &&
               !j->written_raw && j->bytes == z.size);
        assert(!memcmp(j->sha, want, 32) && psave_gzip_saves == made + 1 && !psave_gzip_failed);
        assert(psave_file(20700, file, sizeof(file)) && !strcmp(file, "mpsave/s20700.xml.gz"));
        assert(psave_result(20700, out, sizeof(out)) && !strncmp(out, "done|20700|", 11) &&
               strstr(out, wanthex));
        _snwprintf(path, MAX_PATH, L"%lsmpsave\\s20700.xml.gz", test_psave_dir);
        {
            unsigned char *data = NULL;
            size_t size = 0;
            assert(join_file_read(path, &data, &size) && size == z.size && !memcmp(data, z.data, size));
            free(data);
        }
        assert(DeleteFileW(path));
        _snwprintf(path, MAX_PATH, L"%lsmpsave\\s20700.xml",
                   test_psave_dir); /* the XML's delete runs on a thread of its own */
        for (int i = 0; i < 200 && GetFileAttributesW(path) != INVALID_FILE_ATTRIBUTES; i++) {
            Sleep(10);
        }
        assert(GetFileAttributesW(path) == INVALID_FILE_ATTRIBUTES);
        flag = 0;
        psave_arm_at(20800, 0, test_psave_dir, 0);
        psave.raw = 1;
        psave.gzip = 1;
        psave_boundary(20800);
        assert(psave_hash_wait(10000));
        j = psave_job_of(20800);
        assert(j && psave_job_state(j) == PSAVE_DONE && !j->gzip && j->written_raw &&
               psave_gzip_saves == made + 1);
        _snwprintf(path, MAX_PATH, L"%lsmpsave\\s20800.xml", test_psave_dir);
        assert(DeleteFileW(path));
        free(z.data);
        psave_flag_test = NULL;
        /* The volume's answer is a yes or a no on any folder (the test PC's temp folder: whatever its disk is). */
        const int v = psave_gzip_volume(test_psave_dir);
        assert(v == 0 || v == 1);
        psave_gzip_volume_test = 0;
        assert(!psave_gzip_volume(test_psave_dir));
        psave_gzip_volume_test = -1;
    }
    /* Level: deflateInit2_'s level choice is 'mov esi,L' for the save's call alone and back after it; no level: untouched;
     * raw wins (no compression to set); bytes that are not the expected ones: X4's own level, counted. */
    {
        static unsigned char code[11], flag;
        memcpy(code, psave_level_form, 11);
        psave_level_test = code;
        psave_arm_at(21600, 0, test_psave_dir, 0);
        psave.level = 1;
        psave_boundary(21600);
        assert(psave_hash_wait(10000));
        assert(test_psave_level_seen == 1 && !memcmp(code, psave_level_form, 11) && psave_level_saves == 1 &&
               !psave_level_missing);
        psave_arm_at(23400, 0, test_psave_dir, 0);
        psave_boundary(23400);
        assert(psave_hash_wait(10000));
        assert(test_psave_level_seen == 0 && psave_level_saves == 1 && !memcmp(code, psave_level_form, 11));
        flag = 1;
        psave_flag_test = &flag;
        psave_arm_at(25200, 0, test_psave_dir, 0);
        psave.level = 9;
        psave.raw = 1;
        psave_boundary(25200);
        assert(psave_hash_wait(10000));
        assert(test_psave_level_seen == 0 && test_psave_flag_seen == 0 && flag == 1 &&
               psave_level_saves == 1);
        psave_flag_test = NULL;
        code[4] = 1;
        psave_arm_at(27000, 0, test_psave_dir, 0);
        psave.level = 1;
        psave_boundary(27000);
        assert(psave_hash_wait(10000));
        assert(test_psave_level_seen == 0 && code[4] == 1 && psave_level_missing == 1 &&
               psave_level_saves == 1);
        psave_level_test = NULL;
        psave_level_missing = psave_level_saves = 0;
        /* The hot-join save (join_save_leveled, gate.join_save_level): the same bytes for its call alone. */
        memcpy(code, psave_level_form, 11);
        psave_level_test = code;
        unsigned char (*const prior)(const char *, const char *) = join_save_call;
        join_save_call = test_join_save_seen;
        join_save_level = 1;
        assert(join_save_leveled("mpjoin/j", "MP join") && test_join_level_seen == 1 &&
               !memcmp(code, psave_level_form, 11));
        assert(join_level_saves == 1 && !join_level_missing);
        join_save_level = 0;
        assert(join_save_leveled("mpjoin/j", "MP join") && test_join_level_seen == 0 &&
               join_level_saves == 1);
        code[4] = 1;
        join_save_level = 1;
        assert(join_save_leveled("mpjoin/j", "MP join") && test_join_level_seen == 0 && code[4] == 1);
        assert(join_level_missing == 1 && join_level_saves == 1);
        /* Slot 1 canonical controls-enabled byte (0x2f4b7e0) during join_save_with_tls: a seated slot 2..N
         * saver holds 1 locally, yet Player::Save must see 0 when slot 1 walks and 1 when slot 1 sits,
         * restoring the caller's byte in __finally. */
        {
            unsigned char *const base_was = pnat_base;
            const int armed_was = pfoot_armed;
            const unsigned state_was = pfoot_state;
            static unsigned char fake_controls_page[16];
            pnat_base = fake_controls_page - PFOOT_CONTROLS_ENABLED;
            pfoot_armed = 1;
            fake_controls_page[0] = 1;
            pfoot_state = PFOOT_WALKING;
            test_join_controls_seen = -1;
            assert(join_save_with_tls("mpsave/s", "MP save", 0) && test_join_controls_seen == 0 &&
                   fake_controls_page[0] == 1);
            fake_controls_page[0] = 0;
            pfoot_state = PFOOT_SEATED;
            test_join_controls_seen = -1;
            assert(join_save_with_tls("mpsave/s", "MP save", 0) && test_join_controls_seen == 1 &&
                   fake_controls_page[0] == 0);
            pfoot_state = PFOOT_DOCKED;
            test_join_controls_seen = -1;
            assert(join_save_with_tls("mpsave/s", "MP save", 0) && test_join_controls_seen == 1 &&
                   fake_controls_page[0] == 0);
            pfoot_state = state_was;
            pfoot_armed = armed_was;
            pnat_base = base_was;
        }
        join_save_call = prior;
        join_save_level = 0;
        join_level_saves = join_level_missing = 0;
        psave_level_test = NULL;
        static const wchar_t *const made[] = {L"s21600.xml.gz", L"s23400.xml.gz", L"s25200.xml",
                                              L"s27000.xml.gz"};
        for (unsigned i = 0; i < sizeof(made) / sizeof(*made); i++) {
            _snwprintf(path, MAX_PATH, L"%lsmpsave\\%ls", test_psave_dir, made[i]);
            assert(DeleteFileW(path));
        }
    }
    /* Eight jobs still hashing (held): the ninth save hashes on the step, in the slot kept for it; all named by their tick;
     * then the oldest finished job's slot is the next one taken. */
    {
        psave_hold_test = CreateEventW(NULL, TRUE, FALSE, NULL);
        assert(psave_hold_test);
        char file[64];
        for (int i = 0; i <= PSAVE_JOBS; i++) {
            psave_arm_at(30000 + i, 0, test_psave_dir, 0);
            psave_boundary(30000 + i);
            assert(psave.state == PSAVE_SAVED);
        }
        assert(psave_jobs_inline == 1 && psave_job_of(30000 + PSAVE_JOBS) == &psave_jobs[PSAVE_JOBS] &&
               !psave_jobs[PSAVE_JOBS].thread);
        assert(psave_result(30000 + PSAVE_JOBS, out, sizeof(out)) && !strncmp(out, "done|30008|13|", 14));
        for (int i = 0; i < PSAVE_JOBS; i++) {
            assert(psave_result(30000 + i, out, sizeof(out)) && !strncmp(out, "hashing|", 8));
        }
        SetEvent(psave_hold_test);
        assert(psave_hash_wait(10000));
        CloseHandle(psave_hold_test);
        psave_hold_test = NULL;
        for (int i = 0; i <= PSAVE_JOBS; i++) {
            assert(psave_result(30000 + i, out, sizeof(out)) && !strncmp(out, "done|", 5));
            _snwprintf(path, MAX_PATH, L"%lsmpsave\\s%d.xml.gz", test_psave_dir, 30000 + i);
            assert(DeleteFileW(path));
        }
        const unsigned oldest = psave_job_of(30000)->seq;
        psave_arm_at(40000, 0, test_psave_dir, 0);
        test_psave_write = 0;
        psave_boundary(40000);
        assert(psave_hash_wait(10000));
        test_psave_write = 1;
        assert(!psave_job_of(30000) && psave_job_of(40000)->seq > oldest && psave_jobs_inline == 1 &&
               !psave_file(40000, file, sizeof(file)));
        psave_jobs_inline = 0;
    }
    /* The file hash (BCrypt's; the portable one's answer): a file over two of its 4 MB reads and an empty one. */
    {
        const size_t n = (9u << 20) + 12345u;
        unsigned char *body = malloc(n), want[32], got[32];
        uint64_t bytes = 0;
        assert(body);
        for (size_t i = 0; i < n; i++) {
            body[i] = (unsigned char)((i * 2654435761u) >> 13);
        }
        _snwprintf(path, MAX_PATH, L"%lshash.bin", test_psave_dir);
        assert(join_file_write(path, body, n));
        lockstep_sha256_ctx c;
        lockstep_sha256_init(&c);
        lockstep_sha256_update(&c, body, n);
        lockstep_sha256_final(&c, want);
        assert(join_file_sha(path, got, &bytes) && bytes == n && !memcmp(got, want, 32));
        assert(join_file_write(path, body, 0) && join_file_sha(path, got, &bytes) && !bytes);
        lockstep_sha256_init(&c);
        lockstep_sha256_final(&c, want);
        assert(!memcmp(got, want, 32));
        assert(DeleteFileW(path) && !join_file_sha(path, got, &bytes));
        free(body);
    }
    _snwprintf(path, MAX_PATH, L"%lsmpsave", test_psave_dir);
    RemoveDirectoryW(path);
    RemoveDirectoryW(test_psave_dir);
    for (int i = 0; i <= PSAVE_JOBS; i++) {
        if (psave_jobs[i].thread) {
            CloseHandle(psave_jobs[i].thread);
        }
    }
    memset(psave_jobs, 0, sizeof(psave_jobs));
    psave_job_seq = 0;
    psave_checks = checks;
    psave_save = save;
    memset(&psave, 0, sizeof(psave));
    psave_saves = psave_failures = 0;
    puts("periodic save: arming, the save after step T, once, the older save dropped; refusals named (checks, engine save, file, tick passed); "
         "raw: the compress byte off for the call alone, s<T>.xml; gzip off the step: the XML gzipped by the job into s<T>.xml.gz "
         "(gzd's bytes, the .gz's hash), the XML deleted; the hash on a job's thread ('saved' at once, the job hashing "
         "until done, each save's result and file by its tick, a ninth on the step); the deflate level for the save's call "
         "alone (raw wins, other bytes counted); the file hash over 4 MB reads PASS");
}
/* On X4.exe: GameClass::Save's read of compresssaves, and the byte it reads: RVA 0x2f4b9bd in 9.00, 0x2f4b9bf in the
 * hotfix (the build's own RVA: the build tables map code, not this byte of .data). */
static unsigned char *test_pmath_map(const char *path); /* determinism/float/tests/test_portable_math.h */
static void test_periodic_save_native_image(const char *path) {
    unsigned char *const prior = image;
    image = test_pmath_map(path);
    unsigned char *const flag = psave_compress_flag();
    assert(flag && flag > image);
    const size_t rva = (size_t)(flag - image);
    assert(rva == (x4_build ? 0x2f4b9bfu : 0x2f4b9bdu));
    unsigned char *const level =
            psave_level_site(); /* deflateInit2_'s level choice, at the build's place of 0x12d52b6 */
    assert(level && level > image);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    puts("periodic save native image: the save's compresssaves read and its byte; deflateInit2_'s level choice PASS");
}
