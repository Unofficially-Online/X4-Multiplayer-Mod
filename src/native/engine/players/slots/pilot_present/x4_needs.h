/* Pilot present, part: the X4 code it depends on (pins), and X4's functions taken from the image. */

/* ---- Pins ---- */

static const struct {
    unsigned rva, size;
    const char *sha;
} pres_pin_table[] = {
        {PRES_UI_MOVE, 206, "87a23ed23ef4be0fdf493a983342282860054eb3eb14f2388e134abc88762261"},
        {PRES_REFILL, 221, "dbcedb05d414d1b42c092b8ac98f15ad81442e524a020496c4a59bf94150c1e7"},
        {PRES_UI_ANCHORS, 2105, "edf2e6fd86b091a01ce37af61a99dcf409422b2cbda5e1d7738804c54d6f9393"},
        {PRES_OCCUPIED, 75, "68bd4e0d9276b98dcfab77a1cc25a1203c5de68b1411dd3a96abf6970d90e1e0"},
        {PRES_CONTROLLED, 36, "86c093f6d8e6afadfd95d3f6749744d32d24febedde94f4996bdec057d192d39"},
        {PRES_ZONE, 105, "e30fedfabb28e3bb89c200b429c417cce27329e4d30db7e5cbf6406dd9bd1e0f"},
        {PRES_ANCESTOR, 219, "a77acbafe216c2d105ceb10605dbdcdb13f50fe7862e09ec3944a601fe38a45a"},
        {PRES_PICK, 3710, "46342dd30a7245bf93a0634836f03a0d9a106fe1b5ebef736f2002223375262d"},
        {PRES_CLICK, 2560, "e1d78c3b5fb4179e06eb0966678473ce0c87dd20de9a4f6a0c26e0f635673ea7"},
        {PRES_CLICK_SITE, 0x1d, "441a97d8dfea6a03bdc619a84af5d8000cc9086e78676d85435abce7e6385fb5"},
        {0x75d110, 0x142,
         "5dda1ded31999c6c7984952e2fef76d8d458d3571186e2e78740e8a3f3180c57"}, /* the seat transform (players/camera/pilot_eye.h) */
        {0xd81ec0, 0x46f,
         "b1214c17c25e0ce8060da52b5d4a69159dfd89d74975f6bffd3092ec5f77ae8c"}, /* FirstPersonController slot 6 */
        {0x9fe55a, 0x32,
         "e1658b86f806df2d83e4129e52a4d59715d886d7bcc7ed7b686b420a94d709b3"}}; /* the refill loop */
#define PRES_PIN_COUNT (sizeof(pres_pin_table) / sizeof(*pres_pin_table))
static const unsigned char pres_refill_bytes[5] = {0xe8, 0x68, 0xb7, 0xf7,
                                                   0xff}; /* call 0x979ce0 from 0x9fe578 */
#define pres_refill_bytes X4EXPECT(PRES_REFILL_CALL, pres_refill_bytes, 5)
static const unsigned char pres_pick_bytes[5] = {0xe8, 0xfb, 0x98, 0xd1,
                                                 0xff}; /* call 0x717ed0 from 0x9fe5d5 */
#define pres_pick_bytes X4EXPECT(PRES_PICK_CALL, pres_pick_bytes, 5)
static int pres_pins(void) {
    if (!pres_pins_checked) {
        int ok = !memcmp(X4P(PRES_REFILL_CALL), pres_refill_bytes, 5);
        if (!ok) {
            pin_failed_rva = PRES_REFILL_CALL;
        }
        if (ok && memcmp(X4P(PRES_PICK_CALL), pres_pick_bytes, 5)) {
            ok = 0;
            pin_failed_rva = PRES_PICK_CALL;
        }
        for (unsigned i = 0; ok && i < PRES_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(pres_pin_table[i].rva), pres_pin_table[i].size, pres_pin_table[i].sha))) {
                pin_failed_rva = pres_pin_table[i].rva;
            }
        }
        if (ok && *(void **)(X4P(PRES_UI_ENTRY)) != (void *)(X4P(PRES_UI_MOVE))) {
            ok = 0;
            pin_failed_rva = PRES_UI_ENTRY;
        }
        if (ok && ((void **)(X4P(PEYE_FPC_VTABLE)))[PEYE_POSE_SLOT] != (void *)(X4P(PEYE_FPC_POSE))) {
            ok = 0;
            pin_failed_rva = PEYE_FPC_VTABLE;
        }
        pres_pins_checked = ok ? 1 : -1;
    }
    return pres_pins_checked == 1;
}

/* ---- X4's functions ---- */

/* The game plan's two handlers, pinned (every client: client 1 uses them too, pres_plan_canon). */
static void pres_plan_bind(void) {
    pres_plan_fn[0] = (void (*)(void *))(X4P(PRES_PLAN_COCKPIT));
    pres_plan_fn[1] = (void (*)(void *))(X4P(PRES_PLAN_FIRSTPERSON));
    pres_plan_state =
            hash_ok(X4P(PRES_PLAN_COCKPIT), PRES_PLAN_SIZE, PRES_PLAN_COCKPIT_SHA) &&
                            hash_ok(X4P(PRES_PLAN_FIRSTPERSON), PRES_PLAN_SIZE, PRES_PLAN_FIRSTPERSON_SHA)
                    ? 1
                    : -1;
}
static void pres_use_image(void) {
    pres_fn.ui_move = (void (*)(void *))(X4P(PRES_UI_MOVE));
    pres_fn.refill = (void (*)(void *))(X4P(PRES_REFILL));
    pres_fn.anchors = (void (*)(void *))(X4P(PRES_UI_ANCHORS));
    pres_fn.occupied = (uint64_t (*)(void))(X4P(PRES_OCCUPIED));
    pres_fn.controlled = (uint64_t (*)(void))(X4P(PRES_CONTROLLED));
    pres_fn.zone = (uint64_t (*)(void))(X4P(PRES_ZONE));
    pres_fn.ancestor = (void **(*)(void *, void **, int, char))(X4P(PRES_ANCESTOR));
    pres_fn.pick = (void (*)(void *))(X4P(PRES_PICK));
    pres_fn.click = (void (*)(void *))(X4P(PRES_CLICK));
    pres_plan_bind();
    peye_seat = (peye_seat_fn)(X4P(PEYE_SEAT));
    peye_fpc_pose = (peye_pose_fn)(X4P(PEYE_FPC_POSE));
    peye_fpc_stock = (void **)(X4P(PEYE_FPC_VTABLE));
    pres_foot_list_at = PRES_FOOT_LIST;
    pres_foot_floor_at = PRES_FOOT_FLOOR;
    pres_foot_inventory_at = PRES_FOOT_INVENTORY;
    pres_sound_original = (void (*)(void *))(X4P(PRES_SOUND_MOVE));
    pres_listener_fn = (void (*)(void *, unsigned char))(X4P(PRES_LISTENER));
}
