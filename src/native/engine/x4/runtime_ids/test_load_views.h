/* HUD messages have two direct view calls. Their callers and neighboring instructions stay shared. */
TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xaddb73);
TEST_RID_ROUTE(RID_ROUTE_VIEW, 0xae885a);
TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xaddb74);
TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xada800);
TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xaddb73, 0xada912);
/* The UI's own listeners take its list in the load too: the start menu's, and the five of the dialog's and the
 * subchannel bar's widgets, which one PC's UI registered twice before the seal (a Continue that parted at step 1). */
{
    const LONG64 calls = rid_load_ui_calls;
    TEST_RID_ROUTE(RID_ROUTE_UI, 0xac472d);
    TEST_RID_ROUTE(RID_ROUTE_UI, 0xb0ffb8);
    TEST_RID_ROUTE(RID_ROUTE_UI, 0xb10168);
    TEST_RID_ROUTE(RID_ROUTE_UI, 0xb0f3d8);
    TEST_RID_ROUTE(RID_ROUTE_UI, 0xb104c8, 0xb3bb00);
    assert(rid_load_ui_calls == calls + 5);
    TEST_RID_ROUTE(RID_ROUTE_SHARED, 0xb0ffb9);
    TEST_RID_ROUTE(RID_ROUTE_SHARED, 0x997000, 0xb0ffb8);
    assert(rid_load_ui_calls == calls + 5);
}
/* The cockpit radar's map of space is this PC's display's in the load too (one player had the radar switched
 * off: a session that parted at step 1); a map that a save brings (the other constructor) stays shared. */
{
    const LONG64 maps = rid_load_maps;
    TEST_RID_ROUTE(RID_ROUTE_UI, RID_LOAD_STACK_RVA, 0x7429dc, 0x779302, 0xe189e2, 0x8e1eb9, 0x7bbb94, 0x77317d);
    assert(rid_load_maps == maps + 1);
    TEST_RID_ROUTE(RID_ROUTE_SHARED, RID_LOAD_STACK_RVA, 0x7426ec, 0x7791d2, 0xe186d2, 0x8e4e6a);
    TEST_RID_ROUTE(RID_ROUTE_SHARED, RID_LOAD_STACK_RVA, 0xe189cf);
    TEST_RID_ROUTE(RID_ROUTE_SHARED, RID_LOAD_STACK_RVA, 0xe18c12);
    assert(rid_load_maps == maps + 1);
}
