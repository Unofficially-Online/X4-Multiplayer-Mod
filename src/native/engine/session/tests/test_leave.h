/* session/leave.h: X4's module state and its pin, the world gone (the flag, the latch, another universe), nothing before the
 * session plays, and the relay told once. */
static unsigned char test_leave_client[LEAVE_MODULE + 8], test_leave_module[LEAVE_STATE + 4];
static void test_leave_code(void) {
    unsigned char *p = X4P(LEAVE_QUIT_MODULE);
    const int32_t d = X4D(LEAVE_CLIENT, LEAVE_QUIT_MODULE + 7u);
    memcpy(p, "\x48\x8b\x05", 3);
    memcpy(p + 3, &d, 4);
    memcpy(p + 7, leave_shape, sizeof(leave_shape));
}
static int test_leave_datagrams(SOCKET s, char *out, size_t capacity) {
    int n = 0;
    for (;;) {
        const int got = recv(s, out, (int)capacity - 1, 0);
        if (got <= 0) {
            return n;
        }
        out[got] = 0;
        ++n;
    }
}
static void test_leave(void) {
    const __typeof__(stats) kept = stats;
    const int kept_boot = boot_mode, kept_phase = boot_phase;
    const DWORD kept_main = main_thread;
    unsigned char code[7 + sizeof(leave_shape)];
    memcpy(code, X4P(LEAVE_QUIT_MODULE), sizeof(code));
    void *kept_client = *(void **)X4P(LEAVE_CLIENT), *kept_universe = *(void **)X4P(LEAVE_UNIVERSE);
    uint32_t *flags = (uint32_t *)X4P(MT_APP_FLAGS), kept_flags = *flags;
    int one = 1, two = 2;
    unsigned char *module = test_leave_module;
    memcpy(test_leave_client + LEAVE_MODULE, &module, 8);
    *(void **)X4P(LEAVE_CLIENT) = test_leave_client;
    *(void **)X4P(LEAVE_UNIVERSE) = &one;
    *flags = 0x20;
    uint32_t state = 1;
    memcpy(test_leave_module + LEAVE_STATE, &state, 4);
    stats.active = 1;
    stats.issued = 100;
    stats.slot = 2;
    boot_mode = 1;
    boot_phase = 3;
    leave_pin = 0;
    leave_went = leave_told = 0;
    leave_universe = NULL;
    crash_note_left = 0;
    test_leave_code();
    assert(leave_state() == 1 && leave_pin == 1 && !leave_due() && leave_universe == &one &&
           !crash_note_left);
    /* Quit (3) and Exit to main menu (2), the world whole; nothing at tick 0, while loading, or once stopped. */
    for (state = 2; state <= 3; state++) {
        memcpy(test_leave_module + LEAVE_STATE, &state, 4);
        crash_note_left = 0;
        assert(leave_due() && crash_note_left);
        stats.issued = 0;
        assert(!leave_due());
        stats.issued = 100;
        boot_phase = 2;
        assert(!leave_due());
        boot_phase = 3;
        stats.active = 0;
        assert(!leave_due());
        stats.active = 1;
    }
    /* Code that is not the expected one: the state is not read. */
    X4P(LEAVE_QUIT_MODULE)[8] ^= 1;
    leave_pin = 0;
    assert(!leave_state() && leave_pin == -1 && !leave_due());
    X4P(LEAVE_QUIT_MODULE)[8] ^= 1;
    X4P(LEAVE_QUIT_MODULE)[3] ^= 1;
    leave_pin = 0;
    assert(!leave_state() && leave_pin == -1);
    X4P(LEAVE_QUIT_MODULE)[3] ^= 1;
    /* The fallback: the flag now; the flag seen by the frame wait and down again; another universe, or none. */
    leave_pin = -1;
    *flags = 0x28;
    assert(leave_due());
    *flags = 0x20;
    assert(!leave_due());
    stats.issued = 0;
    *flags = 0x28;
    leave_watch();
    stats.issued = 100;
    *flags = 0x20;
    assert(!leave_went); /* the session's own load */
    *flags = 0x28;
    leave_watch();
    *flags = 0x20;
    assert(leave_went && leave_due());
    leave_went = 0;
    assert(!leave_due());
    *(void **)X4P(LEAVE_UNIVERSE) = &two;
    assert(leave_due());
    *(void **)X4P(LEAVE_UNIVERSE) = NULL;
    assert(leave_due());
    *(void **)X4P(LEAVE_UNIVERSE) = &one;
    assert(!leave_due());
    /* No game client or module: no state. */
    leave_pin = 0;
    *(void **)X4P(LEAVE_CLIENT) = NULL;
    assert(!leave_state() && leave_pin == 1);
    *(void **)X4P(LEAVE_CLIENT) = test_leave_client;
    module = NULL;
    memcpy(test_leave_client + LEAVE_MODULE, &module, 8);
    assert(!leave_state());
    /* The relay is told once, in copies, while the gate plays and its transport is the relay's. */
    WSADATA data;
    assert(!WSAStartup(MAKEWORD(2, 2), &data));
    SOCKET relay = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    assert(relay != INVALID_SOCKET);
    struct sockaddr_in at = {0};
    at.sin_family = AF_INET;
    at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int length = sizeof(at);
    assert(!bind(relay, (struct sockaddr *)&at, sizeof(at)) &&
           !getsockname(relay, (struct sockaddr *)&at, &length));
    DWORD wait = 100;
    assert(!setsockopt(relay, SOL_SOCKET, SO_RCVTIMEO, (const char *)&wait, sizeof(wait)));
    const SOCKET kept_connection = connection;
    const unsigned kept_version = wire_version;
    char kept_secret[sizeof(secret)], got[256];
    memcpy(kept_secret, secret, sizeof(secret));
    memset(secret, 'a', 32);
    secret[32] = 0;
    connection = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    assert(connection != INVALID_SOCKET && !connect(connection, (struct sockaddr *)&at, sizeof(at)));
    assert(test_udp_ready(connection, relay, NULL));
    const SOCKET out = connection;
    wire_version = 2;
    leave_tell(6);
    wire_version = 3;
    stats.active = 0;
    leave_tell(6);
    stats.active = 1;
    stats.issued = 0;
    leave_tell(6);
    stats.issued = 100;
    connection = INVALID_SOCKET;
    leave_tell(6);
    connection = out;
    assert(!leave_told && !test_leave_datagrams(relay, got, sizeof(got)));
    /* A long step (the step watch's busy notice): one NGBUSY a call, under the same conditions; never on a sealed wire. */
    {
        const LONG64 sent = leave_busy_sent;
        wire_version = 2;
        assert(!leave_busy_tell(342, 3500));
        wire_version = 3;
        stats.active = 0;
        assert(!leave_busy_tell(342, 3500));
        stats.active = 1;
        wcg.armed = 1;
        assert(!leave_busy_tell(342, 3500));
        wcg.armed = 0;
        connection = INVALID_SOCKET;
        assert(!leave_busy_tell(342, 3500));
        connection = out;
        assert(!test_leave_datagrams(relay, got, sizeof(got)) && leave_busy_sent == sent);
        assert(leave_busy_tell(342, 3500) && test_leave_datagrams(relay, got, sizeof(got)) == 1 &&
               leave_busy_sent == sent + 1 &&
               !strcmp(got, "NGBUSY|1|aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa|2|342|3500"));
    }
    leave_tell(6);
    leave_tell(42);
    assert(leave_told && test_leave_datagrams(relay, got, sizeof(got)) == (int)LEAVE_COPIES &&
           !strcmp(got, "NGLEAVE|1|aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa|2|6"));
    assert(!leave_busy_tell(342, 3500) &&
           !test_leave_datagrams(relay, got, sizeof(got))); /* not once it left */
    closesocket(out);
    closesocket(relay);
    connection = kept_connection;
    wire_version = kept_version;
    memcpy(secret, kept_secret, sizeof(secret));
    WSACleanup();
    /* The teardown that follows the stop is still the crash note's. */
    const LONG kept_seen = crash_note_teardown;
    crash_note_teardown = 0;
    stats.active = 0;
    *flags = 0x28;
    crash_note_left = 0;
    assert(!crash_note_teardown_seen());
    crash_note_left = 1;
    assert(crash_note_teardown_seen());
    crash_note_teardown = kept_seen;
    memcpy(X4P(LEAVE_QUIT_MODULE), code, sizeof(code));
    *(void **)X4P(LEAVE_CLIENT) = kept_client;
    *(void **)X4P(LEAVE_UNIVERSE) = kept_universe;
    *flags = kept_flags;
    leave_pin = 0;
    leave_went = leave_told = 0;
    leave_universe = NULL;
    crash_note_left = 0;
    stats = kept;
    boot_mode = kept_boot;
    boot_phase = kept_phase;
    main_thread = kept_main;
    puts("leave: X4's Quit and Exit seen with the world whole, the world gone, nothing before the session plays, the relay told once PASS");
}
