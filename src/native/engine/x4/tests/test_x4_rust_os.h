/* Batch R3 against C's own Windows calls (x4/src/selftest/os.rs): thread::wait_any =
 * WaitForMultipleObjects(.., FALSE, ..); os::cpu_has_cmpxchg16b = IsProcessorFeaturePresent;
 * the process heap; reserve + commit at a chosen address; run-time-sized pages; utf8_to_utf16 =
 * MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, .., -1, ..); File = CreateFileW(CREATE_ALWAYS)
 * + WriteFile; the BCrypt SHA-256 stream; Lua::push_status_text = pushlstring(out, n > 0 ? n : 0);
 * another thread's stack walk; the process figures and NT queries of step_watch.
 * Included after the Lua stand-in of test_x4_rust.c. */

uint32_t x4_test_wait_any(void *const *handles, size_t count, uint32_t milliseconds);
int x4_test_cmpxchg16b(void);
unsigned char *x4_test_heap_alloc(size_t bytes);
int x4_test_heap_free(unsigned char *block);
unsigned char *x4_test_reserve(uintptr_t at, size_t bytes, size_t offset, size_t commit);
unsigned char *x4_test_alloc(size_t bytes);
int x4_test_utf16(const unsigned char *text, size_t length, uint16_t *wide, size_t capacity);
int x4_test_file(const uint16_t *path, size_t units, const unsigned char *data, const size_t *parts,
                 size_t n);
int x4_test_sha256(const unsigned char *data, size_t length, size_t split, unsigned char *out);
int x4_test_file_write(const uint16_t *path, size_t units, const unsigned char *data, size_t size,
                       size_t piece);
int64_t x4_test_file_read(const uint16_t *path, size_t units, unsigned char *out, size_t capacity);
int x4_test_file_sha(const uint16_t *path, size_t units, size_t chunk, unsigned char *sha, uint64_t *bytes);
uint32_t x4_test_files_r9(const uint16_t *dir, size_t dir_units, const uint16_t *path, size_t units);
int x4_test_memory_ex(uint64_t *out);
int x4_test_write_bytes(unsigned char *dest, const unsigned char *source, size_t length);
int x4_test_write_u32(unsigned char *dest, uint32_t value);
uint32_t x4_test_volume(const uint16_t *path, size_t units, uint16_t *root, size_t capacity,
                        const uint16_t *device, size_t device_units, uint64_t *free_bytes, int *penalty);
int x4_test_lua_text(lua_State *L, size_t capacity, const unsigned char *text, size_t length);
uint64_t *x4_test_run_table(size_t count, size_t *room);
void x4_test_run_rooms(uint64_t *out);
void *(*x4_test_sha_roots(void **algorithm))[4];
uint32_t x4_test_r16(const void *at, uint16_t *name, size_t capacity, const uint16_t *path, size_t units,
                     uint64_t *out);
size_t x4_test_walk_thread(uint32_t id, uint64_t lo, uint64_t hi, uint64_t *pcs, size_t capacity);

static void test_ro_wait_any(void) {
    HANDLE events[3];
    for (int i = 0; i < 3; i++) {
        events[i] = CreateEventW(NULL, TRUE, FALSE, NULL);
        assert(events[i]);
    }
    assert(x4_test_wait_any(events, 3, 0) == WaitForMultipleObjects(3, events, FALSE, 0));
    assert(x4_test_wait_any(events, 3, 0) == WAIT_TIMEOUT);
    SetEvent(events[2]);
    assert(x4_test_wait_any(events, 3, 0) == WAIT_OBJECT_0 + 2);
    SetEvent(events[1]);
    assert(x4_test_wait_any(events, 3, 5) == WaitForMultipleObjects(3, events, FALSE, 5));
    assert(x4_test_wait_any(events, 3, 5) == WAIT_OBJECT_0 + 1);
    assert(x4_test_wait_any(events, 0, 0) == WaitForMultipleObjects(0, events, FALSE, 0));
    for (int i = 0; i < 3; i++) {
        CloseHandle(events[i]);
    }
}

static void test_ro_heap_and_pages(void) {
    assert(x4_test_cmpxchg16b() == (IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128) != 0));
    unsigned char *block = x4_test_heap_alloc(104 * 256);
    assert(block && HeapSize(GetProcessHeap(), 0, block) >= 104 * 256);
    memset(block, 0x5a, 104 * 256);
    assert(x4_test_heap_free(block) == 1);
    unsigned char *c_block = HeapAlloc(GetProcessHeap(), 0, 64);
    assert(c_block && x4_test_heap_free(c_block) == 1);
    unsigned char *probe = VirtualAlloc(NULL, 1u << 24, MEM_RESERVE, PAGE_NOACCESS);
    assert(probe && VirtualFree(probe, 0, MEM_RELEASE));
    unsigned char *region = x4_test_reserve((uintptr_t)probe, 1u << 24, 0x10000, 0x200);
    assert(region == probe);
    MEMORY_BASIC_INFORMATION info;
    assert(VirtualQuery(region + 0x10000, &info, sizeof(info)) && info.State == MEM_COMMIT &&
           info.Protect == PAGE_READWRITE && region[0x10000] == 0 && region[0x101ff] == 0);
    assert(VirtualQuery(region, &info, sizeof(info)) && info.State == MEM_RESERVE);
    region[0x10010] = 7;
    assert(VirtualFree(region, 0, MEM_RELEASE));
    unsigned char *pages = x4_test_alloc(3 * 4096 + 5);
    assert(pages && VirtualQuery(pages, &info, sizeof(info)) && info.State == MEM_COMMIT &&
           info.Protect == PAGE_READWRITE && info.RegionSize >= 4 * 4096 && pages[4 * 4096 - 1] == 0);
    assert(VirtualFree(pages, 0, MEM_RELEASE));
    size_t room = 0;
    uint64_t *table = x4_test_run_table(1000, &room);
    assert(table && room == 8192 / sizeof(*table) && table[999] == 0xabc && table[0] == 0 &&
           table[1023] == 0);
    assert(VirtualFree(table, 0, MEM_RELEASE));
}

static void test_ro_utf16(void) {
    static const char *texts[] = {"abc", "", "Gr\xc3\xbc\xc3\x9f\x65", "\xff", "abcd", "\xe2\x82\xac x"};
    static const size_t capacities[] = {1, 3, 4, 5, 6, 64};
    unsigned cases = 0;
    for (size_t t = 0; t < sizeof(texts) / sizeof(*texts); t++) {
        for (size_t k = 0; k < sizeof(capacities) / sizeof(*capacities); k++) {
            uint16_t c_wide[64], rust_wide[64];
            memset(c_wide, 0xee, sizeof(c_wide));
            memset(rust_wide, 0xee, sizeof(rust_wide));
            const int c = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, texts[t], -1, (wchar_t *)c_wide,
                                              (int)capacities[k]);
            const int rust = x4_test_utf16((const unsigned char *)texts[t], strlen(texts[t]), rust_wide,
                                           capacities[k]);
            assert(c == rust);
            assert(!c || !memcmp(c_wide, rust_wide, (size_t)c * sizeof(*c_wide)));
            ++cases;
        }
    }
    printf("rust os: utf8_to_utf16 answers as MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, -1) on %u "
           "cases (whole, empty, invalid, too small) PASS\n",
           cases);
}

static size_t test_ro_read_back(const wchar_t *path, unsigned char *out, size_t capacity) {
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    assert(file != INVALID_HANDLE_VALUE);
    DWORD done = 0;
    assert(ReadFile(file, out, (DWORD)capacity, &done, NULL));
    CloseHandle(file);
    return done;
}

static void test_ro_file(void) {
    wchar_t path[MAX_PATH];
    const DWORD n = GetTempPathW(MAX_PATH - 32, path);
    assert(n && n < MAX_PATH - 32);
    wcscpy(path + n, L"x4_test_rust_os.bin");
    const size_t units = wcslen(path) + 1;
    static const unsigned char data[] = "abcdefghij";
    const size_t parts[] = {3, 0, 5};
    unsigned char back[32];
    assert(x4_test_file((const uint16_t *)path, units, data, parts, 3) == 1);
    assert(test_ro_read_back(path, back, sizeof(back)) == 8 && !memcmp(back, "abcdefgh", 8));
    assert(x4_test_file((const uint16_t *)path, units, data + 4, parts, 1) == 1); /* CREATE_ALWAYS empties */
    assert(test_ro_read_back(path, back, sizeof(back)) == 3 && !memcmp(back, "efg", 3));
    assert(x4_test_file((const uint16_t *)path, units - 1, data, parts, 1) == 0); /* no terminating 0 */
    assert(DeleteFileW(path));
    printf("rust os: File writes what CreateFileW(CREATE_ALWAYS) + WriteFile write (parts, empty part, "
           "overwrite); wait_any, the process heap, reserve + commit, alloc as Windows answers C PASS\n");
}

static void test_ro_sha256_c(const unsigned char *data, size_t length, unsigned char out[32]) {
    BCRYPT_ALG_HANDLE algorithm = NULL;
    BCRYPT_HASH_HANDLE hash = NULL;
    assert(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_SHA256_ALGORITHM, NULL, 0) >= 0);
    assert(BCryptCreateHash(algorithm, &hash, NULL, 0, NULL, 0, BCRYPT_HASH_REUSABLE_FLAG) >= 0);
    assert(BCryptHashData(hash, (PUCHAR)data, (ULONG)length, 0) >= 0);
    assert(BCryptFinishHash(hash, out, 32, 0) >= 0);
    BCryptDestroyHash(hash);
    BCryptCloseAlgorithmProvider(algorithm, 0);
}

static void test_ro_sha256(void) {
    static const unsigned char abc_digest[32] = {
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
            0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad};
    unsigned char out[64], c[32];
    assert(x4_test_sha256((const unsigned char *)"abc", 3, 1, out) == 1);
    assert(!memcmp(out, abc_digest, 32) && !memcmp(out + 32, abc_digest, 32));
    unsigned char data[1000];
    for (size_t i = 0; i < sizeof(data); i++) {
        data[i] = (unsigned char)(i * 7 + 3);
    }
    static const size_t lengths[] = {0, 1, 63, 64, 65, 1000};
    for (size_t l = 0; l < sizeof(lengths) / sizeof(*lengths); l++) {
        test_ro_sha256_c(data, lengths[l], c);
        assert(x4_test_sha256(data, lengths[l], lengths[l] / 3, out) == 1);
        assert(!memcmp(out, c, 32) && !memcmp(out + 32, c, 32));
    }
    printf("rust os: the BCrypt SHA-256 stream hashes as C's (\"abc\", 6 lengths in two parts, the object "
           "reused) PASS\n");
}

/* Batch R15: RunTable's noted room (at / set_at ask Windows nothing) and world_hash's roots array state. */
static void test_ro_r15(void) {
    uint64_t rooms[5] = {0};
    x4_test_run_rooms(rooms);
    assert(rooms[0] == 8192 && rooms[1] == 1024 && rooms[2] == 0x5eed && rooms[3] == 0 && rooms[4] == 4096);
    BCRYPT_ALG_HANDLE algorithm = NULL;
    BCRYPT_HASH_HANDLE(*roots)[4] = x4_test_sha_roots(&algorithm);
    assert(algorithm && roots && !(*roots)[0] && !(*roots)[1] && (*roots)[2] && !(*roots)[3]);
    /* The handles are x4::crypto's own streams, not BCrypt's: their digests are its unit tests' (FIPS 180-4). */
    memset(*roots, 0, sizeof(*roots));
    printf("rust os: RunTable notes its room at allocate (8 KiB for 1000 u64, 1024 records, forgotten at "
           "release) and [Option<Sha256Hash>; 4] is C's BCRYPT_HASH_HANDLE[4] "
           "PASS\n");
}

/* Batch R8: the join's file write, read and SHA-256 written with os::File (x4/src/selftest/files.rs). */
static void test_ro_files_path(wchar_t *path, const wchar_t *name) {
    const DWORD n = GetTempPathW(MAX_PATH - 40, path);
    assert(n && n < MAX_PATH - 40);
    wcscpy(path + n, name);
}

static void test_ro_files(void) {
    wchar_t path[MAX_PATH], temp[MAX_PATH + 8], missing[MAX_PATH];
    test_ro_files_path(path, L"x4_test_rust_r8.bin");
    test_ro_files_path(missing, L"x4_test_rust_r8_none.bin");
    wcscpy(temp, path);
    wcscat(temp, L".tmp");
    const size_t units = wcslen(path) + 1;
    static unsigned char data[10000], back[16384];
    for (size_t i = 0; i < sizeof(data); i++) {
        data[i] = (unsigned char)(i * 13 + 5);
    }
    static const size_t pieces[] = {3000, 10000, 1};
    for (size_t p = 0; p < sizeof(pieces) / sizeof(*pieces); p++) {
        assert(x4_test_file((const uint16_t *)path, units, data + 1, &pieces[0], 1) == 1); /* an old file */
        assert(x4_test_file_write((const uint16_t *)path, units, data, sizeof(data), pieces[p]) == 1);
        assert(test_ro_read_back(path, back, sizeof(back)) == sizeof(data));
        assert(!memcmp(back, data, sizeof(data)));
        assert(GetFileAttributesW(temp) == INVALID_FILE_ATTRIBUTES); /* the temporary file was moved */
    }
    assert(x4_test_file_write((const uint16_t *)path, units - 1, data, sizeof(data), 100) == 0); /* no 0 */
    memset(back, 0, sizeof(back));
    assert(x4_test_file_read((const uint16_t *)path, units, back, sizeof(back)) == (int64_t)sizeof(data));
    assert(!memcmp(back, data, sizeof(data)));
    assert(x4_test_file_read((const uint16_t *)path, units, back, sizeof(data) - 1) == -1); /* too small */
    assert(x4_test_file_read((const uint16_t *)missing, wcslen(missing) + 1, back, sizeof(back)) == -1);
    unsigned char sha[32], c[32];
    uint64_t bytes = 0;
    test_ro_sha256_c(data, sizeof(data), c);
    static const size_t chunks[] = {1000, 4096, 7};
    for (size_t k = 0; k < sizeof(chunks) / sizeof(*chunks); k++) {
        memset(sha, 0, sizeof(sha));
        assert(x4_test_file_sha((const uint16_t *)path, units, chunks[k], sha, &bytes) == 1);
        assert(bytes == sizeof(data) && !memcmp(sha, c, 32));
    }
    assert(x4_test_file_sha((const uint16_t *)missing, wcslen(missing) + 1, 1000, sha, &bytes) == 0);
    /* an empty file: the read refuses it (C's size <= 0), the hash is SHA-256 of nothing */
    const size_t none = 0;
    assert(x4_test_file((const uint16_t *)path, units, data, &none, 1) == 1);
    assert(x4_test_file_read((const uint16_t *)path, units, back, sizeof(back)) == -1);
    test_ro_sha256_c(data, 0, c);
    assert(x4_test_file_sha((const uint16_t *)path, units, 1000, sha, &bytes) == 1);
    assert(bytes == 0 && !memcmp(sha, c, 32));
    assert(DeleteFileW(path));
    printf("rust os: R8 files: a private temporary file written in pieces, flushed and moved over the old "
           "one, the whole-file read and the streamed one-stream SHA-256 as C's calls give (3 piece sizes, "
           "3 chunk sizes, missing, too small, empty) PASS\n");
}

static void test_ro_files_r9(void) {
    /* Batch R9: the join's folder, delete, seek and priority calls; mem_count's private bytes */
    wchar_t dir[MAX_PATH], inside[MAX_PATH + 16];
    test_ro_files_path(dir, L"x4_test_rust_r9_dir");
    RemoveDirectoryW(dir); /* a folder left by an earlier run */
    wcscpy(inside, dir);
    wcscat(inside, L"\\r9.bin");
    const int before = GetThreadPriority(GetCurrentThread());
    assert(x4_test_files_r9((const uint16_t *)dir, wcslen(dir) + 1, (const uint16_t *)inside,
                            wcslen(inside) + 1) == 0x1ff);
    assert(GetThreadPriority(GetCurrentThread()) == THREAD_PRIORITY_LOWEST);
    assert(SetThreadPriority(GetCurrentThread(), before));
    assert(GetFileAttributesW(inside) == INVALID_FILE_ATTRIBUTES && RemoveDirectoryW(dir));
    PROCESS_MEMORY_COUNTERS_EX m0, m1;
    uint64_t rust[3];
    memset(&m0, 0, sizeof(m0));
    m0.cb = sizeof(m0);
    m1 = m0;
    assert(K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&m0, sizeof(m0)));
    assert(x4_test_memory_ex(rust) == 1);
    assert(K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&m1, sizeof(m1)));
    const uint64_t slack = 64u << 20; /* the process may move a little between the three calls */
    assert(rust[2] && rust[2] + slack >= m0.PrivateUsage && rust[2] <= m1.PrivateUsage + slack);
    assert(rust[0] && rust[0] + slack >= m0.WorkingSetSize && rust[0] <= m1.WorkingSetSize + slack);
    assert(rust[1] >= rust[0] && rust[1] + slack >= m0.PeakWorkingSetSize);
    printf("rust os: R9 create_directory (made, already there), file_attributes, File::seek, delete_file, "
           "thread::current().set_priority and process_memory_ex (PrivateUsage, cb 80) as C's calls PASS\n");
}

/* C's own write into memory, as predict_write / hitn_write / pfire_write_byte make it. */
static int test_ro_c_write(void *destination, const void *source, size_t bytes) {
    SIZE_T done = 0;
    return WriteProcessMemory(GetCurrentProcess(), destination, source, bytes, &done) && done == bytes;
}

/* Batch R10: Address::write_bytes / write against C's WriteProcessMemory on four kinds of page and NULL; the
 * answers on the four pages (bit k). */
static int test_ro_r10_writes(void) {
    static const DWORD protections[4] = {PAGE_READWRITE, PAGE_EXECUTE_READ, PAGE_READONLY, PAGE_NOACCESS};
    unsigned char bytes[6]; /* 0x11, 0x22 .. 0x66, made here (no byte literal for the build table) */
    for (unsigned i = 0; i < sizeof(bytes); i++) {
        bytes[i] = (unsigned char)(0x11u * (i + 1u));
    }
    int answers = 0;
    for (int k = 0; k < 4; k++) {
        unsigned char *c_page = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        unsigned char *r_page = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        DWORD old;
        assert(c_page && r_page);
        memset(c_page, 0xcc, 4096);
        memset(r_page, 0xcc, 4096);
        assert(VirtualProtect(c_page, 4096, protections[k], &old) &&
               VirtualProtect(r_page, 4096, protections[k], &old));
        const int c_ok = test_ro_c_write(c_page + 4093, bytes, sizeof(bytes) - 3);
        const int r_ok = x4_test_write_bytes(r_page + 4093, bytes, sizeof(bytes) - 3);
        const uint32_t word = 0xa1b2c3d4u;
        const int c_ok32 = test_ro_c_write(c_page + 7, &word, 4);
        const int r_ok32 = x4_test_write_u32(r_page + 7, word);
        assert(c_ok == r_ok && c_ok32 == r_ok32);
        DWORD now_c, now_r;
        assert(VirtualProtect(c_page, 4096, PAGE_READWRITE, &now_c) &&
               VirtualProtect(r_page, 4096, PAGE_READWRITE, &now_r));
        assert(now_c == now_r); /* the protection Windows left: the same after both writes */
        assert(!memcmp(c_page, r_page, 4096));
        if (k < 2) {
            assert(r_ok && r_ok32 && !memcmp(r_page + 4093, bytes, 3) && !memcmp(r_page + 7, &word, 4));
        }
        answers |= r_ok << k;
        assert(VirtualFree(c_page, 0, MEM_RELEASE) && VirtualFree(r_page, 0, MEM_RELEASE));
    }
    /* across a page end into a reserved page: refused by both */
    unsigned char *reserved = VirtualAlloc(NULL, 8192, MEM_RESERVE, PAGE_NOACCESS);
    assert(reserved && VirtualAlloc(reserved, 4096, MEM_COMMIT, PAGE_READWRITE));
    assert(test_ro_c_write(reserved + 4094, bytes, 4) == x4_test_write_bytes(reserved + 4094, bytes, 4));
    assert(!x4_test_write_bytes(reserved + 4094, bytes, 4) && !x4_test_write_bytes(NULL, bytes, 1));
    assert(VirtualFree(reserved, 0, MEM_RELEASE));
    return answers;
}

/* Batch R10: periodic_save's volume calls against C's on the temp folder; 1 when the seek query worked. */
static int test_ro_r10_volume(void) {
    wchar_t folder[MAX_PATH], c_root[MAX_PATH], r_root[MAX_PATH], device[MAX_PATH];
    assert(GetTempPathW(MAX_PATH, folder));
    ULARGE_INTEGER c_free;
    assert(GetVolumePathNameW(folder, c_root, MAX_PATH));
    assert(GetDiskFreeSpaceExW(folder, &c_free, NULL, NULL));
    assert(c_root[1] == L':');
    _snwprintf(device, MAX_PATH, L"\\\\.\\%c:", c_root[0]);
    int c_penalty = -1, c_query = 0;
    HANDLE h = CreateFileW(device, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, 0, NULL);
    if (h != INVALID_HANDLE_VALUE) {
        STORAGE_PROPERTY_QUERY q;
        memset(&q, 0, sizeof(q));
        q.PropertyId = StorageDeviceSeekPenaltyProperty;
        q.QueryType = PropertyStandardQuery;
        DEVICE_SEEK_PENALTY_DESCRIPTOR d;
        memset(&d, 0, sizeof(d));
        DWORD got = 0;
        const BOOL ok =
                DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q, sizeof(q), &d, sizeof(d), &got, NULL);
        CloseHandle(h);
        assert(sizeof(q) == 12 && sizeof(d) == 12);
        c_query = ok && got >= sizeof(d);
        c_penalty = d.IncursSeekPenalty ? 1 : 0;
    }
    uint64_t r_free = 0;
    int r_penalty = -1;
    const uint32_t bits =
            x4_test_volume((const uint16_t *)folder, wcslen(folder) + 1, (uint16_t *)r_root, MAX_PATH,
                           (const uint16_t *)device, wcslen(device) + 1, &r_free, &r_penalty);
    assert((bits & 3) == 3 && !wcscmp(c_root, r_root));
    const uint64_t slack = 1u << 30; /* other programs write meanwhile */
    assert(r_free + slack >= c_free.QuadPart && r_free <= c_free.QuadPart + slack);
    assert(!!(bits & 4) == c_query && (!c_query || r_penalty == c_penalty));
    assert(x4_test_volume((const uint16_t *)L"Q", 1, (uint16_t *)r_root, MAX_PATH,
                          (const uint16_t *)L"\\\\.\\", 1, &r_free,
                          &r_penalty) == 0); /* paths without their 0: refused before any call */
    return c_query;
}

static void test_ro_r10(void) {
    const int answers = test_ro_r10_writes(), c_query = test_ro_r10_volume();
    printf("rust os: R10 Address::write_bytes / write as C's WriteProcessMemory (read-write, code, "
           "read-only, no-access pages: answers %x; reserved, NULL), volume_path, disk_free_for_caller, "
           "drive_seek_penalty (query %d) as C's calls PASS\n",
           answers, c_query);
}

/* The C twin of x4_test_lua_text: a status method that always pushes text. */
static int test_ro_c_lua_text(lua_State *L, size_t capacity, const char *text) {
    char out[256];
    capacity = capacity < sizeof(out) ? capacity : sizeof(out);
    out[0] = 0;
    status_row row = status_begin(out, capacity);
    if (*text) {
        status_key(&row, "text");
        status_append_format(&row, "%s", text);
    }
    const int n = srow_done("lua_test_text", out, capacity, status_end(&row));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}

static void test_ro_lua_text(void) {
    static const char *texts[] = {"", "abc", "a longer text of thirty-one by"};
    static const size_t capacities[] = {1, 8, 12, 40, 256};
    char c_log[sizeof(test_rs_lua_log)];
    unsigned calls = 0;
    for (size_t t = 0; t < sizeof(texts) / sizeof(*texts); t++) {
        for (size_t k = 0; k < sizeof(capacities) / sizeof(*capacities); k++) {
            test_rs_lua_at = 0;
            test_rs_lua_log[0] = 0;
            assert(test_ro_c_lua_text(NULL, capacities[k], texts[t]) == 1);
            memcpy(c_log, test_rs_lua_log, sizeof(c_log));
            test_rs_lua_at = 0;
            test_rs_lua_log[0] = 0;
            assert(x4_test_lua_text(NULL, capacities[k], (const unsigned char *)texts[t], strlen(texts[t])) ==
                   1);
            if (strcmp(c_log, test_rs_lua_log)) {
                printf("rust lua text: C %s\nrust lua text: Rust %s\n", c_log, test_rs_lua_log);
                assert(0);
            }
            ++calls;
        }
    }
    printf("rust lua: push_status_text pushes what C's pushlstring(out, n > 0 ? n : 0) pushes "
           "on %u calls PASS\n",
           calls);
}

/* ---- another thread's stack: thread::open + Context::frames + step_at = step_watch's swatch_walk ---- */

static HANDLE test_ro_walk_go;
static volatile LONG test_ro_walk_ready;
static uint64_t test_ro_walk_lo, test_ro_walk_hi;
__attribute__((noinline)) static DWORD test_ro_walk_wait(int depth) {
    if (depth > 0) {
        const DWORD r = test_ro_walk_wait(depth - 1);
        __asm__ volatile("" ::: "memory");
        return r + 1;
    }
    NT_TIB *tib = (NT_TIB *)NtCurrentTeb();
    test_ro_walk_lo = (uint64_t)(uintptr_t)tib->StackLimit;
    test_ro_walk_hi = (uint64_t)(uintptr_t)tib->StackBase;
    InterlockedExchange(&test_ro_walk_ready, 1);
    return WaitForSingleObject(test_ro_walk_go, INFINITE);
}
static DWORD WINAPI test_ro_walk_thread(LPVOID unused) {
    (void)unused;
    return test_ro_walk_wait(4);
}
/* The C walk of a context, as swatch_walk does it. */
static size_t test_ro_c_walk(CONTEXT *c, uint64_t lo, uint64_t hi, uint64_t *pcs, size_t capacity) {
    size_t n = 0;
    while (n < capacity && c->Rip) {
        const DWORD64 pc = c->Rip;
        pcs[n++] = pc;
        if (!lo || c->Rsp < lo || c->Rsp + 8 > hi) {
            break;
        }
        DWORD64 module = 0;
        PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(n > 1 ? pc - 1 : pc, &module, NULL);
        if (fn) {
            PVOID handler = NULL;
            DWORD64 frame = 0;
            RtlVirtualUnwind(UNW_FLAG_NHANDLER, module, pc, fn, c, &handler, &frame, NULL);
        } else {
            DWORD64 back = 0;
            if (!read_local((const void *)(uintptr_t)c->Rsp, &back, 8)) {
                break;
            }
            c->Rip = back;
            c->Rsp += 8;
        }
        if (c->Rip && (c->Rsp < lo || c->Rsp > hi)) {
            break;
        }
    }
    return n;
}
static void test_ro_walk(void) {
    test_ro_walk_go = CreateEventW(NULL, TRUE, FALSE, NULL);
    DWORD id = 0;
    HANDLE thread = CreateThread(NULL, 0, test_ro_walk_thread, NULL, 0, &id);
    assert(test_ro_walk_go && thread);
    while (!InterlockedCompareExchange(&test_ro_walk_ready, 0, 0)) {
        Sleep(1);
    }
    Sleep(20); /* in WaitForSingleObject by now */
    uint64_t c_pcs[32], rust_pcs[32];
    CONTEXT c;
    memset(&c, 0, sizeof(c));
    c.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER;
    assert(SuspendThread(thread) != (DWORD)-1 && GetThreadContext(thread, &c));
    ResumeThread(thread);
    const size_t c_n = test_ro_c_walk(&c, test_ro_walk_lo, test_ro_walk_hi, c_pcs, 32);
    const size_t rust_n = x4_test_walk_thread(id, test_ro_walk_lo, test_ro_walk_hi, rust_pcs, 32);
    assert(c_n >= 6 && c_n == rust_n && !memcmp(c_pcs, rust_pcs, c_n * sizeof(*c_pcs)));
    assert(x4_test_walk_thread(0, 0, 0, rust_pcs, 32) == 0); /* no such thread */
    SetEvent(test_ro_walk_go);
    WaitForSingleObject(thread, INFINITE);
    CloseHandle(thread);
    CloseHandle(test_ro_walk_go);
    printf("rust os: another thread's stack walked from its registers (open, suspend, context, "
           "step at pc - 1 within its stack bounds) as step_watch's C walks it: %zu frames PASS\n",
           c_n);
}

/* ---- step_watch's process figures and NT queries ---- */

uint32_t x4_test_figures(void *thread, uint64_t *out, char *name, size_t capacity);
int32_t x4_test_nt_thread(const void *function, void *thread, uint32_t class_, void *buffer, size_t length,
                          uint32_t *got);
int32_t x4_test_nt_system(const void *function, uint32_t class_, void *buffer, size_t length, uint32_t *need);
int64_t x4_test_unicode_in(const void *buffer, size_t length, uint16_t *out, size_t capacity);

static void test_ro_figures(void) {
    uint64_t out[16];
    char name[64], c_name[64];
    memset(out, 0, sizeof(out));
    HANDLE self = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, FALSE, GetCurrentThreadId());
    assert(self && x4_test_figures(self, out, name, sizeof(name)) == 127);
    PROCESS_MEMORY_COUNTERS m = {.cb = sizeof(m)};
    assert(K32GetProcessMemoryInfo(GetCurrentProcess(), &m, sizeof(m)));
    assert(out[0] && out[0] <= m.PageFaultCount && out[1] == m.PeakWorkingSetSize && out[2] && out[3]);
    MEMORYSTATUSEX s = {.dwLength = sizeof(s)};
    assert(GlobalMemoryStatusEx(&s) && out[5] <= 100 && out[4]);
    FILETIME c, e, k, u;
    assert(GetProcessTimes(GetCurrentProcess(), &c, &e, &k, &u) && out[8] + out[9] > 0);
    assert(GetThreadTimes(self, &c, &e, &k, &u));
    SYSTEMTIME t;
    GetSystemTime(&t);
    assert(out[11] == t.wYear && out[12] == t.wMonth);
    HMODULE handles[256];
    DWORD bytes = 0;
    assert(K32EnumProcessModules(GetCurrentProcess(), handles, sizeof(handles), &bytes));
    assert(out[13] == bytes / sizeof(HMODULE) && out[14] == (uint64_t)(uintptr_t)handles[0]);
    const DWORD n = K32GetModuleBaseNameA(GetCurrentProcess(), handles[0], c_name, sizeof(c_name));
    assert(n && out[15] == n && !strcmp(name, c_name));
    CloseHandle(self);
}

static void test_ro_nt(void) {
    const void *thread_query =
            (const void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtQueryInformationThread");
    const void *system_query =
            (const void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtQuerySystemInformation");
    assert(thread_query && system_query);
    HANDLE self = OpenThread(THREAD_QUERY_INFORMATION, FALSE, GetCurrentThreadId());
    unsigned char info[48];
    uint32_t got = 0;
    memset(info, 0, sizeof(info));
    assert(x4_test_nt_thread(thread_query, self, 0, info, sizeof(info), &got) >= 0 && got == sizeof(info));
    void *teb = NULL;
    memcpy(&teb, info + 8, 8);
    assert(teb == (void *)NtCurrentTeb());
    uint32_t need = 0;
    unsigned char small[64];
    assert(x4_test_nt_system(system_query, 5, small, sizeof(small), &need) == (int32_t)0xC0000004L &&
           need > 64);
    assert(x4_test_nt_system(NULL, 5, small, sizeof(small), &need) == -1);
    CloseHandle(self);
    unsigned char buffer[64];
    memset(buffer, 0, sizeof(buffer));
    const uint16_t text[3] = {'A', 's', 0};
    memcpy(buffer + 16, text, sizeof(text));
    const uint16_t length = 4;
    const unsigned char *at = buffer + 16;
    memcpy(buffer, &length, 2);
    memcpy(buffer + 8, &at, 8);
    uint16_t units[8];
    assert(x4_test_unicode_in(buffer, sizeof(buffer), units, 8) == 2);
    assert(units[0] == 'A' && units[1] == 's');
    assert(x4_test_unicode_in(buffer, 17, units, 8) == -1); /* the text lies outside the buffer */
    printf("rust os: the process figures (memory, machine memory, I/O, times, UTC, modules and their "
           "names) and the NT queries (a thread's TEB, a short system buffer, a UNICODE_STRING inside "
           "its buffer) as C's PASS\n");
}

/* Batch R16: crash_note's calls (filter, vectored handler, a context here, module of an address, append,
 * exit code). */
static void test_ro_r16(void) {
    wchar_t path[MAX_PATH];
    test_ro_files_path(path, L"x4_test_rust_r16.txt");
    DeleteFileW(path);
    uint16_t name[MAX_PATH];
    uint64_t out[3] = {0};
    const uint32_t bits = x4_test_r16((const void *)(uintptr_t)test_ro_r16, name, MAX_PATH,
                                      (const uint16_t *)path, wcslen(path) + 1, out);
    HMODULE module = NULL;
    WCHAR c_name[MAX_PATH];
    assert(GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                      GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                              (LPCWSTR)(uintptr_t)test_ro_r16, &module));
    const DWORD c_length = GetModuleFileNameW(module, c_name, MAX_PATH);
    assert(out[0] == (uint64_t)(uintptr_t)module && out[1] == c_length &&
           !memcmp(name, c_name, c_length * 2));
    assert(out[2] == STILL_ACTIVE && bits == 7);
    unsigned char back[16];
    assert(test_ro_read_back(path, back, sizeof(back)) == 4 && !memcmp(back, "abcd", 4));
    DeleteFileW(path);
    printf("rust os: R16 crash_note calls as C's (module of an address + its file name, exit code %llu, "
           "two appends, "
           "our filter read back, a raise continued by the vectored handler, the caller's exception through "
           "Handler::call with a step up) PASS\n",
           (unsigned long long)out[2]);
}

/* Batch R22 (core/tick's pacing nap, core/timer_resolution's winmm and power calls): the waitable timer set
 * relative and waited, the process pseudo-handle, LoadLibraryW and GetProcAddress on its base, as C's. */
void x4_test_r22(const wchar_t *dll, size_t units, const char *name, uint64_t *out);
static void test_ro_r22(void) {
    static const wchar_t dll[] = L"kernel32.dll";
    uint64_t out[7] = {0};
    x4_test_r22(dll, sizeof(dll) / sizeof(dll[0]), "GetTickCount", out);
    HMODULE kernel = LoadLibraryW(dll);
    assert(out[0] == 1 && out[1] == 1 && out[2] == WAIT_OBJECT_0);
    assert(out[3] == (uint64_t)(uintptr_t)GetCurrentProcess());
    assert(kernel && out[4] == (uint64_t)(uintptr_t)kernel);
    assert(out[5] == (uint64_t)(uintptr_t)(void *)GetProcAddress(kernel, "GetTickCount") && out[5]);
    assert(out[6] <= 1);
    x4_test_r22(dll, sizeof(dll) / sizeof(dll[0]) - 1, "GetTickCount", out); /* no terminating 0: refused */
    assert(out[4] == 0 && out[5] == 0);
    printf("rust os: R22 waitable timer (high resolution) set 100 us ahead and waited, YieldProcessor / "
           "SwitchToThread, GetCurrentProcess, LoadLibraryW + GetProcAddress on its base as C's PASS\n");
}

/* Batch R25 (core/cpu_home): process id, tick counts, a process opened to wait on, processor
 * groups, affinity masks, GetLogicalProcessorInformationEx's two calls, the thread's ideal
 * processor, a named mapping's view, as C's. */
void x4_test_r25(const wchar_t *name, size_t units, unsigned char *info, size_t info_bytes, uint64_t *out);
static void test_ro_r25(void) {
    static const wchar_t name[] = L"Local\\x4mp-test-r25";
    static unsigned char info[1u << 16], mine[1u << 16];
    uint64_t out[14] = {0};
    const ULONGLONG t0 = GetTickCount64();
    x4_test_r25(name, sizeof(name) / sizeof(name[0]), info, sizeof(info), out);
    assert(out[0] == GetCurrentProcessId() && out[2] >= t0 && out[2] - t0 < 5000);
    assert((DWORD)(out[1] - (uint32_t)t0) < 5000u);
    assert(out[3] == WAIT_TIMEOUT && out[4] == 0 && out[5] == GetActiveProcessorGroupCount());
    DWORD_PTR process = 0, system = 0;
    assert(GetProcessAffinityMask(GetCurrentProcess(), &process, &system) && out[6] == process &&
           out[7] == system);
    DWORD size = 0;
    GetLogicalProcessorInformationEx(RelationAll, NULL, &size);
    assert(size && out[8] == size && size <= sizeof(mine));
    assert(GetLogicalProcessorInformationEx(RelationAll, (SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX *)mine,
                                            &size));
    assert(out[9] == size && !memcmp(info, mine, size));
    assert(out[10] != (DWORD)-1 && out[11] == 0);
    HANDLE m = OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name);
    const uint32_t *view = m ? (const uint32_t *)MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, 64) : NULL;
    assert(out[12] && out[13] && view && *view == 0x2525u);
    UnmapViewOfFile(view);
    UnmapViewOfFile((void *)(uintptr_t)out[12]);
    CloseHandle(m);
    CloseHandle((HANDLE)(uintptr_t)out[13]);
    out[12] = out[13] = 7;
    x4_test_r25(name, sizeof(name) / sizeof(name[0]) - 1, info, sizeof(info), out); /* no terminating 0 */
    assert(out[12] == 7 && out[13] == 7); /* refused: no mapping, the slots untouched */
    printf("rust os: R25 process id, GetTickCount / 64, OpenProcess(SYNCHRONIZE) waited, processor groups, "
           "affinity masks, RelationAll as C's, ideal processor, a named mapping's view PASS\n");
}

/* Batch R26 (session/periodic_save): x4::os::WideFormat against this program's CRT _snwprintf, every
 * size from 1 to past the text (fits with its 0, exactly fills without it, -1 when longer), the four
 * path forms. */
int x4_test_r26(int which, const wchar_t *wide, const char *ansi, uint64_t number, wchar_t *out,
                size_t units);
static void test_ro_r26(void) {
    static wchar_t folder[64] = L"C:\\Users\\x\\saves\\", base[64] = L"C:\\save";
    static const char name[64] = "quick_7", high[64] = "\xe9";
    for (int which = 0; which < 4; which++) {
        for (size_t units = 1; units < 40; units++) {
            wchar_t a[48], b[48];
            for (unsigned k = 0; k < 48; k++) {
                a[k] = b[k] = 0x7777;
            }
            int c = -2;
            switch (which) {
                case 0:
                    c = _snwprintf(a, units, L"%lsmpsave", folder);
                    break;
                case 1:
                    c = _snwprintf(a, units, L"%ls\\%hs.xml", base, name);
                    break;
                case 2:
                    c = _snwprintf(a, units, L"%ls\\s%llu.%ls", base, 18446744073709551615ull, base);
                    break;
                default:
                    c = _snwprintf(a, units, L"\\\\.\\%c:", folder[0]);
                    break;
            }
            const wchar_t *const wide = which == 1 || which == 2 ? base : folder;
            const int r = x4_test_r26(which, wide, name, 18446744073709551615ull, b, units);
            assert(r == c && !memcmp(a, b, sizeof(a)));
        }
    }
    /* %hs of a byte >= 0x80 depends on the CRT's locale: shown, not asserted */
    wchar_t ca[4] = {0}, cb[4] = {0};
    const int na = _snwprintf(ca, 4, L"%hs", high), nb = x4_test_r26(4, base, high, 0, cb, 4);
    printf("rust os: R26 note: %%hs of byte 0xe9: CRT %d unit %04x, WideFormat %d unit %04x\n", na, ca[0], nb,
           cb[0]);
    printf("rust os: R26 WideFormat as the CRT's _snwprintf (%%ls %%hs %%llu %%c; fits, exactly full, -1 "
           "longer) PASS\n");
}

static void test_rs_os(void) {
    test_ro_wait_any();
    test_ro_heap_and_pages();
    test_ro_utf16();
    test_ro_file();
    test_ro_sha256();
    test_ro_r15();
    test_ro_files();
    test_ro_files_r9();
    test_ro_r16();
    test_ro_r10();
    test_ro_r22();
    test_ro_r25();
    test_ro_r26();
    test_ro_lua_text();
    test_ro_walk();
    test_ro_figures();
    test_ro_nt();
}
