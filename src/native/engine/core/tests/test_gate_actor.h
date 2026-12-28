/* gate.c part 10, gate.actor: one sampled ship's row on a stand-in ship (object, NavigationController,
 * Agent banks) found through the tests' lookup: the row's every field in order (both bank indexes), the
 * refusals with their stage and detail RVA, the dock branch, the snapshot enrolment and a ship's
 * registration; and part 9's gate.observer_status text and gate.check_stride. Each case puts back what it
 * set. */
/* X4's object references, in the lookup's own type. */
typedef __typeof__(actor_find_override(NULL, 0, 0)) test_gate_actor_ref;
typedef struct {
    double args[3];
    char text[8192];
    size_t length;
    unsigned nils;
    double pushed;
} test_gate_actor_lua;
typedef struct {
    __attribute__((aligned(16))) unsigned char object[1088];
    __attribute__((aligned(16))) unsigned char controller[208];
    __attribute__((aligned(16))) unsigned char agent[4096];
} test_gate_actor_ship;
enum {
    TEST_GATE_ACTOR_ID = 1234567,
    TEST_GATE_ACTOR_SLOTS = 2768, /* the controller's slots: the Agent + this */
    TEST_GATE_ACTOR_BANK = 416,
    TEST_GATE_ACTOR_MAP = 114234624,
    TEST_GATE_ACTOR_BANK_READ = 59723492,
    TEST_GATE_ACTOR_NAVIGATION = 46469464,
};
static test_gate_actor_lua *test_gate_actor_seen(void) {
    static test_gate_actor_lua seen;
    return &seen;
}
static test_gate_actor_ship *test_gate_actor_fixture(void) {
    static test_gate_actor_ship ship;
    return &ship;
}
static double test_gate_actor_number(lua_State *L, int index) {
    (void)L;
    assert(index >= 1 && index <= 3);
    return test_gate_actor_seen()->args[index - 1];
}
static void test_gate_actor_nil(lua_State *L) {
    (void)L;
    test_gate_actor_seen()->nils++;
}
static void test_gate_actor_push_number(lua_State *L, double value) {
    (void)L;
    test_gate_actor_seen()->pushed = value;
}
static void test_gate_actor_string(lua_State *L, const char *text, size_t length) {
    (void)L;
    test_gate_actor_lua *seen = test_gate_actor_seen();
    assert(length < sizeof(seen->text));
    memcpy(seen->text, text, length);
    seen->text[length] = 0;
    seen->length = length;
}
static test_gate_actor_ref test_gate_actor_find(test_gate_actor_ref map, uint64_t id, unsigned kind) {
    (void)map;
    assert(kind == 4);
    return id == TEST_GATE_ACTOR_ID ? test_gate_actor_fixture()->object : NULL;
}
/* A gate Lua method with the stubs; its count of answers. */
static int test_gate_actor_run(int (*method)(lua_State *)) {
    test_gate_actor_lua *seen = test_gate_actor_seen();
    __typeof__(p_lua_tonumber) old_number = p_lua_tonumber;
    __typeof__(p_lua_pushnil) old_nil = p_lua_pushnil;
    __typeof__(p_lua_pushlstring) old_string = p_lua_pushlstring;
    __typeof__(p_lua_pushnumber) old_push = p_lua_pushnumber;
    seen->text[0] = 0;
    seen->pushed = -1;
    seen->length = 0;
    seen->nils = 0;
    p_lua_tonumber = test_gate_actor_number;
    p_lua_pushnil = test_gate_actor_nil;
    p_lua_pushlstring = test_gate_actor_string;
    p_lua_pushnumber = test_gate_actor_push_number;
    int answers = method(NULL);
    p_lua_tonumber = old_number;
    p_lua_pushnil = old_nil;
    p_lua_pushlstring = old_string;
    p_lua_pushnumber = old_push;
    return answers;
}
/* gate.actor(id, actor, refresh) with the stubs; its count of answers. */
static int test_gate_actor_call(double id, double actor, double refresh) {
    test_gate_actor_lua *seen = test_gate_actor_seen();
    seen->args[0] = id;
    seen->args[1] = actor;
    seen->args[2] = refresh;
    return test_gate_actor_run(lua_actor);
}
/* gate.check_stride (part 9): N in 0..1000000 before the gate is used, refused (and kept) once it is. */
static void test_gate_check_stride(void) {
    __typeof__(used) saved_used = used;
    __typeof__(gate_check_stride) saved_stride = gate_check_stride;
    test_gate_actor_lua *seen = test_gate_actor_seen();
    used = 0;
    seen->args[0] = 7;
    assert(test_gate_actor_run(lua_check_stride) == 1 && seen->pushed == 1 && gate_check_stride == 7);
    seen->args[0] = 1000001;
    assert(test_gate_actor_run(lua_check_stride) == 1 && seen->pushed == 0 && gate_check_stride == 7);
    used = 1;
    seen->args[0] = 3;
    assert(test_gate_actor_run(lua_check_stride) == 1 && seen->pushed == 0 && gate_check_stride == 7);
    used = saved_used;
    gate_check_stride = saved_stride;
}
/* gate.observer_status (part 9): every counter under its key, in order (the probe's OBSERVERS_STOP line). */
static void test_gate_observer_status(void) {
    char expected[384];
    snprintf(expected, sizeof(expected),
             "play_mode=%d interrupt=%llu step=%llu nested=%llu npc=%llu radar=%llu radar_unreadable=%llu "
             "bullet=%llu death=%llu shape=%llu contacts_truncated=%llu",
             gate_play_mode, (unsigned long long)interrupt_dropped,
             (unsigned long long)interrupt_step_dropped, (unsigned long long)nested_action_dropped,
             (unsigned long long)npc_action_dropped, (unsigned long long)radar_dropped,
             (unsigned long long)radar_unreadable, (unsigned long long)bullet_dropped,
             (unsigned long long)death_dropped, (unsigned long long)shape_lifetime_dropped,
             (unsigned long long)gravidar_contacts_truncated);
    assert(test_gate_actor_run(lua_observer_status) == 1);
    assert(!test_gate_actor_seen()->nils && !strcmp(test_gate_actor_seen()->text, expected));
}
/* A refusal: nil and exactly this text. */
static void test_gate_actor_refused(double id, double actor, double refresh, const char *text) {
    assert(test_gate_actor_call(id, actor, refresh) == 2);
    assert(test_gate_actor_seen()->nils == 1 && !strcmp(test_gate_actor_seen()->text, text));
}
static void test_gate_actor_vtable(unsigned char *vtable) {
    memcpy(test_gate_actor_fixture()->controller, &vtable, 8);
}
/* The stand-in ship: attention 7, hull 0.1, the cache's words 256 + j, the refresh stamp, every bank word
 * 1000 * bank + word. */
static void test_gate_actor_build(void) {
    test_gate_actor_ship *ship = test_gate_actor_fixture();
    memset(ship, 0, sizeof(*ship));
    uint64_t id = TEST_GATE_ACTOR_ID, refresh_time = 1234605616436508552ull;
    unsigned attention = 7, refresh_index = 5;
    double hull = 0.1;
    unsigned char *controller = ship->controller, *slots = ship->agent + TEST_GATE_ACTOR_SLOTS;
    memcpy(ship->object + 8, &id, 8);
    memcpy(ship->object + 492, &attention, 4);
    memcpy(ship->object + 512, &controller, 8);
    memcpy(ship->object + 640, &hull, 8);
    test_gate_actor_vtable(image + x4_rva(TEST_GATE_ACTOR_NAVIGATION));
    memcpy(controller + 48, &slots, 8);
    for (unsigned j = 0; j < 16; j++) {
        unsigned word = 256 + j;
        memcpy(controller + 96 + 4 * j, &word, 4);
    }
    memcpy(controller + 192, &refresh_time, 8);
    memcpy(controller + 200, &refresh_index, 4);
    for (unsigned bank = 0; bank < 2; bank++) {
        for (unsigned k = 0; k < TEST_GATE_ACTOR_BANK / 4; k++) {
            unsigned word = 1000 * bank + k;
            memcpy(slots + bank * TEST_GATE_ACTOR_BANK + 4 * k, &word, 4);
        }
    }
}
/* `count` words of bank `bank` from word `first` as the row's hex digits. */
static size_t test_gate_actor_words(char *out, size_t room, unsigned bank, unsigned first, unsigned count) {
    size_t n = 0;
    for (unsigned k = first; k < first + count; k++) {
        n += (size_t)snprintf(out + n, room - n, "%08x", 1000 * bank + k);
    }
    return n;
}
/* The whole row at bank index `index`, around the shield's text (whatever shield_state_at makes of it). */
static void test_gate_actor_row(unsigned index) {
    char head[1024], tail[2048];
    size_t n = (size_t)snprintf(head, sizeof(head),
                                "attention=7;hull=%s;index=%u;current=", "0.10000000000000001", index);
    n += test_gate_actor_words(head + n, sizeof(head) - n, index, 0, 24);
    n += (size_t)snprintf(head + n, sizeof(head) - n, ";previous=");
    n += test_gate_actor_words(head + n, sizeof(head) - n, 1 - index, 0, 24);
    n += (size_t)snprintf(head + n, sizeof(head) - n, ";cache=");
    for (unsigned j = 0; j < 16; j++) {
        n += (size_t)snprintf(head + n, sizeof(head) - n, "%08x", 256 + j);
    }
    snprintf(head + n, sizeof(head) - n, ";hull_bits=3fb999999999999a;shield=");
    size_t t = (size_t)snprintf(tail, sizeof(tail), ";nav_refresh=1122334455667788:5;nav_tail0=");
    t += test_gate_actor_words(tail + t, sizeof(tail) - t, index, 24, 80);
    t += (size_t)snprintf(tail + t, sizeof(tail) - t, ";nav_tail1=");
    t += test_gate_actor_words(tail + t, sizeof(tail) - t, 1 - index, 24, 80);
    unsigned char *bank_read = image + x4_rva(TEST_GATE_ACTOR_BANK_READ);
    memcpy(bank_read, &index, 4);
    assert(test_gate_actor_call(TEST_GATE_ACTOR_ID, 0, 0) == 1);
    const test_gate_actor_lua *seen = test_gate_actor_seen();
    assert(!seen->nils && !strncmp(seen->text, head, strlen(head)));
    assert(seen->length >= strlen(head) + t && !strcmp(seen->text + seen->length - t, tail));
}
/* The refusals: the guard, the bank index, the controller's class (its RVA when in the image), the dock. */
static void test_gate_actor_refusals(void) {
    unsigned char *bank_read = image + x4_rva(TEST_GATE_ACTOR_BANK_READ);
    unsigned index = 2, zero = 0;
    test_gate_actor_refused(0, 0, 0, "stage=guard detail_rva=0");
    test_gate_actor_refused(1.5, 0, 0, "stage=guard detail_rva=0");
    test_gate_actor_refused(2199023255552.0, 0, 0, "stage=guard detail_rva=0");
    test_gate_actor_refused(2199023255551.0, 0, 0, "stage=object_read detail_rva=0");
    stats.active = 0;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=guard detail_rva=0");
    stats.active = 1;
    memcpy(bank_read, &index, 4);
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=state_index detail_rva=0");
    memcpy(bank_read, &zero, 4);
    test_gate_actor_vtable(image + x4_rva(4096));
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=controller_type detail_rva=1000");
    test_gate_actor_vtable(image - 4096); /* below the image: no RVA named */
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=controller_type detail_rva=0");
    test_gate_actor_vtable(image + x4_rva(DOCK_CONTROLLER_VTABLE));
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=dock_state detail_rva=0");
    test_gate_actor_vtable(image + x4_rva(UNDOCK_CONTROLLER_VTABLE));
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 0, "stage=dock_state detail_rva=0");
    test_gate_actor_vtable(image + x4_rva(TEST_GATE_ACTOR_NAVIGATION));
    __typeof__(shield_refresh_failures) failures = shield_refresh_failures;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 0, 2, "stage=shield_refresh detail_rva=0");
    assert(shield_refresh_failures == failures + 1);
    shield_refresh_failures = failures;
}
/* A snapshot actor must be enrolled as this object; a ship's actor number registers the object and its ID. */
static void test_gate_actor_enrolment(void) {
    __typeof__(snapshot_actors[1].enrolled) enrolled = snapshot_actors[1].enrolled;
    __typeof__(actor_components[2]) component = actor_components[2];
    __typeof__(actor_ids[2]) id = actor_ids[2];
    snapshot_configured = 1;
    snapshot_actors[1].enrolled = 0;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 2, 0, "stage=snapshot_enrollment detail_rva=0");
    /* Each of the three conditions alone: not enrolled as this very object, another object, another ID. */
    __typeof__(actor_components[1]) component2 = actor_components[1];
    __typeof__(actor_ids[1]) id2 = actor_ids[1];
    actor_components[1] = test_gate_actor_fixture()->object;
    actor_ids[1] = TEST_GATE_ACTOR_ID;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 2, 0, "stage=snapshot_enrollment detail_rva=0");
    snapshot_actors[1].enrolled = 1;
    assert(test_gate_actor_call(TEST_GATE_ACTOR_ID, 2, 0) == 1 && !test_gate_actor_seen()->nils);
    actor_ids[1] = TEST_GATE_ACTOR_ID + 1;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 2, 0, "stage=snapshot_enrollment detail_rva=0");
    actor_ids[1] = TEST_GATE_ACTOR_ID;
    actor_components[1] = NULL;
    test_gate_actor_refused(TEST_GATE_ACTOR_ID, 2, 0, "stage=snapshot_enrollment detail_rva=0");
    actor_components[1] = component2;
    actor_ids[1] = id2;
    snapshot_configured = 0;
    snapshot_actors[1].enrolled = enrolled;
    actor_components[2] = NULL;
    actor_ids[2] = 0;
    assert(actor_number_is_ship(3));
    assert(test_gate_actor_call(TEST_GATE_ACTOR_ID, 3, 0) == 1 && !test_gate_actor_seen()->nils);
    assert(actor_components[2] == test_gate_actor_fixture()->object && actor_ids[2] == TEST_GATE_ACTOR_ID);
    actor_components[2] = component;
    actor_ids[2] = id;
}
static void test_gate_actor(void) {
    const DWORD saved_ui = ui_thread;
    __typeof__(stats.active) saved_active = stats.active;
    __typeof__(actor_find_override) saved_find = actor_find_override;
    int saved_flight = flight_installed, saved_initial = flight_initial, saved_spline = spline_installed,
        saved_agent = agent_installed, saved_params = params_enabled, saved_gravidar = gravidar_initial;
    __typeof__(snapshot_configured) saved_configured = snapshot_configured;
    __typeof__(shield_canonical) saved_canonical = shield_canonical;
    unsigned char *map_at = image + x4_rva(TEST_GATE_ACTOR_MAP);
    unsigned char *bank_read = image + x4_rva(TEST_GATE_ACTOR_BANK_READ);
    unsigned char saved_map[8], saved_bank[4], *object = test_gate_actor_fixture()->object;
    memcpy(saved_map, map_at, 8);
    memcpy(saved_bank, bank_read, 4);
    memcpy(map_at, &object, 8);
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    actor_find_override = test_gate_actor_find;
    flight_installed = flight_initial = spline_installed = 0;
    agent_installed = params_enabled = gravidar_initial = 0;
    snapshot_configured = 0;
    shield_canonical = 0;
    test_gate_actor_build();
    test_gate_actor_row(1);
    test_gate_actor_row(0);
    test_gate_actor_refusals();
    test_gate_actor_enrolment();
    test_gate_observer_status();
    test_gate_check_stride();
    memcpy(map_at, saved_map, 8);
    memcpy(bank_read, saved_bank, 4);
    ui_thread = saved_ui;
    stats.active = saved_active;
    actor_find_override = saved_find;
    flight_installed = saved_flight;
    flight_initial = saved_initial;
    spline_installed = saved_spline;
    agent_installed = saved_agent;
    params_enabled = saved_params;
    gravidar_initial = saved_gravidar;
    snapshot_configured = saved_configured;
    shield_canonical = saved_canonical;
}
/* gate.actor's guard pins X4's lookup (the running build's hash of it), so the cases run on a copy of the
 * native image's sections with the file's build selected, as the other native image tests do. */
static void test_gate_actor_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    const unsigned prior_build = x4_build;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread(image + section.VirtualAddress, 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(x4_select_file(path));
    test_gate_actor();
    x4_build = prior_build;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
}
