/* The walker without its floor (x4/input/walker_floor.h), as the package of a late join takes it. */

/* X4's setter with none, in small: the place turns back into the room's, the hold is given back. */
static void test_wfloor_off(void *controller, void *component, void *part) {
    unsigned char *const c = controller, *floor = NULL;
    float place[3];
    assert(!component && !part);
    memcpy(&floor, c + WFLOOR_AT, 8);
    assert(floor);
    InterlockedDecrement((volatile LONG *)(void *)(floor + WFLOOR_COUNT));
    memset(c + WFLOOR_AT, 0, 8);
    memcpy(place, c + 0x20, sizeof(place));
    place[1] += 0.25f;
    place[2] -= 0.5f;
    memcpy(c + 0x20, place, sizeof(place));
}
/* Player 1 stands on a floor with a body when the package is made: it says the room's numbers and the body's
 * crouch; the controller and the floor's count stay. Once the floor is off both say the same. */
static void test_walker_floor(unsigned char *player, unsigned char *walker, size_t size) {
    static _Alignas(16) unsigned char kept[WFLOOR_BYTES + 8u], floor[0x80], body[0x20];
    static unsigned char out[PJOIN_WALK_BYTES];
    const unsigned char *const on = floor, *const legs = body;
    const float place[3] = {1, 2, 3}, room[3] = {1, 2.25f, 2.5f};
    void (*const setter)(void *, void *, void *) = pjoin_walk_floor;
    const uint64_t tick = pjoin_b1_tx.tick;
    assert(size == sizeof(kept));
    test_frame_object(floor, 2);
    body[0x14] = 1;
    memcpy(kept, walker, size);
    memcpy(walker + 0x20, place, sizeof(place));
    memcpy(walker + WFLOOR_AT, &on, 8);
    memcpy(walker + WFLOOR_BODY, &legs, 8);
    walker[WFLOOR_CROUCHED] = 0;
    pjoin_walk_floor = test_wfloor_off;
    assert(pjoin_walk_stands() && pjoin_walk_pack(out));
    assert(!memcmp(out, room, sizeof(room)) && !memcmp(walker + 0x20, place, sizeof(place)) &&
           test_frame_u32(floor, WFLOOR_COUNT) == 3 && pjoin_walk_stands() && !walker[WFLOOR_CROUCHED]);
    memcpy(pjoin_b1_tx.foot, out, sizeof(out));
    assert(pjoin_walk_told(tick + 1, walker) == -1 && pjoin_walk_told(tick, walker) > 1);
    assert(pjoin_walk_floor_over(walker) && test_frame_u32(floor, WFLOOR_COUNT) == 2);
    walker[WFLOOR_CROUCHED] = 1; /* as pjoin_walk_body_over leaves it */
    assert(!pjoin_walk_told(tick, walker) && !pjoin_walk_stands());
    pjoin_walk_floor = setter;
    memcpy(walker, kept, size);
    assert(pjoin_walk_controller(&player) == walker && pjoin_walk_pack(pjoin_b1_tx.foot));
}
/* X4's own setter on a copy: a floor a quarter turn round and moved. The room's place comes out, to the bit
 * what the setter makes of the controller itself afterwards; the floor is held as often as before. */
static void test_walker_floor_native_image(unsigned char *base) {
    static _Alignas(16) unsigned char walker[WFLOOR_BYTES], copy[WFLOOR_BYTES], floor[0x80];
    const float place[4] = {1, 2, 3, 0};
    const float frame[16] = {10, 20, 30, 0, 0, 0, -1, 0, 0, 1, 0, 0, 1, 0, 0, 0};
    const unsigned char *const on = floor;
    const wfloor_set setter = (wfloor_set)(void *)X4B(base, 0xd7df10);
    DWORD old;
    float at[3];
    assert(VirtualProtect(X4B(base, 0xd7d000), 0x2000, PAGE_EXECUTE_READWRITE, &old));
    memset(walker, 0, sizeof(walker));
    test_frame_object(floor, 2);
    memcpy(walker + 0x20, place, sizeof(place));
    memcpy(walker + 0x100, frame, sizeof(frame));
    memcpy(walker + WFLOOR_AT, &on, 8);
    assert(wfloor_without(copy, walker, setter));
    memcpy(at, copy + 0x20, sizeof(at));
    assert(at[0] == 13 && at[1] == 22 && at[2] == 29 && !memcmp(walker + 0x20, place, sizeof(place)) &&
           test_frame_u32(floor, WFLOOR_COUNT) == 3 && test_frame_u32(floor, WFLOOR_COUNT + 4) == 2);
    setter(walker, NULL, NULL);
    assert(!memcmp(walker, copy, sizeof(copy)) && test_frame_u32(floor, WFLOOR_COUNT) == 2);
    puts("walker without its floor on X4's image: X4's own setter, the same to the bit");
}
