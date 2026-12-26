/* HUD events, part: the module's X4 numbers, pin tables, event kinds and names, and the types its C tests
 * use. It defines no function. Included first by presentation/ui/hud_events.h. */

/* ---- X4 code this module needs ---- */

#define HUDEV_RAISE 0xb41af0u /* UI::CUIController slot 0x200 (this, &name {text, length}, named) */
#define HUDEV_RAISE_SLOT 0x200u
#define HUDEV_RADAR_TELL 0xb447d0u /* its slot 0x268 (this, on): enableRadar on every HUD script, no setting */
#define HUDEV_RADAR_SLOT 0x268u
#define HUDEV_VTABLE 0x2bc07f0u /* UI::CUIController */
#define HUDEV_UI 0x6cf1520u /* +0x3b8 -> -> the CUIController (presentation/ui/mode_tint.h's HUD object) */
#define HUDEV_UI_CELL 0x3b8u
static const struct {
    unsigned rva, size;
    const char *sha;
} hudev_pins_list[] = {
        {HUDEV_RAISE, 0x1fu, "e0d6d7fde318b7c32583ddf1674e05a89599b705ea787131be60ae9203438df8"},
        {0xb39a50u, 0xffu,
         "8898ff23a87de32c3cedb316570c493ecd1959a37334d0688b79e5770cb0bd49"}, /* the queue: name, named flag */
        {0xb384b6u, 0x38u,
         "59a4d4f7a2763be352c7062db90c9faeee1eb9a11ddb727953112aaf1c6f1315"}, /* the UI's frame: named or generic */
        {0xb39970u, 0xdeu,
         "e4a34afc992c686519beabbcba4276f3f3c010303e599c551a0618ba1aba2a3b"}}; /* the event on every contract */
#define HUDEV_PIN_COUNT (sizeof(hudev_pins_list) / sizeof(*hudev_pins_list))

/* ---- The events ---- */

enum {
    HUDEV_WEAPONS = 1,
    HUDEV_SHIP = 2,
    HUDEV_ACTIVITY = 3,
    HUDEV_FLIGHT_STARTED = 4,
    HUDEV_FLIGHT_STOPPED = 5,
    HUDEV_RADAR = 6, /* the radar taken away and made anew, for the ship the player sits in */
    HUDEV_KINDS = 7
};
static const char *const hudev_names[HUDEV_KINDS] = {
        NULL, "weaponGroupChanged", "teleportSucceeded", "playerActivityChanged",
        "flightControlStarted", "flightControlStopped", "enableRadar"};
typedef struct {
    const char *text;
    size_t length;
} hudev_view;
typedef unsigned char (*hudev_raise_fn)(void *controller, const hudev_view *name, unsigned char named);
typedef void (*hudev_radar_fn)(void *controller, unsigned char on);

/* ---- The active mission ---- */

#define HUDEV_INFO 0x113b5a0u /* mission manager: posts U::MissionInfoUpdateEvent (this, 0, 0) */
#define HUDEV_ALLOCATE 0x14b7140u /* SMem::Allocate(size, -, -, -, alignment) */
#define HUDEV_POST 0x99a3f0u /* EventSource::PostEvent(source, event, time, immediate) */
#define HUDEV_HINT 0x2ba7d00u /* U::MissionObjectiveHintUpdateEvent: its type at slot 1 */
#define HUDEV_HINT_TYPE 0x974e50u
#define HUDEV_HINT_SIZE 0x20u
#define HUDEV_HINT_MISSION 0x18u
static const struct {
    unsigned rva, size;
    const char *sha;
} hudev_mission_pins_list[] = {
        {HUDEV_INFO, 0x1bdu, "8185148af0aca260c0fa2833c00c480592805685ae0a8099a84ddf5691b88e6a"},
        {0x113cde0u, 0x73u,
         "40d1476fb7d255d605ef2ae4eedc9612de9507d50eda20c5a9e77f3295b86044"}, /* X4 makes and posts the hint event */
        {HUDEV_POST, 807u, "5ca12a5d17041238645af6d6028c718bb3714cc53e9dd6963769d51827087c0d"}};
#define HUDEV_MISSION_PIN_COUNT (sizeof(hudev_mission_pins_list) / sizeof(*hudev_mission_pins_list))
typedef struct {
    void (*info)(void *manager, unsigned char, unsigned char);
    void *(*allocate)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned);
    void (*post)(void *source, void *event, double time, unsigned char immediate);
    int (*now)(double *);
    unsigned char *(*manager)(void);
    int (*enter)(void);
    void (*leave)(void);
} hudev_mission_fns;
