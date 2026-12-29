/* An event's typed values behind its object: param, param2, param3, one behind the other. Each is its kind,
 * then at +8 what it holds; a list keeps its first value, then its end, a group the same of bare pointers to
 * objects; a table is a tree, a node has the two below it and its value. */
#define MPP_EVENT_PARAMS 3u
#define MPP_VALUE_SIZE 0x10u
#define MPP_VALUE_LIST 0x56u
#define MPP_VALUE_GROUP 0x57u
#define MPP_VALUE_TABLE 0x58u
#define MPP_LIST_VALUES 0x18u
#define MPP_TABLE_ROOT 0x28u
#define MPP_TABLE_BELOW 0x8u
#define MPP_TABLE_VALUE 0x30u
#define MPP_HELD_MAX 32u /* a message names a few things; more is somebody's book */

/* Check an order's component against X4's ship class. The mission tests supply the lookups. */
static unsigned char *uirep_component(uint64_t runtime);
static struct {
    unsigned char *(*component)(uint64_t);
    int (*ship)(const unsigned char *);
    int (*station)(const unsigned char *);
} mpp_cmd_tests;
#define mpp_cmd_component_test mpp_cmd_tests.component
#define mpp_cmd_ship_test mpp_cmd_tests.ship

static unsigned char *mpp_cmd_component(uint64_t id) {
    return mpp_cmd_component_test ? mpp_cmd_component_test(id) : uirep_component(id);
}

/* X4's event of a menu's word (AddUITriggeredEvent) keeps the control's name as a std::string. The replay
 * puts MPP_WORD_MARK behind it when the word is player 1's own (K.OWN_MARK, native_gate_ui_replay_core.lua): X4
 * hands the event out later, and it alone says then whose word it was. A word may wait in a save, and X4 writes
 * a byte below 0x20 as another sign: this one it keeps. 1: it was marked; the mark is off again, the scripts
 * hear the name as the mod said it. */
#define MPP_UI_WORD_CONTROL 0x38u
#define MPP_WORD_MARK 0x7fu
static int mpp_ui_word_own(void *event) {
    uintptr_t vtable = 0;
    uint64_t size = 0, capacity = 0;
    unsigned char *const name = (unsigned char *)event + MPP_UI_WORD_CONTROL, *text = name;
    if (!event || !sample_read(event, &vtable, 8) ||
        vtable != (uintptr_t)(X4P(X4_RVA_UI_TRIGGERED_EVENT_VTABLE))) {
        return 0;
    }
    memcpy(&size, name + 0x10, 8);
    memcpy(&capacity, name + 0x18, 8);
    if (capacity >= 16) {
        memcpy(&text, name, 8);
    }
    if (!text || !size || size > capacity || text[size - 1] != MPP_WORD_MARK) {
        return 0;
    }
    text[--size] = 0;
    memcpy(name + 0x10, &size, 8);
    return 1;
}
static int mpp_cmd_is_class(const unsigned char *component, int klass) {
    void **vtable = NULL;
    if (!component || !read_local(component, &vtable, sizeof(vtable)) || !vtable) {
        return 0;
    }
    typedef unsigned char (*class_test)(const void *, int);
    return ((class_test)vtable[0x11e0u / 8u])(component, klass) != 0;
}
/* A ship or a station. */
static int mpp_cmd_is_ship(const unsigned char *component) {
    return mpp_cmd_ship_test ? mpp_cmd_ship_test(component) : mpp_cmd_is_class(component, 0x70);
}
static int mpp_cmd_is_station(const unsigned char *component) {
    return mpp_cmd_tests.station ? mpp_cmd_tests.station(component) : mpp_cmd_is_class(component, 0x62);
}
