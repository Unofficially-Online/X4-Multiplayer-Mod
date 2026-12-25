/* Sample profile, part: the X4 functions counted by name (the marks). A sample counts for a mark when the
 * function is anywhere on its stack, so a mark's count is inclusive time. */

/* X4 9.00's functions by their .pdata start; the labels are ours. */
static sprof_mark sprof_marks[] = {
        {0xef4400u, "moveworker_run", 0, 0},      /* U::MoveWorker::Run: the whole thread */
        {0x122b360u, "gameclient_move", 0, 0},    /* VBI slot 3: events, MD, AI, universe update */
        {0x9fdef0u, "universe_update", 0, 0},     /* UniverseFrameUpdate */
        {0xba600u, "physics_step", 0, 0}, /* XPhys::Scene::Step (every scene; Jolt jobs run inside it) */
        {0x13d3460u, "jolt_update", 0, 0}, /* JPH::PhysicsSystem::Update */
        {0x106d250u, "ai_director", 0, 0}, /* AIDirector::Move: AI scripts */
        {0x1121f80u, "md_scheduler", 0, 0}, /* MDScheduler_Update: mission director */
        {0x834950u, "zone_move", 0, 0}, /* U::Zone::Move: the per-zone Move tree */
        {0x7cc810u, "ship_move", 0, 0}, /* U::Ship::Move */
        {0x6ccf90u, "object_move", 0, 0}, /* U::Object::Move */
        {0x748120u, "positional_move", 0, 0}, /* U::Positional::Move */
        {0x3d5660u, "set_attention", 0, 0}, /* U::Component::SetAttention (and its change handlers) */
        {0x8185b0u, "weapon_fire", 0, 0}, /* U::Weapon slot 998: a shot */
        {0xd73e00u, "spawn_effect", 0, 0}, /* SpawnEffect */
        {0x767410u, "region_move", 0, 0}, /* U::Region::Move: asteroid/debris fields */
        {0xe8f250u, "agent_pathing", 0, 0}, /* Agent_UpdatePathing */
        {0x83e960u, "body_pass", 0, 0}, /* UniverseFrameUpdate's body pass */
        {0x97dff0u, "camera_context", 0, 0}, /* camera enter/leave events */
        {0xb3bad0u, "ui_move", 0, 0}, /* VBI slot 6: UI::CUIController::Move */
        {0x122bfc0u, "render_cameras", 0, 0}, /* VBI slot 10: GameClient render bank, every camera */
        {0xf0b870u, "job_engine", 0, 0}, /* VBI slot 11: U::JobEngine */
        {0x10b12c0u, "gravidar_publish", 0,
         0}, /* the Gravidar publish the gate runs before the pathing release (radar/gravidar.h) */
        /* The region thread's pass (native_gate_sample_profile_thread = 'region'). */
        {0xef30b0u, "region_run", 0, 0}, /* U::Regions::RegionManager::Run: the whole pass */
        {0xef2e90u, "region_removed", 0, 0}, /* Run's removed fields */
        {0xeea8a0u, "region_store_pass", 0, 0}, /* one store's window around its view point */
        {0xee7290u, "region_generate", 0, 0}, /* one cell's content */
        {0xeed4c0u, "region_exclude", 0, 0}, /* a big object's exclusion of the smaller levels' cells */
        {0xee5eb0u, "region_entry_reset", 0, 0}, /* a cell given up */
        {0xeeb530u, "region_store_unload", 0, 0}, /* a store unloaded (a new holder) */
        {0x785db0u, "region_cell_zone", 0, 0}, /* the cell's zone found or made */
        /* The step's serial chain by subsystem: UniverseFrameUpdate's other phases and the script engine. */
        {0x99bb50u, "due_events", 0, 0}, /* U::EventSystem_ProcessDueEvents: due events, MD cues too */
        {0x99a3f0u, "post_event", 0, 0}, /* U::EventSource::PostEvent: an event delivered at once */
        {0xb58bb0u, "script_exec", 0, 0}, /* the script interpreter's run: AI scripts and MD actions */
        {0x3b8280u, "cluster_move", 0, 0}, /* U::Cluster slot 674: a cluster's Move */
        {0x784230u, "sector_move", 0, 0}, /* U::Sector::Move: a sector's own pass and its zones */
        {0xeac170u, "wait_swap", 0, 0}, /* WaitAndSwapBuffers: the pathing orders and the bank flip */
        {0x3d4a80u, "build_cache", 0, 0}, /* U::Component::BuildCache: the view cache build */
        {0xef41e0u, "publish_views", 0, 0}, /* PublishComponentViewCache */
        {0x1092e80u, "release_list", 0, 0}, /* the release list (zero-reference entries) */
        /* The MoveWorker's other per-frame slots (the step's time outside slots 3, 6, 10 and 11). */
        {0x14d2620u, "slot_ticker", 0, 0}, /* VBI slot 1: game- and real-time timers */
        {0xdcc80u, "slot_input", 0, 0}, /* VBI slot 4: XIn::Base */
        {0x129f370u, "slot_characters", 0, 0}, /* VBI slot 8: character animation */
        {0x14ea490u, "slot_sound", 0, 0}, /* VBI slot 9: XSfx::Base::Move */
        {0x149010u, "slot_steam", 0, 0}, /* VBI slot 14 */
        {0x8e7c90u, "flush_orphans", 0, 0}, /* the parentless components' view cache builds */
        /* The end of UniverseFrameUpdate, between the view cache and the end of the slot. */
        {0xf64930u, "particles", 0, 0}, /* the particle systems' step */
        {0x717ed0u, "pick", 0, 0}, /* the crosshair and cursor pick's rays */
        {0xd7f8d0u, "foot_update", 0, 0}}; /* the FirstPersonController's update */
#define SPROF_MARKS (sizeof(sprof_marks) / sizeof(*sprof_marks))
