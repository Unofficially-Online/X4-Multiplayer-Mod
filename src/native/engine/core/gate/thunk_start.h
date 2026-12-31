/* Gate, part: the thunk page (make_thunk_using, make_thunk) and the start (enable_path_experiment,
 * start_gate). */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (thunks_make, gates_start) */
typedef LPVOID(WINAPI *thunk_allocate_fn)(LPVOID, SIZE_T, DWORD, DWORD);
typedef BOOL(WINAPI *thunk_protect_fn)(LPVOID, SIZE_T, DWORD, PDWORD);
typedef BOOL(WINAPI *thunk_flush_fn)(HANDLE, LPCVOID, SIZE_T);
typedef BOOL(WINAPI *thunk_free_fn)(LPVOID, SIZE_T, DWORD);
/* A page within rel32 reach of the frame call, searched outward in 64 KiB steps; read and execute only. */
static unsigned char *make_thunk_using(thunk_allocate_fn allocate, thunk_protect_fn protect,
                                       thunk_flush_fn flush, thunk_free_fn release) {
    uintptr_t at = (uintptr_t)(X4P(CALL_RVA)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    allocate((void *)candidate, THUNK_PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            DWORD old;
            if (!thunk_prepare_page(p) || !protect(p, THUNK_PAGE_SIZE, PAGE_EXECUTE_READ, &old) ||
                !flush(GetCurrentProcess(), p, THUNK_PAGE_SIZE) || !thunk_page_rx(p)) {
                release(p, 0, MEM_RELEASE);
                return NULL;
            }
            return p;
        }
    }
    return NULL;
}
static unsigned char *make_thunk(void) {
    return make_thunk_using(VirtualAlloc, VirtualProtect, FlushInstructionCache, VirtualFree);
}

/* ---- Start ---- */

/* The serial pathing pass: X4's release call goes through the thunk's pointer at +32 (path_release).
 * options: 1 joins the pass at the gate, 2 seeds the MoveWorker's RNG word (test only). */
static int enable_path_experiment(unsigned options) {
    if (!stats.active || GetCurrentThreadId() != ui_thread ||
        !IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)) {
        return 0;
    }
    if (!hash_ok(X4P(0xef4609), 24, "9521924be3f2996ee22a20824955a1792ccacf464894df9c1f7ce1cf90c56103") ||
        !hash_ok(X4P(0xeac170), 123, "8487d9a8922f92b790f68759933ac3011a10746f828a634ffc5fcb68ab24bd36") ||
        !hash_ok(X4P(0xeabf00), 610, "ab33c0bdd8e30609ba6f21c60741387dcec42558efd38d3e7749185ef2d937ce")) {
        return 0;
    }
    /* The gate thunk's permanent page also holds this indirect-call pointer. */
    if (!thunk_slot_ready(32)) {
        return 0;
    }
    intptr_t distance = (intptr_t)(thunk + 32) - (intptr_t)(X4P(0xef461a));
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    memcpy(&path_original, X4P(0xef4610), 16);
    path_patched = path_original;
    int32_t relative = (int32_t)distance;
    memcpy((unsigned char *)&path_patched + 6, &relative, 4);
    if (!swap_path(path_original, path_patched)) {
        return 0;
    }
    path_options = options;
    path_installed = 1;
    return 1;
}
/* Check the arguments, verify X4, open the relay socket, make the thunk, patch the frame call: 0, a stop. */
static int start_gate(unsigned slot, unsigned port, const char *token, unsigned timeout,
                      const char *initial_digest, int boot) {
    if (used || slot < 1 || slot > wire_clients || (wire_lookahead && wire_version != 3) ||
        (wcg.armed && wire_version != 3) || !peer_config_ok() || (wire_adaptive && peer_on()) ||
        port < 1024 || port > 65535 || timeout < 1000 || timeout > 300000 || !valid_hex(token, 32) ||
        !valid_hex(initial_digest, 64)) {
        return 10;
    }
    if (!verify()) {
        return 11;
    }
    if (!boot &&
        (*(unsigned short *)(X4P(0xfa3302)) != 0x9066 || *(double *)(X4P(0x6adfc60)) != gate_tick_dt())) {
        return 12;
    }
    void *table = *(void **)(X4P(TABLE_RVA));
    if (!table || (!boot && *(int *)((unsigned char *)table + 0x130))) {
        return 13;
    }
    if (GetModuleHandleW(L"x4lan_hooks_64.dll")) {
        return 14;
    }
    HMODULE pin;
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                            (LPCWSTR)(void *)start_gate, &pin)) {
        return 15;
    }
    if (boot && !install_dt()) {
        return 27;
    }
    WSADATA w;
    if (WSAStartup(MAKEWORD(2, 2), &w)) {
        restore_dt();
        return 16;
    }
    connection = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    if (connection == INVALID_SOCKET) {
        WSACleanup();
        restore_dt();
        return 17;
    }
    {
        /* No WSAECONNRESET on later receives after an ICMP port unreachable (matches nat_net.h). */
        BOOL off = FALSE;
        DWORD unused = 0;
        WSAIoctl(connection, SIO_UDP_CONNRESET, &off, sizeof(off), NULL, 0, &unused, NULL, NULL);
    }
    struct sockaddr_in remote;
    memset(&remote, 0, sizeof(remote));
    remote.sin_family = AF_INET;
    remote.sin_port = htons((u_short)port);
    remote.sin_addr.s_addr = relay_address ? relay_address : htonl(INADDR_LOOPBACK);
    DWORD receive_timeout = 25;
    if (setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, (const char *)&receive_timeout,
                   sizeof(receive_timeout))) {
        finish(77);
        return 77;
    }
    /* It is read once a step, and what the other players tell comes in one go (core/net/bulk_lane.h): Windows has room for 64 KB
     * unless it is asked for more. A smaller one than asked for does no harm: what is lost is asked for again. */
    const int receive_bytes = 1 << 20;
    setsockopt(connection, SOL_SOCKET, SO_RCVBUF, (const char *)&receive_bytes, sizeof(receive_bytes));
    if (connect(connection, (struct sockaddr *)&remote, sizeof(remote))) {
        finish(18);
        return 18;
    }
    thunk = make_thunk();
    if (!thunk) {
        finish(19);
        return 19;
    }
    memcpy(&original_word, X4P(WORD_RVA), 8);
    patched_word = original_word;
    int32_t rel = (int32_t)(thunk - (X4P(CALL_RVA) + 5));
    memcpy((unsigned char *)&patched_word + 3, &rel, 4);
    memset(&stats, 0, sizeof(stats));
    stats.slot = slot;
    strcpy(secret, token);
    strcpy(digest, initial_digest);
    lookahead_reset();
    adapt_reset();
    strcpy(initial_state_digest, initial_digest);
    remote_port = port;
    ui_thread = GetCurrentThreadId();
    timeout_ms = timeout;
    stats.active = 1;
    used = 1;
    boot_mode = boot;
    boot_started = GetTickCount64();
    if (!swap_word(original_word, patched_word)) {
        finish(20);
        return 20;
    }
    if (InterlockedCompareExchange(&crash_note_armed, 0, 0)) {
        pgone_install(); /* X4 verified: the player-gone guard (with the note) */
    }
    installed = 1;
    join_fmt_stand(); /* no text X4 makes of an infinite number ends it */
    if (boot && wire_clients > 1 && (!minimize_arm() || !sl_setup_arm())) {
        finish(20);
        return 20;
    }
    if (boot) {
        quit_shapes_stand();
    }
    return 0;
}
#endif
