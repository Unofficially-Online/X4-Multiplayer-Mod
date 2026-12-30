-- The production Linux gate module through LuaJIT's package.loadlib, outside X4:
-- the Lua 5.1 ABI resolves from the running LuaJIT, the `gate` table holds the
-- core methods and none of the unported module methods, and every start refuses
-- at the file pin without touching memory.  luajit test_gate_lua.lua x4lan_gate.so
local path=assert(arg[1],'module path required')
local open=assert(package.loadlib(path,'luaopen_x4lan_gate'))
local gate=assert(open(),'module did not resolve the Lua ABI')
local core={'sha256','start','boot','load_requested','report','poll','stop','frame_timing','qpc_us','tick_rate','wire','propose',
 'world_motion_config','world_motion_capture','world_motion_row','world_motion_status',
 'economy_watch_config','economy_watch_capture','economy_watch_status',
 'economy_load_rng','economy_load_rng_status','economy_load_rng_row',
 'navmesh_post_observe','navmesh_post_observe_status','navmesh_post_observe_row',
 'relay_host','lookahead','lookahead_status','first_wait','lookahead_adaptive','adaptive_forward','adaptive_status','adaptive_plan','bulk_lane','tick_dynamic','tick_test_load','tick_dynamic_status','tick_now','pace_debt','pace_status','virtual_players_status','pilot_slots_max','pilot_slots_status','pilot_slots_pins','pilot_slots_post','pilot_first_stores','pilot_seat_vector','pilot_seat_settle','pilot_seat_live_pose','pilot_slots_registry','pilot_inputs','pilot_capture','pilot_apply','pilot_absent','pilot_inputs_status','pilot_inputs_frame','pilot_pending','pilot_stock','pilot_stock_pins','pilot_stock_capture','pilot_stock_apply','pilot_stock_frame','pilot_stock_status','pilot_stock_cursor','pilot_stock_inject','pilot_stock_local','pilot_input_bank','pilot_why','pilot_present','pilot_present_status','pilot_present_pause','pilot_present_resume','pilot_present_walk_hud','pilot_present_sound','player_sound_status','pilot_fire','pilot_fire_stock','pilot_fire_frame','pilot_fire_guns','pilot_fire_status','pilot_aim','pilot_aim_script','pilot_aim_status','pilot_early','pilot_early_status','sync_view','peer_links','peer_status','wire_crypto','wire_crypto_status','platform','x4_build','verify_stage',
 'world_watch','world_capture','world_capture_nav_v2','world_capture_rolling','world_page','world_detail','world_banks','saved_identity','world_health','world_hash_shields','world_hash_shields_status','flight_faults','flight','avoidance','agent','ship','spline','body','actor','params','snapshot_fixture','snapshot_actor','snapshot_enroll','snapshot_status',
 'path_determinism','path_determinism_status','path_determinism_restamp','path_budget','path_budget_status','region_rng','region_rng_status','region_rng_row',
 'ai_wait_rng','ai_wait_rng_status','ai_wait_rng_row','read_cost',
 'md_resume_rng','md_resume_rng_status','md_resume_rng_row','boot_hold','boot_hold_status','zone_pending','zone_pending_status','spline_phase','spline_calc_delay','spline_calc_watch_status',
 'event_order','event_order_status','event_rows','event_order_row','event_rng','event_rng_status','event_rng_row','build_rng','build_rng_status','build_rng_row',
 'gravidar_key','gravidar_time','gravidar_key_status','gravidar','ai_schedule','ai_schedule_status','ai_schedule_fallbacks',
 'gravidar_deadlines','gravidar_deadlines_status','travel_snapshot','travel_snapshot_status',
 'travel_determinism','travel_determinism_status',
 'path_transform_observe','path_transform_observe_status','path_transform_observe_row',
 'runtime_ids','runtime_ids_status','runtime_ids_word','runtime_ids_map_row','runtime_ids_caller_row','runtime_ids_callers','runtime_ids_removes','runtime_ids_remove_row','death_all','death_all_status','death_all_row','wreck_clock','wreck_clock_row','view_slots','path_transforms','path_transforms_status','path_transforms_row','contact_orient','contact_orient_status','ui_lazy','ui_lazy_status','ui_lazy_row','ui_lazy_callers','bullet_cadence','bullet_cadence_status','fit_rows','fit_row','fit_status','world_controller',
 'script_rng','script_rng_status','script_rng_row','script_rng_own_entries','md_timed_rng','md_timed_rng_status','find_order','find_order_status','find_order_row','loadout_order','loadout_order_status','loadout_order_row','nav_key','nav','attention','shape','attention_all','attention_all_status','step_trace','step_trace_arm','step_trace_status','step_trace_row','step_chain','fp_redirect','fp_redirect_watch','fp_redirect_status','fp_redirect_row','fp_redirect_solver','coverage','coverage_frame','coverage_status','coverage_row','nav_cadence','nav_cadence_status','nav_cadence_row','nav_cadence_watch','nav_probe_init','nav_params_init','created_identities','portable_created','created_load','created_identities_status','created_row','created_identity','created_runtime','gravidar_wide','gravidar_wide_status','spawn_rng','spawn_rng_status','spawn_rng_row','fork_save','fork_save_status','fp_redirect_drones','fp_attack','fp_attack_watch','fp_attack_status','fp_attack_row',
 'weapon_fire_rng','weapon_fire_rng_status','engine_refresh_rng','engine_refresh_rng_status','spline_join_all','spline_join_all_status',
 'mass_traffic','mass_traffic_status','region_pass','region_pass_status','pass_stride','actor_rng_all','actor_rng_all_status','actor_rng_ml','actor_rng_ml_status','actor_rng_rows','actor_rng_row','move_rng','move_rng_status','move_rng_rows','move_rng_row','turret_boot','turret_boot_status','view_events','view_events_status','nav_local_hold','nav_local_hold_status','nav_local_hold_rows','ship_sound_rng','ship_sound_rng_status','present_rng','present_rng_status','present_rng_row','present_rng_trace','view_points','view_points_frame','view_points_status','view_points_rows','view_points_row','view_points_triggers','view_points_ui','view_points_source','view_points_mask','view_present','view_points_max','ship_bodies','ship_bodies_status','gate_sweep','gate_sweep_status',
 'player_timer','player_timer_status','tempzone_order','tempzone_near','tempzone_order_status','tempzone_order_row','warp_rng','warp_rng_status','warp_rng_row',
 'ui_replay_pins','ui_replay','ui_replay_take','ui_replay_stage','ui_replay_push','ui_replay_lua','ui_replay_local','ui_replay_bypass','ui_replay_result','ui_replay_fail','ui_replay_split','stop_held','ui_replay_ref','ui_replay_resolve','ui_replay_saved','ui_replay_queue_run','ui_replay_queue_seen','ui_replay_queue_index','ui_replay_ship_refused','ui_replay_frame','ui_replay_status','ui_replay_refusals','ui_replay_missile_hold',
 'ui_guard_pins','ui_guard','ui_guard_status','ui_guard_refusals','ui_compslot','ui_compslot_talk','ui_compslot_seat_hint','ui_compslot_picker','pilot_suited','ui_reload_hold','ui_reload_leave','ended_note','ui_bulk','ui_bulk_hold','ui_bulk_count','ui_bulk_take','ui_bulk_commit','ui_bulk_release','ui_bulk_part','ui_bulk_event_ok','ui_bulk_sweep','ui_bulk_status','ui_plan_events',
 'ui_codes','ui_codes_status',
 'ui_trade_pins','ui_trade_subject','ui_trade_run','ui_trade_scope','ui_trade_scope_end','ui_trade_money','ui_trade_account','ui_trade_frame','ui_trade_status',
 'ui_build_long','ui_build','ui_build_add','ui_build_flush','ui_build_part','ui_build_step','ui_build_lua_done','ui_build_plan','ui_build_planned','ui_build_plot','ui_build_frame','ui_build_status','ui_build_refusals','ui_build_sweep','ui_build_sent','ui_build_transfer',
 'ui_missions','ui_missions_push','ui_missions_run','ui_missions_cue_ref','ui_missions_cue_resolve','ui_missions_frame','ui_missions_state','ui_missions_status','ui_missions_rows',
 'ui_faction_pins','ui_faction','ui_faction_part','ui_faction_run','ui_faction_frame','ui_faction_state','ui_faction_status','ui_faction_refusals','ui_faction_view','player_settings',
 'ui_inventory','ui_inventory_scope','ui_inventory_player','ui_inventory_kinds','ui_inventory_status',
 'pilot_death','pilot_death_frame','pilot_death_cause','pilot_death_ship','pilot_death_suit','pilot_death_home','pilot_death_range','pilot_death_out','pilot_death_status','pilot_suit_wares','pilot_slot_made','pilot_ship','shared_listeners','shared_chains','shared_kinds','autopilot_handover','computer_forward',
 'pilot_handover','pilot_abort','pilot_absent_state','pilot_absent_restore','pilot_join_park_at','pilot_players_state','pilot_join_state','pilot_join_in_window','pilot_join_slotk_quats','pilot_join_slotk_words','pilot_dump','pilot_join_status',
 'join_arm','join_result','join_load','join_handover','join_base','join_lua','join_lua_state','join_status','join_unpaired','join_t1_row','join_shape_at','join_avdc_at','traffic_active_state','traffic_active_restore','traffic_quiet_at','traffic_pass_status',
 'play_mode','fast_reads','render_rng_split','render_rng_split_status','parked','parked_status',
 'warp_exit','warp_exit_status','flight_limits','flight_limits_status','body1_mass','body1_mass_status','body1_mass_census','body_step_diag','body_step_status','body_step','velocity','velocity_status','impulse_diag','impulse_status','impulse','ik_joints','ik_status','ik_step','ik_step_status','nav_probes','steer_roll','steer_roll_status','avoid_angle','avoid_angle_status','pursuit_speed','pursuit_speed_status','weave_phase','weave_phase_status','contact','contact_clear','contact_status','worker_layout','worker_layout_status','island_order','island_order_status','constraint_diag','constraint','constraint_clear','constraint_status','contact_mass','contact_mass_status','area_jobs','area_jobs_status','ik_wrap','ik_wrap_status','region_camera','region_camera_frame','region_camera_status','runtime_ids_local','runtime_ids_probe'}
local rust_extras={'host_switch','perf_status','selftest','steam_rich_presence','steam_rich_presence_clear'}
local count=0
for _,name in ipairs(core) do assert(type(gate[name])=='function','missing gate.'..name) end
local expected=#core
if gate.selftest~=nil then
 for _,name in ipairs(rust_extras) do assert(type(gate[name])=='function','missing rust gate.'..name) end
 expected=expected+#rust_extras
end
for _ in pairs(gate) do count=count+1 end
assert(count==expected,'unexpected gate methods: '..count..' expected '..expected)
for _,name in ipairs({'world_trace','thread_rng','boot_rng_anchor'}) do
 assert(gate[name]==nil,'unported method present: '..name)
end
assert(gate.platform()=='linux')
local xb_num,xb_name,xb_unm,xb_first,xb_unmb,xb_firstb,xb_seen,xb_for=gate.x4_build()
assert(xb_num==611726 and xb_name=='9.00' and xb_unm==0 and xb_first==0 and xb_unmb==0 and xb_firstb==0 and xb_seen==0 and xb_for=='')
assert(gate.travel_determinism()==0,'ordered jobs must refuse outside a verified session')
assert(gate.build_rng()==0,'build RNG must refuse outside a verified session')
assert(gate.zone_pending(1)==0,'zone pending must refuse outside a verified session')
assert(gate.spline_phase(1)==0 and gate.spline_calc_delay(10)==0,'spline phase must refuse outside a verified session')
assert(gate.event_rng('key')==0 and gate.event_rng('observe', 1, 2)==0 and gate.event_rng('invalid')==0,
 'event RNG must refuse outside a verified session')
assert(gate.world_motion_config('000000000006ec76',1,2)==0,'motion observer must refuse outside a verified live session')
-- Canonical shields arm only on a running gate (its image verified), and only in canonical mode.
assert(gate.world_hash_shields('canonical')==0 and gate.world_hash_shields('view')==0 and gate.world_hash_shields_status()=='mode=off canonical=0')
assert(gate.sha256('')=='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855')
assert(gate.sha256('abc')=='ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
assert(gate.sha256(string.rep('a',1000000))=='cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0')
assert(gate.sha256('a\0b')~=gate.sha256('a'),'embedded zero bytes must count')
assert(gate.poll()==nil and gate.frame_timing()==nil)
assert(gate.wire(3,4)==1 and gate.wire(3,9)==0 and gate.wire(2,3)==0 and gate.wire(1.5,2)==0)
assert(gate.lookahead(2)==1 and gate.lookahead(9)==0 and gate.lookahead(-1)==0)
assert(gate.wire(2,2)==1 and gate.lookahead(1)==0,'protocol 4 needs wire 3')
assert(gate.relay_host('10.1.2.3')==1 and gate.relay_host('256.1.1.1')==0 and gate.relay_host('1.2.3')==0)
assert(gate.relay_host('127.0.0.1')==1)
local token,digest=string.rep('0',32),string.rep('a',64)
-- Not the pinned X4 build: refused at the file pin; the gate stays unused.
assert(gate.boot(1,47000,token,5000,digest,0)==11 and gate.verify_stage()=='file')
assert(gate.start(1,47000,token,5000,digest,0)==11)
assert(gate.boot(1,47000,'short',5000,digest,0)==10)
assert(gate.boot(1,80,token,5000,digest,0)==10)
assert(gate.boot(1,47000,token,5000,digest,32)==105,'unported option bits refuse before anything else') -- 32: ai_diag
assert(gate.boot(1,47000,token,5000,digest,0.5)==10)
-- World identities (2^46) are a ported option: refused only at the file pin here.
assert(gate.boot(1,47000,token,5000,digest,70368744177664)==11)
assert(gate.boot(1,47000,token,5000,digest,70368744177664+2)==11) -- with the frame seed
assert(gate.boot(1,47000,token,5000,digest,70368744177664+3)==11) -- with serial pathing
assert(gate.boot(1,47000,token,5000,digest,70368744177664+32)==105) -- 32: ai_diag (4, flight_diag, is ported)
local summary,why=gate.world_capture(1)
assert(summary==nil and why:match('stage=') and gate.world_page(0)==nil and gate.world_banks()==nil)
local rolling, rolling_why=gate.world_capture_rolling(1,1)
assert(rolling==nil and rolling_why:match('stage='))
assert(gate.poll()==nil and gate.stop()==0 and gate.load_requested()==0)
-- Non-blocking save by fork: refused outside an admitted session; its status is readable once stopped.
assert(gate.fork_save(600,'join_600','/tmp/x4save')==0)
assert(gate.fork_save_status():match('^state=off tick=0 '))
assert(gate.report(0,digest)==0 and gate.propose(0,'')==0)
assert(gate.wire(3,3)==1,'still configurable: never started')
assert(type(gate.qpc_us())=='number' and gate.qpc_us()>0)
assert(gate.lookahead_status():match('^lookahead=0 '))
-- Protocol 5 adaptive wire, bulk lane, pilot slots & flight inputs.
assert(gate.wire(3,2)==1)
assert(gate.first_wait(60000)==1 and gate.first_wait(500)==0 and gate.first_wait(900001)==0)
assert(gate.lookahead_adaptive(4)==1 and gate.lookahead_adaptive(0)==0 and gate.lookahead_adaptive(25)==0)
assert(gate.adaptive_forward(1)==1 and gate.adaptive_forward(0)==1 and gate.adaptive_forward(2)==0)
assert(gate.adaptive_status():match('^adaptive kmax=4 epoch=0 '))
assert(gate.adaptive_plan()==nil)
assert(gate.pace_debt(0,0)==1 and gate.pace_debt(10,5)==0)
assert(gate.pace_status():match('^pace=0 hz=60 '))
assert(gate.bulk_lane('on')==0 and gate.bulk_lane('pump')==0 and gate.bulk_lane('status'):match('^on=0 '))
assert(gate.virtual_players_status():match('^regions='))
assert(gate.pilot_slots_max()==8)
assert(gate.pilot_slots_status():match('^armed=0 '))
assert(gate.pilot_slots_pins()==0,'pilot slots pins must refuse without verified image')
assert(gate.pilot_slots_post(1)==1 and gate.pilot_first_stores(1)==1 and gate.pilot_seat_vector(1)==1 and gate.pilot_seat_settle(1)==1)
assert(gate.pilot_inputs_status():match('^armed=0 stage=off pins=0 installed=0 '))
assert(gate.pilot_inputs_frame():match('^tick=0 applied=0 ') and gate.pilot_pending()==0)
assert(gate.pilot_absent(0,0)==1 and gate.pilot_absent(0,1)==1)
assert(gate.pilot_inputs(2,'wire',3,1,0,1)==0,'pilot_inputs must refuse outside an active session')
-- Slice 2D-3: pilot_stock, pilot_present, pilot_fire, pilot_aim, pilot_early
local st_ok,st_why=gate.pilot_stock(1,3,0)
assert(st_ok==0 and type(st_why)=='string')
local sp_ok,sp_why=gate.pilot_stock_pins()
assert(sp_ok==0 and type(sp_why)=='string')
assert(gate.pilot_stock_status():match('^armed=0 stage=off '))
assert(gate.pilot_stock_frame()==nil and gate.pilot_input_bank()==nil)
assert(type(gate.pilot_why())=='string')
local pr_ok,pr_why=gate.pilot_present(1)
assert(pr_ok==0 and type(pr_why)=='string')
assert(gate.pilot_present_status():match('^present=off '))
assert(gate.pilot_present_pause()==0 and gate.pilot_present_resume()==0)
assert(gate.player_sound_status():match('^why='))
assert(gate.pilot_fire('record')==0 and gate.pilot_fire_status():match('^mode=off armed=0 '))
assert(gate.pilot_fire_frame()==nil and gate.pilot_fire_guns()==nil)
local am_ok,am_why=gate.pilot_aim(1,1,1)
assert(am_ok==0 and type(am_why)=='string')
assert(gate.pilot_aim_status():match('^armed=0 '))
assert(gate.pilot_early(1)==1 and gate.pilot_early_status():match('^on=1 '))
assert(gate.pilot_early(0)==1 and gate.pilot_early_status():match('^on=0 '))
-- Slice 2D-4: ui_replay, ui_guard, ui_codes, ui_trade, ui_build, ui_missions, ui_faction, ui_inventory, pilot_death, pilot_join
-- Outside a verified session (before gate.boot/start sets ui_thread), every accept_ui()-guarded method fails closed.
local urp_ok,urp_why=gate.ui_replay_pins()
assert(urp_ok==0 and type(urp_why)=='string')
local ur_ok,ur_why=gate.ui_replay(63)
assert(ur_ok==0 and type(ur_why)=='string')
assert(gate.ui_replay_status()==nil and gate.ui_replay_frame()==nil and gate.ui_replay_local()==0)
assert(gate.ui_replay_split():match('^apart=0 ') and gate.stop_held():match('^apart=0 '))
local ug_ok,ug_why=gate.ui_guard_pins()
assert(ug_ok==0 and type(ug_why)=='string')
assert(gate.ui_guard_status()==nil and gate.ui_codes(1)==0 and gate.ui_codes_status():match('^on=0 '))
local ut_ok,ut_why=gate.ui_trade_pins()
assert(ut_ok==0 and type(ut_why)=='string')
assert(gate.ui_build_long(1)==0 and gate.ui_build_status()==nil)
assert(gate.ui_missions_status()==nil)
local uf_ok,uf_why=gate.ui_faction_pins()
assert(uf_ok==0 and type(uf_why)=='string')
assert(gate.ui_inventory_kinds()==0 and gate.ui_inventory_status()==nil and gate.ended_note('test',164)==nil)
local pd_ok,pd_why=gate.pilot_death(300,1)
assert(pd_ok==0 and type(pd_why)=='string')
assert(gate.pilot_death_status()==nil and gate.pilot_death_frame()==nil and gate.pilot_death_cause(1)==nil)
assert(gate.pilot_suited(1)==0 and gate.pilot_ship(1)==nil)
assert(gate.pilot_join_status()==nil and gate.pilot_join_in_window(1)==0 and gate.pilot_join_slotk_quats(1)==0 and gate.pilot_join_slotk_words(7)==0)
assert(gate.join_arm(100,2,1,'/tmp',0)==0 and gate.join_result()==nil)
assert(gate.join_base()==nil and gate.join_lua_state()==nil and gate.join_status()==nil)
assert(gate.traffic_active_state()==nil and gate.traffic_active_restore('v1|z1')==0)
-- Hardening: play_mode, fast_reads, render_rng_split
assert(gate.play_mode()==1 and gate.fast_reads()==1)
assert(gate.render_rng_split('split')==0 and gate.render_rng_split('bad')==0)
assert(gate.render_rng_split_status():match('^mode=off '))
assert(gate.nav_local_hold(1)==0 and gate.nav_local_hold_status()==nil and gate.nav_local_hold_rows()==nil)
assert(gate.ship_sound_rng('split')==0 and gate.ship_sound_rng_status()==nil)
assert(gate.present_rng()==0 and gate.present_rng_status()==nil and gate.present_rng_row(0)==nil and gate.present_rng_trace(1,5)==0)
assert(gate.view_points('players')==0 and gate.view_points_frame(1)==0 and gate.view_points_status()==nil and gate.view_points_max()==8)
assert(gate.view_points_triggers('block')==0 and gate.view_points_ui('block')==0 and gate.view_points_source('ship')==0 and gate.view_present(2)==0)
assert(gate.ship_bodies()==0 and gate.ship_bodies_status()==nil and gate.gate_sweep()==0 and gate.gate_sweep_status()==nil)
if gate.selftest~=nil then
 local fails,log=gate.selftest()
 assert(fails==0 and type(log)=='string' and log:match('PASS sha256 abc') and not log:match('FAIL'),
  'selftest failed: '..tostring(fails)..' '..tostring(log))
end
-- Restore wire 2 for the wire_crypto checks below (clears wire_adaptive).
assert(gate.wire(2,2)==1)
-- Wire crypto (opt-in): needs protocol 3 and a well-formed credential; nothing is armed until then.
assert(gate.wire(2,2)==1 and gate.wire_crypto('x4c1:'..string.rep('1',64)..':'..string.rep('2',64))==0,'wire crypto needs wire 3')
assert(gate.wire(3,2)==1 and gate.wire_crypto('x4c1:short')==0 and gate.wire_crypto(nil)==0)
assert(gate.wire_crypto_status():match('^armed=0 '))
assert(gate.wire_crypto('x4c1:'..string.rep('1',64)..':'..string.rep('2',64))==1 and gate.wire_crypto_status():match('^armed=1 established=0 keyed=0 '))
-- Armed under protocol 2 (a later gate.wire(2,2)): start/boot refuse with 10 before any pin is read.
assert(gate.wire(2,2)==1 and gate.boot(1,47000,token,5000,digest,0)==10 and gate.start(1,47000,token,5000,digest,0)==10)
assert(gate.wire(3,2)==1 and gate.boot(1,47000,token,5000,digest,0)==11,'armed with protocol 3: the file pin decides')
-- Dynamic tick rate refuses when wire_crypto is armed.
assert(gate.tick_dynamic(20,60)==0,'tick_dynamic must refuse with wire_crypto armed')
assert(gate.tick_dynamic_status():match('^dynamic=0 '))
local hz,sw,ep,un=gate.tick_now()
assert(hz==60 and sw==0 and ep==0 and un==0)
-- A second load returns the same module state (X4 reloads its UI).
local again=assert(package.loadlib(path,'luaopen_x4lan_gate'))()
assert(again.wire(2,2)==1 and again.poll()==nil)
print('LUA BRIDGE PASS methods='..count)
