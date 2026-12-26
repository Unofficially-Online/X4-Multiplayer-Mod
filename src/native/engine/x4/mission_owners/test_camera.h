/* The live stream (the owner's report of 19 Dec: player 1's stream on every screen). The signal on player
 * 1's own entity makes the script's frame slot 1's, player 2's stays slot 2's, and a conversation's outcome
 * is the talker's; what the camera watches (a player's ship) names nobody. The stream's other frames show
 * for the player who started it last. */
{
    static _Alignas(16) unsigned char camera[0x80], start[0x200], shot[0x200];
    const uint32_t active_was = stats.active, slot_was = stats.slot;
    const int mdp_was = mdp_armed, cvo_armed_was = cvo_armed;
    const unsigned event_was = cvo_event_slot;
    size = strlen("CinematicCamera");
    memcpy(camera + CUE_PATH_SCRIPT_NAME, "CinematicCamera", size);
    memcpy(camera + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
    memcpy(camera + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
    tmo_cue(start, cue_vt, 0x5550011, NULL);
    tmo_cue(shot, cue_vt, 0x5550012, NULL);
    at = (uintptr_t)start;
    memcpy(start + CUE_PATH_DEF, &at, 8);
    at = (uintptr_t)shot;
    memcpy(shot + CUE_PATH_DEF, &at, 8);
    at = (uintptr_t)camera;
    memcpy(start + CUE_PATH_SCRIPT, &at, 8);
    memcpy(shot + CUE_PATH_SCRIPT, &at, 8);
    mdp_armed = 1;
    stats.active = 1;
    mpp_camera_by = 0;
    mpp_camera_frames = mpp_group_frames = 0;
    mpp_groups_on = 1;
    assert(mpp_notice_script(start) == MPP_NOTICE_CAMERA && mpp_notice_script(cue) == 1);
    /* nobody streamed yet: a frame of the script is nobody's */
    snprintf(frame.id.name, sizeof(frame.id.name), "CinematicCamera.CinematicCameraManager.Shot");
    assert(!mpp_frame_enter(shot) && !mpp_camera_frames);
    /* player 1 asks for the stream: slot 1's frame, no scope; client 1 presents it, the others do not */
    snprintf(frame.id.name, sizeof(frame.id.name), MPP_CAMERA_START);
    TMO_EVENT(start, 0x7011);
    {
        const unsigned c = mpp_frame_enter(start);
        assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_show_slot() == 1 && !pstk_scope_slot &&
               mpp_camera_by == 1);
        stats.slot = 1;
        assert(!mdp_foreign());
        for (unsigned s = 2; s <= PILOT_SLOTS; s++) {
            stats.slot = s;
            assert(mdp_foreign());
        }
        mpp_frame_leave(c);
        assert(!mpp_depth1 && !mpp_show_slot());
    }
    /* its next shots, by timers or by what the camera watches (player 2's ship): shown for slot 1 */
    snprintf(frame.id.name, sizeof(frame.id.name), "CinematicCamera.CinematicCameraManager.Shot");
    for (unsigned i = 0; i < 3; i++) {
        frame.source = i ? SR_CUE : SR_TIMED;
        TMO_EVENT(shot, i == 1 ? 0x7002 : 0x7001);
        const unsigned c = mpp_frame_enter(shot);
        assert(c == MPP_FRAME_SHOWN && mpp_show_slot() == 1 && !pstk_scope_slot && !mpp_group_frames &&
               mpp_camera_frames == (LONG64)i + 1);
        stats.slot = 2;
        assert(mdp_foreign());
        stats.slot = 1;
        assert(!mdp_foreign());
        mpp_frame_leave(c);
        assert(!mpp_show_slot() && !mpp_shown_depth);
    }
    TMO_EVENT(foreign, 0x7003);
    assert(!mpp_frame_enter(foreign) && mpp_camera_frames == 3); /* another script */
    /* the parameter names the attacker of what the camera watches: not the streamer */
    {
        const uint32_t pk = MPP_VALUE_COMPONENT;
        const uint64_t pv = 0x7012;
        memcpy(shot + MPP_EVENT_PARAM_KIND, &pk, 4);
        memcpy(shot + MPP_EVENT_PARAM, &pv, 8);
        TMO_EVENT(shot, 0x7003);
        const unsigned c = mpp_frame_enter(shot);
        assert(c == MPP_FRAME_SHOWN && mpp_show_slot() == 1);
        mpp_frame_leave(c);
        memset(shot + MPP_EVENT_PARAM_KIND, 0, 0x10);
    }
    /* player 2's: slot 2's frame in its scope, forwarded (player 1's object) or not; then its stream */
    snprintf(frame.id.name, sizeof(frame.id.name), MPP_CAMERA_START);
    pstk_scope_slot = 2;
    for (unsigned i = 0; i < 2; i++) {
        mpp_camera_by = 1;
        pvehk_forward_slot = i ? 2 : 0;
        TMO_EVENT(start, i ? 0x7011 : 0x7012);
        const unsigned c = mpp_frame_enter(start);
        assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 2 && mpp_camera_by == 2);
        stats.slot = 1;
        assert(mdp_foreign());
        stats.slot = 2;
        assert(!mdp_foreign());
        mpp_frame_leave(c);
    }
    pvehk_forward_slot = 0;
    /* its conversation's outcome (the object is the other person): its scope says so */
    mpp_camera_by = 1;
    TMO_EVENT(start, 0x7003);
    {
        const unsigned c = mpp_frame_enter(start);
        assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_camera_by == 2);
        mpp_frame_leave(c);
    }
    pstk_scope_slot = 0;
    {
        const unsigned c = mpp_frame_enter(shot);
        assert(c == MPP_FRAME_SHOWN && mpp_show_slot() == 2);
        mpp_frame_leave(c);
    }
    /* player 2's stream ends. Its forwarded signal had made the manager fire, so it is slot 2's until it waits
     * again. X4 disables the manager and lets it listen again in one frame, which has to be nobody's: the manager
     * hears player 1 as before the stream. Another script's cue stays slot 2's in that frame. */
    {
        static _Alignas(16) unsigned char other[0x200];
        uint32_t state = MPP_STATE_COMPLETE, wanted = MPP_STATE_COMPLETE;
        tmo_cue(other, cue_vt, 0x5550013, NULL);
        at = (uintptr_t)other;
        memcpy(other + CUE_PATH_DEF, &at, 8);
        at = (uintptr_t)others;
        memcpy(other + CUE_PATH_SCRIPT, &at, 8);
        assert(mpp_claim_id(2 | MPP_SLOT_ONCE, 0x5550011) && mpp_claim_id(2 | MPP_SLOT_ONCE, 0x5550013));
        for (unsigned i = 0; i < 2; i++) {
            memcpy(start + MPP_CUE_STATE, &state, 4);
            memcpy(start + MPP_CUE_WANTED, &wanted, 4);
            memcpy(other + MPP_CUE_STATE, &state, 4);
            memcpy(other + MPP_CUE_WANTED, &wanted, 4);
            mpp_once_check(start);
            mpp_once_check(other);
            assert(mpp_slot_of(start) == (i ? 0u : 2u) && mpp_slot_of(other) == 2 &&
                   mpp_once_count == 2 - i);
            wanted = MPP_STATE_DISABLED;
        }
        frame.source = SR_TIMED;
        const unsigned c = mpp_frame_enter(start);
        assert(c == MPP_FRAME_SHOWN && !pstk_scope_slot);
        mpp_frame_leave(c);
        frame.source = SR_CUE;
        mpp_camera_frames--;
        memset(start + MPP_CUE_STATE, 0, 8);
        mpp_count = mpp_once_count = 0;
    }
    /* player 1's conversation: the event's slot says so; another script's frame in it is as before */
    cvo_armed = 1;
    cvo_event_slot = 1;
    assert(!mpp_frame_enter(foreign));
    {
        const unsigned c = mpp_frame_enter(start);
        assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_show_slot() == 1 && mpp_camera_by == 1);
        mpp_frame_leave(c);
    }
    cvo_event_slot = 0;
    {
        char text[4096];
        assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " camera=1/5"));
    }
    /* the notices switched off: nothing of this */
    mpp_notices_on = 0;
    mpp_camera_by = 0;
    TMO_EVENT(start, 0x7011);
    assert(!mpp_frame_enter(start) && !mpp_camera_by);
    mpp_notices_on = 1;
    mpp_camera_frames = mpp_group_frames = 0;
    mpp_groups_on = 0;
    mpp_count = 0;
    memset(frame.id.name, 0, sizeof(frame.id.name));
    frame.source = SR_CUE;
    cvo_armed = cvo_armed_was;
    cvo_event_slot = event_was;
    mdp_armed = mdp_was;
    stats.active = active_was;
    stats.slot = slot_was;
}
