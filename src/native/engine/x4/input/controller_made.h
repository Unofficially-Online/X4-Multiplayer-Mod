/* X4's making of the player's controller (a load, a start, a seat taken) on the two supported images.
 * The constructor 0xd83de0 has X4's own reset of the bank of controls run (0xd84c20, the defaults of 0xd85100),
 * unless the universe has no player yet, and then takes one number of the bank from the save: the throttle.
 * Its first instruction is five bytes long and begins a 16-byte block. */
#define CMADE_ENTRY 0xd83de0u
#define CMADE_HEAD 5u            /* mov [rsp+0x10],rbx */
#define CMADE_PIN 0x20u          /* its pushes, to sub rsp,0x40 */
#define CMADE_READ 0xd840a3u     /* the fallback 0, the save's word 0x49e, the node, the call's opcode */
#define CMADE_READ_PIN 0xcu
#define CMADE_STORE 0xd840b3u    /* movss [rip+d],xmm0: the throttle setpoint */
#define CMADE_AXIS 0xd87f70u     /* (axis, value): X4's handler of a device's axis; 4 is the throttle's */
#define CMADE_AXIS_THROTTLE 4
static const unsigned char cmade_pin[CMADE_PIN] = {
        0x48, 0x89, 0x5c, 0x24, 0x10, 0x4c, 0x89, 0x44, 0x24, 0x18, 0x48, 0x89, 0x4c, 0x24, 0x08, 0x55,
        0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xec, 0x40, 0x0f, 0x29};
static const unsigned char cmade_read_pin[CMADE_READ_PIN] = {0x0f, 0x57, 0xd2, 0xba, 0x9e, 0x04,
                                                             0x00, 0x00, 0x48, 0x8b, 0xcb, 0xe8};
typedef void *(*cmade_fn)(void *controller, void *owner, void *save, void *unused);

static cmade_fn cmade_original(unsigned char *page) {
    return (cmade_fn)(void *)(page + CTLS_TRAMPOLINE);
}
static int cmade_pins(void) {
    return image && !memcmp(X4P(CMADE_ENTRY), cmade_pin, CMADE_PIN) &&
           !memcmp(X4P(CMADE_READ), cmade_read_pin, CMADE_READ_PIN) &&
           !memcmp(X4P(CMADE_STORE), ctls_store_op, 4) && ctls_rel_reaches(CMADE_STORE, 8, CTLS_SETPOINT);
}
/* The page of the entry's stub and its way on, and the five bytes that lead there. */
static int cmade_prepare(unsigned char *page, unsigned char *patched, cmade_fn entry) {
    DWORD old;
    memset(page, 0xcc, 0x1000);
    ctls_abs_jump(page + CTLS_STUB, (const void *)entry);
    memcpy(page + CTLS_TRAMPOLINE, cmade_pin, CMADE_HEAD);
    ctls_abs_jump(page + CTLS_TRAMPOLINE + CMADE_HEAD, X4P(CMADE_ENTRY) + CMADE_HEAD);
    if (!VirtualProtect(page, 0x1000, PAGE_EXECUTE_READ, &old)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, 0x1000);
    const int32_t rel = (int32_t)((intptr_t)(page + CTLS_STUB) - (intptr_t)(X4P(CMADE_ENTRY) + 5));
    patched[0] = 0xe9;
    memcpy(patched + 1, &rel, 4);
    return 1;
}
static void cmade_axis(float place) {
    ((void (*)(int, float))(void *)X4P(CMADE_AXIS))(CMADE_AXIS_THROTTLE, place);
}
