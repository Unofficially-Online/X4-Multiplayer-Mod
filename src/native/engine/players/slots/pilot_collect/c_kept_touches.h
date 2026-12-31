/* players/slots/pilot_collect, kept C part: the touch wrappers' addresses the vtable swap puts in. */
static void *const pkup_touches[PKUP_KINDS] = {(void *)pkup_touch_nav, (void *)pkup_touch_probe,
                                               (void *)pkup_touch_sat, (void *)pkup_touch_tower,
                                               (void *)pkup_touch_wares, (void *)pkup_touch_learn};
