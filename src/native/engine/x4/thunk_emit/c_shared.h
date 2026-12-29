static const thunk_recipe thunk_recipes[] = {
        {0, 32, THUNK_JUMP, 0, 0, 0, (void *)gate_tick, {0}},
        {32, 8, THUNK_POINTER, 0, 0, 0, (void *)path_release, {0}},
        /* 48..63: the range finds' result store (determinism/scripts/find_order.h) */
        {48, 16, THUNK_JUMP, 0, 0, 0, (void *)find_order_space_assign, {0}},
        /* JOIN_JOBINIT_THUNK (64..79): a version 13 joiner's JobEngine::Init */
        {64, 16, THUNK_JUMP, 0, 0, 0, (void *)join_job_init, {0}},
        /* JOIN_BOOTEV_THUNK (80..95): a version 13 joiner's boot event passes */
        {80, 16, THUNK_JUMP, 0, 0, 0, (void *)join_boot_events, {0}},
        /* JOIN_PCF_THUNK (96..111): JOIN_WATCHPCF, PropagateCacheFlags on watched objects */
        {96, 16, THUNK_JUMP, 0, 0, 0, (void *)join_pcf_hook, {0}},
        /* JOIN_FMT_THUNK (112..127): the full-precision join save's conversion calls */
        {112, 16, THUNK_JUMP, 0, 0, 0, (void *)join_fmt_hook, {0}},
        /* 128..143: determinism/scripts/ai.h's stub */
        {128, 16, THUNK_JUMP, 0, 0, 0, (void *)ai_run, {0}},
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    {JOIN_IDS_NODE_THUNK,16,THUNK_JUMP,0,0,0,(void*)join_ids_node_hook,{0}},   /* 144..159: session/join/join_ids.h, the import's component node */
    {JOIN_IDS_CONN_THUNK,16,THUNK_JUMP,0,0,0,(void*)join_ids_conn_hook,{0}},   /* 160..175: its connection node */
    {JOIN_IDS_MADE_THUNK,16,THUNK_JUMP,0,0,0,(void*)join_ids_made_hook,{0}},   /* 176..191: its connection's get-or-make */
    {RID_REMOVE_THUNK,64,THUNK_PAIR,RID_REMOVE_ENTRY,5,32,(void*)rid_remove,{0x48,0x89,0x5c,0x24,0x08}},
    {256,16,THUNK_JUMP,0,0,0,(void*)agent_update,{0}},   /* 256..271; 272..319 was its unused rest */
    {JOIN_SREF_THUNK,16,THUNK_JUMP,0,0,0,(void*)join_sref_hook,{0}},   /* 272..287: session/join/join_sref.h, the script <ref> writers and readers */
    {SVL_UNIVERSE_THUNK,16,THUNK_JUMP,0,0,0,(void*)svl_universe_hook,{0}},   /* 288..303: x4/save_lanes/save.h, the save's call for the universe */
    {SVL_CHILD_THUNK,16,THUNK_JUMP,0,0,0,(void*)svl_child_hook,{0}},   /* 304..319: its two calls for one object */
    {320,64,THUNK_UNWIND_TRAMPOLINE,PARAMS_ENTRY,15,0,NULL,{0x48,0x8b,0xc4,0x55,0x53,0x56,0x57,0x41,0x54,0x41,0x55,0x41,0x56,0x41,0x57}},
    {384,64,THUNK_PAIR,SHAPE_ENTRY,5,32,(void*)shape_move,{0x48,0x89,0x5c,0x24,0x08}},
    /* 448..511 was unowned (between shape and mass); created identities. */
    {448,64,THUNK_PAIR,CREATED_ENTRY,5,32,(void*)created_assign,{0x48,0x89,0x5c,0x24,0x10}},
    {576,64,THUNK_UNWIND_PAIR,ATTENTION_ENTRY,6,32,(void*)attention_refresh,{0x40,0x57,0x48,0x83,0xec,0x20}},
    {640,64,THUNK_PAIR,FLIGHT_CTOR,5,32,(void*)flight_construct,{0x48,0x89,0x5c,0x24,0x18}},
    {704,32,THUNK_JUMP,0,0,0,(void*)gravidar_defer,{0}},
    {800,48,THUNK_PAIR,INTERRUPT_ENTRY,7,32,(void*)interrupt_run,{0x48,0x8b,0xc4,0x48,0x89,0x58,0x20}},
    {896,48,THUNK_PAIR,INTERRUPT_STEP_ENTRY,5,32,(void*)interrupt_step_run,{0x48,0x89,0x5c,0x24,0x08}},
    {944,48,THUNK_PAIR,WORLD_IDENTITY_ENTRY,5,32,(void*)world_identity_import,{0x48,0x89,0x5c,0x24,0x08}},
    /* 992..1023 was unowned (between world identity and nested); census-zone Gravidar wide applies (992..1007). */
    {992,16,THUNK_JUMP,0,0,0,(void*)gwide_apply,{0}},
    {1008,16,THUNK_JUMP,0,0,0,(void*)join_parse_hook,{0}},   /* JOIN_PARSE_THUNK (1008..1023): the joiner's decimal parser calls */
    {1024,64,THUNK_NESTED,0,0,0,(void*)nested_action_run,{0}},
    {1088,64,THUNK_PAIR,NPC_EXEC_ENTRY,5,32,(void*)npc_exec_run,{0x48,0x89,0x5c,0x24,0x08}},
    {1152,64,THUNK_PAIR,NPC_SPEAK_ENTRY,7,32,(void*)npc_speak_run,{0x48,0x8b,0xc4,0x48,0x89,0x58,0x10}},
    {1216,64,THUNK_PAIR,NPC_ENQUEUE_ENTRY,5,32,(void*)npc_enqueue_run,{0x44,0x88,0x4c,0x24,0x20}},
    {1280,64,THUNK_PAIR,NPC_FINISH_ENTRY,5,32,(void*)npc_finish_run,{0x48,0x89,0x5c,0x24,0x18}},
    {1344,320,THUNK_DEADLINE,0,0,0,(void*)npc_deadline_route,{0}},
    {1664,320,THUNK_READY,0,0,0,(void*)npc_ready_observe,{0}},
    {1984,32,THUNK_JUMP,0,0,0,(void*)event_order_deliver,{0}},
    {2016,16,THUNK_JUMP,0,0,0,(void*)script_rng_md_check,{0}},
    {2032,16,THUNK_JUMP,0,0,0,(void*)boot_hold_move,{0}},
    {2496,64,THUNK_PAIR,REQUEST_RVA,5,32,(void*)request_dispatch,{0x48,0x89,0x5c,0x24,0x08}},
    /* 2976..3071 was unowned (after the separately owned 2752..2975); census-zone attribution and order. */
    {2976,48,THUNK_PAIR,WR_CTOR,5,32,(void*)wr_construct,{0x48,0x89,0x5c,0x24,0x18}},
    {3024,48,THUNK_PAIR,TZ_FIND,5,32,(void*)tz_find,{0x48,0x89,0x5c,0x24,0x08}},
    {3072,64,THUNK_PAIR,0xc841b0,5,32,(void*)creation_generate,{0x48,0x89,0x5c,0x24,0x08}},
    {3136,64,THUNK_PAIR,0xc88820,5,32,(void*)creation_station_generate,{0x4c,0x89,0x4c,0x24,0x20}},
    {3200,64,THUNK_PAIR,0xc86860,7,32,(void*)creation_station_loadout,{0x48,0x8b,0xc4,0x48,0x89,0x58,0x10}},
    {3264,64,THUNK_PAIR,0x5e28e0,7,32,(void*)creation_god_prod_spawn,{0x48,0x8b,0xc4,0x48,0x89,0x58,0x18}},
    /* 3328..3391 stays unowned (core/gate.c & test_world_nav.c expect thunk_slot_ready(3328) == 0). */
    {3392,64,THUNK_PAIR,0x5e4cd0,7,32,(void*)creation_god_station_spawn,{0x48,0x8b,0xc4,0x48,0x89,0x58,0x20}},
    {3456,64,THUNK_PAIR,SPAWN_RNG_RESAREA_ENTRY,5,32,(void*)spawn_rng_resarea,{0x48,0x89,0x5c,0x24,0x10}},
    {3584,16,THUNK_JUMP,0,0,0,(void*)spawn_rng_mt_make_real,{0}},
    {SVL_PASSING_THUNK,16,THUNK_JUMP,0,0,0,(void*)svl_passing_hook,{0}},   /* 3600..3615: x4/save_lanes/save.h, a zone's save and its waiting ships */
    {SVL_REST_THUNK,16,THUNK_JUMP,0,0,0,(void*)svl_rest_hook,{0}},   /* 3616..3631: x4/save_lanes/save.h, the end of X4's Save */
    {SVL_JOB_THUNK,16,THUNK_JUMP,0,0,0,(void*)svl_writer_job,{0}},   /* 3632..3647: x4/save_lanes/writer_job.h, the job that writes a save */
        // clang-format on
        {4032, 16, THUNK_JUMP, 0, 0, 0, (void *)md_resume_delay, {0}},
        {4048, 16, THUNK_JUMP, 0, 0, 0, (void *)travel_queue, {0}},
        {4064, 16, THUNK_JUMP, 0, 0, 0, (void *)tsnap_job, {0}},
        {4080, 16, THUNK_JUMP, 0, 0, 0, (void *)find_order_assign, {0}},
};
