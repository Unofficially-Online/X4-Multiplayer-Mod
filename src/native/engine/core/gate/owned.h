/* Gate, part: the relay link's end (close_connection) and the sites the gate owns (gate_sites_owned,
 * gate_sites_unowned: the same terms in the same order, each with its text). */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (links_close, terms_check) */
#include "core/ahead.h"
/* The relay's socket, closed once, with the peer links. */
static void close_connection(void) {
    peer_close();
    SOCKET owned = (SOCKET)InterlockedExchange64((volatile LONG64 *)&connection, (LONG64)INVALID_SOCKET);
    if (owned != INVALID_SOCKET) {
        x4_ahead_settle(X4_AHEAD_SENDS); /* it may send with this socket still (core/net/bulk_lane.h) */
        closesocket(owned);
        WSACleanup();
    }
}
/* Every patched word of the gate and the modules still holds our bytes: checked every gate tick (stop 3). */
static int gate_sites_owned(void) {
    if (!minimize_owned()) {
        return 0;
    }
    if (!sl_setup_owned()) {
        return 0;
    }
    return !(*(uint64_t *)(X4P(WORD_RVA)) != patched_word ||
             (path_installed && *(unsigned __int128 *)(X4P(0xef4610)) != path_patched) || !travel_owned() ||
             !ppar_owned() || !tsnap_owned() || !pilot_owned() ||
             (ship_installed && *(void **)(X4P(SHIP_ENTRY)) != (void *)ship_move) || !ship_ml_owned() ||
             !weapon_owned() || !bullet_owned() || !bullet_cadence_owned() || !speak_timer_owned() ||
             !cr_owned() || !nav_cadence_owned() || !nav_player_owned() || !ss_owned() || !pt_owned() ||
             !wr_owned() || !iorder_owned() || !uhf_owned() || !gshadow_owned() || !gplay_owned() ||
             !gturn_owned() || !corient_owned() || !tz_owned() || !gwide_owned() || !view_owned() ||
             !mt_owned() || !rc_owned() || !wfire_owned() || !ptrace_owned() || !sorder_owned() ||
             !cplay_owned() || !erng_owned() || !eev_owned() || !brng_owned() || !ul_owned() ||
             !noct_owned() || !nmesh_owned() || !pmath_owned() || !nrw_owned() || !scw_owned() ||
             !navs_owned() || !xrcp_owned() || !fpenv_owned() || !pdec_owned() || !pbud_owned() ||
             !ptf_owned() || !bpose_owned() || !ll_owned() || !oc_owned() || !po_owned() || !ma_owned() ||
             !eco_owned() || !slotw_owned() ||
             (attention_installed && *(uint64_t *)(X4P(ATTENTION_ENTRY)) != attention_patched_word) ||
             (death_installed && *(void **)(X4P(DEATH_ENTRY)) != (void *)death_listener) ||
             (death_installed && !death_all_owned()) ||
             (params_installed && *(unsigned __int128 *)(X4P(PARAMS_ENTRY)) != params_patched_word) ||
             (nav_installed && *(void **)(X4P(NAV_ENTRY)) != (void *)nav_move) ||
             (velocity_installed && *(void **)(X4P(VELOCITY_ENTRY)) != (void *)velocity_move) ||
             (shape_installed && *(uint64_t *)(X4P(SHAPE_ENTRY)) != shape_patched_word) ||
             (agent_installed && *(int32_t *)(X4P(AGENT_REL)) != agent_patched_rel) ||
             (ai_installed && *(unsigned __int128 *)(X4P(AI_WORD)) != ai_patched_word) ||
             (radar_installed && *(void **)(X4P(RADAR_ENTRY)) != (void *)radar_handler) ||
             (interrupt_installed && *(uint64_t *)(X4P(INTERRUPT_ENTRY)) != interrupt_patched_word) ||
             !script_rng_owned() || !md_timed_owned() || !boot_hold_owned() || !md_resume_owned() ||
             !find_order_owned() || !region_rng_owned() || !ai_wait_owned() || !spawn_rng_owned() ||
             !gdl_owned() ||
             (interrupt_step_installed &&
              *(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) != interrupt_step_patched_word) ||
             (nested_action_installed &&
              *(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) != nested_action_patched) ||
             (npc_exec_installed && *(uint64_t *)(X4P(NPC_EXEC_ENTRY)) != npc_exec_patched_word) ||
             (npc_speak_installed && *(uint64_t *)(X4P(NPC_SPEAK_ENTRY)) != npc_speak_patched_word) ||
             (npc_enqueue_installed && *(uint64_t *)(X4P(NPC_ENQUEUE_ENTRY)) != npc_enqueue_patched_word) ||
             (npc_finish_installed && *(uint64_t *)(X4P(NPC_FINISH_ENTRY)) != npc_finish_patched_word) ||
             (npc_ready_installed && *(unsigned __int128 *)(X4P(NPC_READY_WORD)) != npc_ready_patched) ||
             (npc_deadline_installed &&
              *(unsigned __int128 *)(X4P(NPC_DEADLINE_WORD)) != npc_deadline_patched) ||
             (world_identity_installed &&
              *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) != world_identity_patched_word) ||
             (created_installed && *(uint64_t *)(X4P(CREATED_ENTRY)) != created_patched_word) ||
             (rid_installed && *(uint64_t *)(X4P(RID_REMOVE_ENTRY)) != rid_patched_word) ||
             (interrupt_event_installed &&
              *(void **)(X4P(INTERRUPT_EVENT_ENTRY)) != (void *)interrupt_event) ||
             (gravidar_installed && *(uint64_t *)(X4P(GRAVIDAR_WORD)) != gravidar_patched_word) ||
             (gravidar_unit_installed && *(void **)(X4P(GRAVIDAR_UNIT_ENTRY)) != (void *)gravidar_unit) ||
             (flight_installed && *(void **)(X4P(FLIGHT_ENTRY)) != (void *)flight_update) ||
             !seta_speed_ok() ||
             (flight_ctor_installed && *(uint64_t *)(X4P(FLIGHT_CTOR)) != flight_ctor_patched_word) ||
             (event_order_installed && *(uint64_t *)(X4P(EVENT_ORDER_SITE)) != event_order_patched_word) ||
             *(unsigned short *)(X4P(0xfa3302)) != 0x9066 || *(double *)(X4P(0x6adfc60)) != gate_tick_dt() ||
             *(unsigned char *)(X4P(0x6adfc58)));
}
/* Which term of gate_sites_owned failed first (stop reason 3 diagnostics); NULL: all owned. */
static const char *gate_sites_unowned(void) {
    if (!minimize_owned()) {
        return "!minimize_owned()";
    }
    if (!sl_setup_owned()) {
        return "!sl_setup_owned()";
    }
    if (*(uint64_t *)(X4P(WORD_RVA)) != patched_word) {
        return "*(uint64_t*)(image+WORD_RVA)!=patched_word";
    }
    if ((path_installed && *(unsigned __int128 *)(X4P(0xef4610)) != path_patched)) {
        return "(path_installed && *(unsigned __int128*)(image+0xef4610)!=path_patched)";
    }
    if (!travel_owned()) {
        return "!travel_owned()";
    }
    if (!ppar_owned()) {
        return "!ppar_owned()";
    }
    if (!tsnap_owned()) {
        return "!tsnap_owned()";
    }
    if (!pilot_owned()) {
        return "!pilot_owned()";
    }
    if ((ship_installed && *(void **)(X4P(SHIP_ENTRY)) != (void *)ship_move)) {
        return "(ship_installed && *(void**)(image+SHIP_ENTRY)!=(void*)ship_move)";
    }
    if (!ship_ml_owned()) {
        return "!ship_ml_owned()";
    }
    if (!weapon_owned()) {
        return "!weapon_owned()";
    }
    if (!bullet_owned()) {
        return "!bullet_owned()";
    }
    if (!bullet_cadence_owned()) {
        return "!bullet_cadence_owned()";
    }
    if (!speak_timer_owned()) {
        return "!speak_timer_owned()";
    }
    if (!cr_owned()) {
        return "!cr_owned()";
    }
    if (!nav_cadence_owned()) {
        return "!nav_cadence_owned()";
    }
    if (!nav_player_owned()) {
        return "!nav_player_owned()";
    }
    if (!ss_owned()) {
        return "!ss_owned()";
    }
    if (!pt_owned()) {
        return "!pt_owned()";
    }
    if (!wr_owned()) {
        return "!wr_owned()";
    }
    if (!iorder_owned()) {
        return "!iorder_owned()";
    }
    if (!uhf_owned()) {
        return "!uhf_owned()";
    }
    if (!gshadow_owned()) {
        return "!gshadow_owned()";
    }
    if (!gplay_owned()) {
        return "!gplay_owned()";
    }
    if (!gturn_owned()) {
        return "!gturn_owned()";
    }
    if (!sinit_owned()) {
        return "!sinit_owned()";
    }
    if (!corient_owned()) {
        return "!corient_owned()";
    }
    if (!tz_owned()) {
        return "!tz_owned()";
    }
    if (!gwide_owned()) {
        return "!gwide_owned()";
    }
    if (!view_owned()) {
        return "!view_owned()";
    }
    if (!mt_owned()) {
        return "!mt_owned()";
    }
    if (!rc_owned()) {
        return "!rc_owned()";
    }
    if (!wfire_owned()) {
        return "!wfire_owned()";
    }
    if (!ptrace_owned()) {
        return "!ptrace_owned()";
    }
    if (!sorder_owned()) {
        return "!sorder_owned()";
    }
    if (!erng_owned()) {
        return "!erng_owned()";
    }
    if (!eev_owned()) {
        return "!eev_owned()";
    }
    if (!brng_owned()) {
        return "!brng_owned()";
    }
    if (!ul_owned()) {
        return "!ul_owned()";
    }
    if (!noct_owned()) {
        return "!noct_owned()";
    }
    if (!pmath_owned()) {
        return "!pmath_owned()";
    }
    if (!nrw_owned()) {
        return "!nrw_owned()";
    }
    if (!scw_owned()) {
        return "!scw_owned()";
    }
    if (!navs_owned()) {
        return "!navs_owned()";
    }
    if (!xrcp_owned()) {
        return "!xrcp_owned()";
    }
    if (!fpenv_owned()) {
        return "!fpenv_owned()";
    }
    if (!pdec_owned()) {
        return "!pdec_owned()";
    }
    if (!pbud_owned()) {
        return "!pbud_owned()";
    }
    if (!ptf_owned()) {
        return "!ptf_owned()";
    }
    if (!bpose_owned()) {
        return "!bpose_owned()";
    }
    if (!ll_owned()) {
        return "!ll_owned()";
    }
    if (!oc_owned()) {
        return "!oc_owned()";
    }
    if (!po_owned()) {
        return "!po_owned()";
    }
    if (!ma_owned()) {
        return "!ma_owned()";
    }
    if (!eco_owned()) {
        return "!eco_owned()";
    }
    if (!slotw_owned()) {
        return "!slotw_owned()";
    }
    if ((attention_installed && *(uint64_t *)(X4P(ATTENTION_ENTRY)) != attention_patched_word)) {
        return "(attention_installed && *(uint64_t*)(image+ATTENTION_ENTRY)!=attention_patched_word)";
    }
    if ((death_installed && *(void **)(X4P(DEATH_ENTRY)) != (void *)death_listener)) {
        return "(death_installed && *(void**)(image+DEATH_ENTRY)!=(void*)death_listener)";
    }
    if ((death_installed && !death_all_owned())) {
        return "(death_installed && !death_all_owned())";
    }
    if ((params_installed && *(unsigned __int128 *)(X4P(PARAMS_ENTRY)) != params_patched_word)) {
        return "(params_installed && *(unsigned __int128*)(image+PARAMS_ENTRY)!=params_patched_word)";
    }
    if ((nav_installed && *(void **)(X4P(NAV_ENTRY)) != (void *)nav_move)) {
        return "(nav_installed && *(void**)(image+NAV_ENTRY)!=(void*)nav_move)";
    }
    if ((velocity_installed && *(void **)(X4P(VELOCITY_ENTRY)) != (void *)velocity_move)) {
        return "(velocity_installed && *(void**)(image+VELOCITY_ENTRY)!=(void*)velocity_move)";
    }
    if ((shape_installed && *(uint64_t *)(X4P(SHAPE_ENTRY)) != shape_patched_word)) {
        return "(shape_installed && *(uint64_t*)(image+SHAPE_ENTRY)!=shape_patched_word)";
    }
    if ((agent_installed && *(int32_t *)(X4P(AGENT_REL)) != agent_patched_rel)) {
        return "(agent_installed && *(int32_t*)(image+AGENT_REL)!=agent_patched_rel)";
    }
    if ((ai_installed && *(unsigned __int128 *)(X4P(AI_WORD)) != ai_patched_word)) {
        return "(ai_installed && *(unsigned __int128*)(image+AI_WORD)!=ai_patched_word)";
    }
    if ((radar_installed && *(void **)(X4P(RADAR_ENTRY)) != (void *)radar_handler)) {
        return "(radar_installed && *(void**)(image+RADAR_ENTRY)!=(void*)radar_handler)";
    }
    if ((interrupt_installed && *(uint64_t *)(X4P(INTERRUPT_ENTRY)) != interrupt_patched_word)) {
        return "(interrupt_installed && *(uint64_t*)(image+INTERRUPT_ENTRY)!=interrupt_patched_word)";
    }
    if (!script_rng_owned()) {
        return "!script_rng_owned()";
    }
    if (!md_timed_owned()) {
        return "!md_timed_owned()";
    }
    if (!boot_hold_owned()) {
        return "!boot_hold_owned()";
    }
    if (!md_resume_owned()) {
        return "!md_resume_owned()";
    }
    if (!find_order_owned()) {
        return "!find_order_owned()";
    }
    if (!region_rng_owned()) {
        return "!region_rng_owned()";
    }
    if (!ai_wait_owned()) {
        return "!ai_wait_owned()";
    }
    if (!spawn_rng_owned()) {
        return "!spawn_rng_owned()";
    }
    if (!gdl_owned()) {
        return "!gdl_owned()";
    }
    if ((interrupt_step_installed &&
         *(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) != interrupt_step_patched_word)) {
        return "(interrupt_step_installed && *(uint64_t*)(image+INTERRUPT_STEP_ENTRY)!=interrupt_step_patc";
    }
    if ((nested_action_installed &&
         *(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) != nested_action_patched)) {
        return "(nested_action_installed && *(unsigned __int128*)(image+NESTED_ACTION_WORD)!=nested_action";
    }
    if ((npc_exec_installed && *(uint64_t *)(X4P(NPC_EXEC_ENTRY)) != npc_exec_patched_word)) {
        return "(npc_exec_installed && *(uint64_t*)(image+NPC_EXEC_ENTRY)!=npc_exec_patched_word)";
    }
    if ((npc_speak_installed && *(uint64_t *)(X4P(NPC_SPEAK_ENTRY)) != npc_speak_patched_word)) {
        return "(npc_speak_installed && *(uint64_t*)(image+NPC_SPEAK_ENTRY)!=npc_speak_patched_word)";
    }
    if ((npc_enqueue_installed && *(uint64_t *)(X4P(NPC_ENQUEUE_ENTRY)) != npc_enqueue_patched_word)) {
        return "(npc_enqueue_installed && *(uint64_t*)(image+NPC_ENQUEUE_ENTRY)!=npc_enqueue_patched_word)";
    }
    if ((npc_finish_installed && *(uint64_t *)(X4P(NPC_FINISH_ENTRY)) != npc_finish_patched_word)) {
        return "(npc_finish_installed && *(uint64_t*)(image+NPC_FINISH_ENTRY)!=npc_finish_patched_word)";
    }
    if ((npc_ready_installed && *(unsigned __int128 *)(X4P(NPC_READY_WORD)) != npc_ready_patched)) {
        return "(npc_ready_installed && *(unsigned __int128*)(image+NPC_READY_WORD)!=npc_ready_patched)";
    }
    if ((npc_deadline_installed && *(unsigned __int128 *)(X4P(NPC_DEADLINE_WORD)) != npc_deadline_patched)) {
        return "(npc_deadline_installed && *(unsigned __int128*)(image+NPC_DEADLINE_WORD)!=npc_deadline_pa";
    }
    if ((world_identity_installed &&
         *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) != world_identity_patched_word)) {
        return "(world_identity_installed && *(uint64_t*)(image+WORLD_IDENTITY_ENTRY)!=world_identity_patc";
    }
    if ((created_installed && *(uint64_t *)(X4P(CREATED_ENTRY)) != created_patched_word)) {
        return "(created_installed && *(uint64_t*)(image+CREATED_ENTRY)!=created_patched_word)";
    }
    if ((rid_installed && *(uint64_t *)(X4P(RID_REMOVE_ENTRY)) != rid_patched_word)) {
        return "(rid_installed && *(uint64_t*)(image+RID_REMOVE_ENTRY)!=rid_patched_word)";
    }
    if ((interrupt_event_installed && *(void **)(X4P(INTERRUPT_EVENT_ENTRY)) != (void *)interrupt_event)) {
        return "(interrupt_event_installed && *(void**)(image+INTERRUPT_EVENT_ENTRY)!=(void*)interrupt_eve";
    }
    if ((gravidar_installed && *(uint64_t *)(X4P(GRAVIDAR_WORD)) != gravidar_patched_word)) {
        return "(gravidar_installed && *(uint64_t*)(image+GRAVIDAR_WORD)!=gravidar_patched_word)";
    }
    if ((gravidar_unit_installed && *(void **)(X4P(GRAVIDAR_UNIT_ENTRY)) != (void *)gravidar_unit)) {
        return "(gravidar_unit_installed && *(void**)(image+GRAVIDAR_UNIT_ENTRY)!=(void*)gravidar_unit)";
    }
    if ((flight_installed && *(void **)(X4P(FLIGHT_ENTRY)) != (void *)flight_update)) {
        return "(flight_installed && *(void**)(image+FLIGHT_ENTRY)!=(void*)flight_update)";
    }
    if (!seta_speed_ok()) {
        return "!seta_speed_ok()"; /* 1.0, or what session/seta.h wrote */
    }
    if ((flight_ctor_installed && *(uint64_t *)(X4P(FLIGHT_CTOR)) != flight_ctor_patched_word)) {
        return "(flight_ctor_installed && *(uint64_t*)(image+FLIGHT_CTOR)!=flight_ctor_patched_word)";
    }
    if ((event_order_installed && *(uint64_t *)(X4P(EVENT_ORDER_SITE)) != event_order_patched_word)) {
        return "(event_order_installed && *(uint64_t*)(image+EVENT_ORDER_SITE)!=event_order_patched_word)";
    }
    if (*(unsigned short *)(X4P(0xfa3302)) != 0x9066) {
        return "*(unsigned short*)(image+0xfa3302)!=0x9066";
    }
    if (*(double *)(X4P(0x6adfc60)) != gate_tick_dt()) {
        return "*(double*)(image+0x6adfc60)!=gate_tick_dt()";
    }
    if (*(unsigned char *)(X4P(0x6adfc58))) {
        return "*(unsigned char*)(image+0x6adfc58)";
    }
    return NULL;
}
#endif
