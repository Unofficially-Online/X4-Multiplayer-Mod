/* Two calls with one key (test_md_media.h includes this in its test). X4 plays a key once and refuses the second
 * start; until 24 Dec the refused call was left to each client's own monitor, and a game of three parted. */
#define TEST_MDV_CALL(i, id, text, slot)                                                  \
    do {                                                                                  \
        test_mdv_plant((i), (id), 0.0f, 0);                                               \
        {                                                                                 \
            static const char chars[] = text;                                             \
            const char *const at = chars;                                                 \
            const uint64_t size = sizeof(chars) - 1;                                      \
            const uint64_t capacity = size > 15 ? size : 15;                              \
            memcpy(test_mdv_desc[i], size > 15 ? (const void *)&at : (const void *)chars, \
                   size > 15 ? sizeof(at) : (size_t)size);                                \
            memcpy(test_mdv_desc[i] + 0x10, &size, 8);                                    \
            memcpy(test_mdv_desc[i] + 0x18, &capacity, 8);                                \
        }                                                                                 \
        tmdv.make_next = (i) + 1;                                                         \
        pstk_scope_slot = (slot) >= 2 ? (slot) : 0;                                       \
        mpp_depth = (slot) >= 2;                                                          \
        mpp_depth1 = (slot) == 1;                                                         \
        mdv_action(NULL, NULL, NULL);                                                     \
        pstk_scope_slot = 0;                                                              \
        mpp_depth = mpp_depth1 = 0;                                                       \
    } while (0)
#define TEST_MDV_CLEAR()                                 \
    do {                                                 \
        for (unsigned i = 0; i < TMDV_NOTES; i++) {      \
            int id = test_mdv_int(test_mdv_note[i] + 8); \
            if (tmdv.alive[i]) {                         \
                test_mdv_remove(test_mdv_notes, &id);    \
            }                                            \
        }                                                \
        assert(!mdv_frame());                            \
        tmdv.next_scene = 0;                             \
    } while (0)
for (unsigned client = 1; client <= 3; client++) {
    /* The players' reports of 24 Dec: player 3's call is on the line, player 1's comes. On every client the same:
     * X4 refuses nothing, both run, each on its own player's monitor, and no monitor has a start of its own left. */
    TEST_MDV_CLEAR();
    stats.slot = client;
    const LONG64 started = mdv_started, failed = mdv_failed, replaced = mdv_replaced, same = mdv_same_key;
    const unsigned refused = tmdv.refused;
    TEST_MDV_CALL(0, 0x60, "ShowCharacter", 3);
    assert(mdv_same_key == same);
    TEST_MDV_CALL(1, 0x61, "ShowCharacter", 1);
    assert(tmdv.refused == refused && mdv_failed == failed && mdv_started == started + 2 &&
           mdv_replaced == replaced && mdv_same_key == same + 1 && !mdv_same_key_menu);
    assert(!test_mdv_scene[0][0x200] && !test_mdv_scene[1][0x200] &&
           mdv_ui_cutscene(test_mdv_desc[0]) == 0x700 && mdv_ui_cutscene(test_mdv_desc[1]) == 0x701);
    assert(mdv_ui_note(0x60, 0) == (client == 3 ? 1 : 3) && mdv_ui_note(0x61, 0) == (client == 1 ? 1 : 3));
    /* The third of the key passes both, and every key is whole again afterwards. */
    TEST_MDV_CALL(2, 0x62, "ShowCharacter", 2);
    assert(tmdv.refused == refused && mdv_started == started + 3 && mdv_same_key == same + 2);
    for (unsigned i = 0; i < 3; i++) {
        assert(!memcmp(test_mdv_scene[i] + 0x480, test_mdv_desc[i], 0x20) &&
               test_mdv_int(test_mdv_scene[i] + 0x490) == 13);
    }
    /* A player's next call ends that player's own, as before; a key longer than the string keeps inside, from
     * another place in memory each time. */
    TEST_MDV_CALL(3, 0x63, "ShowCharacterBoron", 3);
    assert(mdv_same_key == same + 2 && mdv_replaced == replaced + 1 && test_mdv_scene[0][0x200] == 1 &&
           !test_mdv_scene[1][0x200] && !test_mdv_scene[2][0x200]);
    TEST_MDV_CALL(4, 0x65, "ShowCharacterBoron", 1);
    assert(tmdv.refused == refused && mdv_failed == failed && mdv_same_key == same + 3 &&
           mdv_replaced == replaced + 2 && test_mdv_scene[1][0x200] == 1 && !test_mdv_scene[3][0x200] &&
           !test_mdv_scene[4][0x200]);
}
stats.slot = 1;
{
    /* A picture of this client alone has the key (X4's personnel page; a session's menus start none): both run, as the
     * call does alone on the other clients. */
    TEST_MDV_CLEAR();
    const LONG64 failed = mdv_failed, replaced = mdv_replaced, same = mdv_same_key, started = mdv_started;
    const unsigned refused = tmdv.refused;
    static const char key[] = "ShowCharacter";
    const uint64_t size = sizeof(key) - 1, capacity = 15;
    const int menu = 0x777;
    unsigned char *const scene = test_mdv_scene[5];
    memset(scene, 0, sizeof(test_mdv_scene[0]));
    memcpy(scene + 8, &menu, 4);
    memcpy(scene + 0x480, key, sizeof(key));
    memcpy(scene + 0x490, &size, 8);
    memcpy(scene + 0x498, &capacity, 8);
    test_mdv_link(test_mdv_node[5], scene);
    TEST_MDV_CALL(0, 0x64, "ShowCharacter", 2);
    assert(!scene[0x200] && test_mdv_int(scene + 0x490) == 13 && mdv_same_key_menu == 1 &&
           mdv_same_key == same && mdv_started == started + 1 && mdv_failed == failed &&
           tmdv.refused == refused && mdv_replaced == replaced && mdv_ui_cutscene(test_mdv_desc[0]) == 0x700);
    test_mdv_stop(test_mdv_manager, menu);
    TEST_MDV_CLEAR();
    {
        char status[400];
        assert(mdv_status(status, sizeof(status)) > 0 && strstr(status, " same_key=9 menu_key=1"));
    }
    tmdv.make_next = 0;
}
#undef TEST_MDV_CALL
#undef TEST_MDV_CLEAR
