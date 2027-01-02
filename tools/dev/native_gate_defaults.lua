-- Lockstep session defaults (user decision, 1 November 2026: "everything should be on by default, fail loudly not
-- silently"; reports/LOCKSTEP-DEFAULTS-20261101.txt). Inert without a lockstep session: nothing happens unless
-- X4LAN_CONFIG.native_gate_test is set. Once a session is configured (native_gate_test, slot pN, port, token), every
-- feature and sync fix below is ON unless the session config sets its key to false (or 'off'); a key the config sets
-- keeps the config's value. Diagnostics and measurement keys (D.DIAGNOSTIC) and the keys of D.EXCLUDED stay off.
-- native_gate_defaults = false runs the bare gate (every key as configured, absent = off) and says so in the log.
-- Every default that cannot apply (a prerequisite off or missing, a conflict) is LOUD: an ERROR row with the reason and
-- an info line in game; explicit combinations the relay or the gate would refuse stop before the boot (D.apply errors).
-- Loaded first by every session overlay (ui.xml.files), so the adapters that read X4LAN_CONFIG while loading see the
-- same values as the probe; the probe applies it again (idempotent: the report is kept in cfg._native_gate_defaults).
-- Mirror for the Python tools: tools/dev/native_gate_defaults.py parses this file (one entry per line, below).
X4LAN_NATIVE_GATE_DEFAULTS=nil
local D={VERSION=1}
-- D.ON, in arming order (a key's prerequisites come before it): {'key',VALUE,'needs','why'}, one entry per line.
-- needs, space-separated: 'key' (on), 'key=value', 'key~item' (a list holding item), '!key' (off: a conflict), '@wire3'
-- (protocol 3 input wire: native_gate_clients), '@plan' (native_gate_player_identity_plan), '@fixed' (not protocol 5).
-- VALUE '@name' is derived from the session (D.DERIVE); '@credential' and '@configured' have no default (on only when
-- the session sets them: their absence is reported).
D.ON={
 {'native_gate_hash','battle','','session world: the battle scope of snapshot 005 (12 fixture actors in the declared state)'},
 {'native_gate_snapshot_sha','7816351056e6040d92ae9a4619ae2e15a577fa26a19134f11e20746317e61aa8','','session world: the owned pristine 7.3 snapshot 005, booted without the fixed-tick DLL'},
 {'native_gate_snapshot_fixture',{'0000000000176a13','0000000000176a74','0000000000176ad5','0000000000176b36','0000000000176b97','0000000000176bf8','0000000000176c59','0000000000176c77','0000000000176c95','0000000000176cb3','0000000000176cd1','0000000000176cef'},'native_gate_snapshot_sha native_gate_hash=battle','session world: the saved fixture actors of snapshot 005, enrolled by saved ID'},
 {'native_gate_world_identities',true,'','saved-ID map: every keyed fix and the identity plan resolve objects through it'},
 {'native_gate_serial_pathing',true,'','pathing pass serialized at the gate join'},
 {'native_gate_seed_rng',true,'','per-tick seeded thread RNG words'},
 {'native_gate_flight_rng',true,'','flight model draws keyed'},
 {'native_gate_flight_full',true,'','every flight controller covered (avoidance refresh needs it)'},
 {'native_gate_avoidance_refresh',true,'native_gate_flight_full','avoidance refresh keyed'},
 {'native_gate_steering_init',true,'native_gate_flight_rng','steering initialization keyed'},
 {'native_gate_steering_schema',2,'','steering lifetime in the declared state'},
 {'native_gate_ai_diag',true,'','installs the AI hooks the radar needs (ai_rng is excluded by the keyed script RNG); AI rows only at the trace stride'},
 {'native_gate_radar_diag',true,'native_gate_ai_diag','installs the radar hooks radar_serial needs; rows only when drained'},
 {'native_gate_radar_serial',true,'native_gate_radar_diag native_gate_serial_pathing','radar passes serialized'},
 {'native_gate_radar_rng',true,'native_gate_radar_serial','radar draws keyed'},
 {'native_gate_radar_initial_refresh',true,'native_gate_radar_rng','radar first refresh keyed'},
 {'native_gate_agent_rng',true,'','agent draws keyed'},
 {'native_gate_agent_full',true,'','every agent covered (spline refresh and join need it)'},
 {'native_gate_spline_diag',true,'','installs the spline hooks spline_refresh and spline_join need; rows only at the trace stride'},
 {'native_gate_spline_refresh',true,'native_gate_spline_diag native_gate_agent_full','spline refresh keyed'},
 {'native_gate_spline_join',true,'native_gate_spline_diag native_gate_agent_full native_gate_serial_pathing','spline builds joined at the gate'},
 {'native_gate_spline_join_all',true,'native_gate_spline_join','every spline build joined'},
 {'native_gate_spline_phase',true,'native_gate_serial_pathing','the route calculator runs at two fixed points of the frame only (its routes and the steering path jobs of docking ships): a route reads the same world on every client and a job is done at the same step, however busy its PC (Windows and Linux gates)'},
 {'native_gate_nav_search','steps','','the nav graph search (dock paths, routes, five more callers) stops after a count of its steps (10,000 for its 0.1 s), not after wall-clock time: the same path or none on every PC, and a busy wharf drain no longer waits for three 100 ms time-outs of one dock path (Windows gate; off in mixed sessions)'},
 {'native_gate_ship_rng',true,'','ship draws keyed'},
 {'native_gate_params_init',true,'','flight parameters initialized at a fixed point'},
 {'native_gate_weapon_diag',true,'','registers the fixture guns with the weapon module: their draws are keyed by actor and slot (lockstep_weapon.h); rows only at the trace stride'},
 {'native_gate_weapon_rng',true,'','weapon draws keyed'},
 {'native_gate_nav_rng',true,'','navigation draws keyed'},
 {'native_gate_nav_initial_refresh',true,'','navigation first refresh keyed'},
 {'native_gate_attention_rng',true,'','attention draws keyed'},
 {'native_gate_attention_initial_refresh',true,'','attention first refresh keyed'},
 {'native_gate_death_rng','all','','death draws keyed: every wreck drifts by its tick and portable key (lockstep_death_all.h)'},
 {'native_gate_bullet_rng',true,'','bullet draws keyed'},
 {'native_gate_shape_rng',true,'','physics shape draws keyed'},
 {'native_gate_shape_initial_refresh',true,'','physics shape first refresh keyed'},
 {'native_gate_interrupt_diag',true,'','installs the interrupt hooks the Windows script RNG keys on (no own entries); rows are trace rows'},
 {'native_gate_nested_actions',true,'','nested MD/AI actions observed: the Windows script RNG keys on them'},
 {'native_gate_actor_diag',true,'','the actors raw native state (hull bits, navigation, physics) joins the declared digest'},
 {'native_gate_strict_state',true,'native_gate_actor_diag','strict health and navigation state in the digest'},
 {'native_gate_shield_refresh',true,'native_gate_actor_diag','shield refresh before the state read'},
 {'native_gate_strict_physics',true,'native_gate_actor_diag','physics bodies and attention in the digest'},
 {'native_gate_spline_state',true,'native_gate_strict_physics','spline state in the digest'},
 {'native_gate_order_state',true,'','order queues in the digest (ui/native_gate_orders.lua)'},
 {'native_gate_fleet_state',true,'','fleet membership in the digest (ui/native_gate_fleet.lua)'},
 {'native_gate_rng_schema',2,'','the gate RNG schema is checked every tick (a mismatch stops the session)'},
 {'native_gate_world_hash_stride',3600,'','census: the world digest joins the report every 3600 ticks (30 s at 120 Hz; a split stops at the relay)'},
 {'native_gate_world_hash_schema','WORLD_IMPORTED_2','native_gate_world_hash_stride','census with the enriched navigation fields'},
 {'native_gate_world_hash_shields','canonical','native_gate_world_hash_stride','census shields in canonical form'},
 {'native_gate_world_hash_spread',1800,'native_gate_world_hash_stride !native_gate_world_rolling_slices !native_gate_world_nav_stride !native_gate_world_pages_window !native_gate_motion_watch_zones !native_gate_hybrid !native_gate_world_static','census read in parts over the 1800 ticks before each stride tick instead of in one step; the same objects and roots, each object read at its part tick on every client (lockstep_world_hash.h); also in games with open drop-in slots (native_gate_world_hash_join): the capture at a join T+1 stays one full read, at the join only'},
 {'native_gate_world_record',8,'native_gate_world_hash_stride !native_gate_world_rolling_slices','the objects each of the last eight census captures changed, beside the log (x4lan-census-<k>.txt, about 2 MB per capture, made and written on a writer thread): a census split of a live game names its objects (tools/dev/census_record_diff.py, lockstep_world_hash.h)'},
 {'native_gate_path_determinism',3,'native_gate_serial_pathing','navigation stamps and pathing budget fixed'},
 -- A ship's navigation state (its refresh stamp, bank cursor, re-parent and events) is refreshed by the walk above only, never
 -- by one client's own view (diagnostics/watches/nav_refresh_watch.h NAV_LOCAL_HOLD): a session (3 Dec, 0.25.2) parted at the
 -- census of 19800 when client 2's view refreshed player 3's wingmate before the walk for 3,242 ticks.
 {'native_gate_nav_local_hold',true,'native_gate_path_determinism','a ship navigation state refreshed by the step walk only, never by one client own view (HUD, UI, render)'},
 -- A controller the walk finds already current (a reader refreshed it between the bank flip and the walk) gets the walk's own
 -- stamp (determinism/navigation/path_determinism.h path_det_restamp): the user's 60 Hz game of 4 Dec parted at the census of 12600 on one
 -- ship's refresh stamp, one step apart, after client 1 alone had refreshed 13 batched controllers before the walk.
 {'native_gate_nav_walk_stamp',true,'native_gate_path_determinism','a ship navigation stamp is the step walk own time, whoever refreshed it before the walk'},
 {'native_gate_path_det_fast',1,'native_gate_path_determinism','the step walk of the ship navigation stamps, cheaper with equal results: no saved table lookup for a ship the sealed table did not know, X4s own refresh called directly when the local hold could not apply'},
 -- Pathing batch jobs inline on the pathing thread, in batch order (determinism/navigation/travel_determinism.h), since 11 Nov. The parallel
 -- jobs with a travel snapshot (native_gate_travel_snapshot, the default before) freeze one read between agents; another one
 -- is left: on the eight-slot session a corvette and its five escorts near a far start parted between two clients that had
 -- loaded the same save, at another tick each run (two runs of two), and stayed equal in three runs of three with the jobs
 -- inline. The pass took 7.5 ms instead of 6.3 ms there (two X4 on one PC).
 {'native_gate_travel_determinism',true,'native_gate_serial_pathing native_gate_path_determinism','pathing batch jobs inline in batch order'},
 {'native_gate_path_budget',100,'native_gate_serial_pathing','pathing round robin by count, not by clock'},
 -- Pathing agents in parallel: the simulation of the inline mode exactly, the choice of each client (mixed runs in sync,
 -- 28-29 Nov; a PC hot join with it in sync, 30 Nov pjn3, 10,502 ticks; 30 Nov: 3 PC clients of the 4-player battle
 -- capture with it alone in sync, 8 of 8 censuses); the PC rk9 pathing wait 11.2 -> 4.0 ms a tick.
 {'native_gate_path_parallel',7,'native_gate_travel_determinism native_gate_path_budget !native_gate_travel_snapshot','the pathing agents on the pathing thread and seven helper JobThreads, each formation on one thread in the inline order: the simulation of the inline mode exactly'},
 -- path_lean (5 Dec, live on a second test PC: 3 clients far apart, 9.00, 150 ms; one client in check mode, one lean,
 -- one without: in sync 9,940 ticks, the same world; 98.6 million identities handed over and compared with the old
 -- lookup, none different; the parallel part of the pathing pass 2.06 ms with it against 2.37 ms without, in one run).
 -- Nothing of the simulation: a client's own choice.
 {'native_gate_path_lean',true,'native_gate_path_parallel','the parallel pathing pass without the cost per agent that buys nothing (a lock for a module that is not installed, a locked flag read, a second identity lookup)'},
 -- The walk of the navigation stamps (1.3 to 1.5 ms of a step after the pathing join) in the wait for the pathing pass, and beside
 -- the radar pass; X4 refreshes only the ships with something to tell, where it did (determinism/navigation/path_stamp.h). The same world as the
 -- walk after the join, so a client may choose (6 Dec, 3 clients: off, on and check, 62-ship battle, far apart, 150 ms, 9,940
 -- ticks, 5 censuses equal, 98 million stamps compared, none differ: 8.48 -> 7.48 ms for the wait and the stamps).
 {'native_gate_path_stamp',true,'native_gate_path_parallel','the walk of the navigation stamps in the wait for the pathing pass, not after it: about 1 ms less a step'},
 -- The pass's own walks over every agent on its threads (determinism/navigation/path_pass.h): the same simulation, a client's own choice; one that
 -- cannot arm stays off and the game plays (7 Dec, for the user's test).
 {'native_gate_path_pass',true,'native_gate_path_parallel','the walks of the pathing pass over every agent on its threads (Windows gate)'},
 -- path_keyed (6 Dec, cnA against cnB, 3 clients far apart, 9.00, 150 ms, one run each: a ship removed on one client alone
 -- reached 126 sectors in 19 s and all 141 in two minutes without it; with it one sector after a minute, 14 after nearly five).
 -- Of the simulation: every client alike.
 {'native_gate_path_keyed',12,'native_gate_path_parallel','a far ship its own turn for the full pathing update, by its key, every twelfth step (deterministic far-OOS stride), instead of by its place among all ships: cuts far-OOS full updates 2.4x while keeping linear travel speed identical'},
 -- Ships can undock from one build module in the same step. Keep their update order identical across clients.
 {'native_gate_dock_path_group',true,'native_gate_path_parallel','every ship flying a dock or undock path runs its pathing update on one thread with the others, in the order of their keys: two ships undocking from one module in one step no longer race (observe: counts the passes where the native order differed)'},
 -- The gated Gravidar pass beside the pathing pass, read as at its publish (4 Dec, determinism/scripts/radar/gravidar_shadow.h 'shadow'):
 -- published under the MoveWorker's lock right before the pathing release, joined after the pathing join. While both run,
 -- the radar refresh (0xeaf660, its lookup 0xeaf85b) reads each active unit as it stood at the publish: a copy made at the
 -- first read or before the first write (the pass's slot 7), or before the maker replaces it (0x10b2b93). So the pass reads
 -- what the serial order ('after': the pass after the pathing pass) reads, whatever the threads do. 'pass' (3 Dec) read
 -- live and split the 4-player battle capture at 3600 and 4160-4220; perf6's 'unit' (per-unit waits) split it at 5983.
 -- 'shadow' held it: 4 PC clients, 9.00, 150 ms, 6,599 ticks, 3 censuses equal (radarpar u4sh 20261204-210126; the same
 -- capture with the overlap off in sync too, perf6 u4off). Mixed with 'after' (clients 1+3 'shadow', 2 'after'; the
 -- hotfix, far apart, player 3 in a region field, 8,999 ticks, 5 censuses equal: mx3 20261204-211705). The Gravidar wait
 -- of a step there: 3.6 ms ('after') -> 0.33 ms ('shadow'). Every client of a session takes the same value (a mixed
 -- Windows/Linux session: off, the Linux gate has no twin).
 {'native_gate_gravidar_overlap','shadow','native_gate_radar_serial native_gate_serial_pathing','the Gravidar pass beside the pathing pass, its radar reads as at the publish (copies on first read, first write and replace): what the serial order reads, about 3 ms less Gravidar wait a step'},
 {'native_gate_gravidar_first',true,'native_gate_gravidar_overlap','the radar pass published before the first drain of the route calculator (determinism/scripts/radar/gravidar.h)'},
 -- X4 makes its pathing batches from the PC's job thread count (a 32-thread PC: 10 + 20 batches, a 24-thread one 8 + 14) and
 -- deals the ships into them round-robin, so the path budget's full updates went to other ships on another PC. 30 is the
 -- layout every one-PC test ran with (determinism/threads/worker_layout.h).
 {'native_gate_worker_layout',30,'native_gate_serial_pathing','pathing batches and Jolt jobs laid out as for 30 job threads on every PC'},
 -- 'all+outside' (0.27.0, 17 Dec): the pathing sites' calls outside a joined pass composed from live transforms too; with
 -- 'sim' a destroyed player ship's wreck was composed from one PC's view cache and the game split (path_transforms.md).
 {'native_gate_path_transforms','all+outside','native_gate_serial_pathing','pathing reads simulation transforms, not view caches'},
 {'native_gate_body_pose','sim','','simulation poses for new bodies, mining nodes and greetings, consistent docking limits on departure'},
 -- X4's reference setter and target check test a component's PUBLISHED 'connected' bit (view cache): a joiner's load leaves it
 -- clear where the session has it, so a docking ship lost its carrier reference on the joiner alone (hot join, 15 Dec).
 {'native_gate_body_pose_refs',true,'native_gate_body_pose','pathing tests the live connected state of a reference, not its view cache'},
 -- The two stack walks asked at every call (which scope the frame thread is in; is a cache build on the stack) took 1.0 ms of a
 -- step in the far-apart battle. The gate counts the entries into the three functions they look for and spares the walk while
 -- none is active (core/scope_flags.h). verify (a string): every spared walk made and compared; false: off.
 {'native_gate_scope_flags','active','','the scope questions answered by entry counts, inside a cache build too (Windows gate)'},
 -- Three of a PC's own choice, the same simulation (6 Dec: one client with them, one without, in sync).
 {'native_gate_physics_calls',true,'','the physics step without a Sleep(0) after each job and without the signal of a lock nobody waits for (Windows gate)'},
 -- Observe only (log-1, 12 Dec): the last hull/shield changes and the area damage path's inputs, kept in memory and written beside
 -- the log only at a desync (x4lan-damage-ring.txt), so a health split in a real game names its input (desync-9).
 {'native_gate_damage_ring',true,'','the last hull and shield changes kept in memory, written beside the log at a desync (Windows gate)'},
 {'native_gate_desync_rings',true,'','the newest event, view point and AI script draw records written beside the log at a desync (Windows gate)'},
 {'native_gate_traffic_signal',true,'','the reader locks of mass traffic and the view caches signal only while a writer waits (Windows gate)'},
 {'native_gate_radar_walk','lean','','skip known class checks while gathering the same radar objects in order (Windows gate)'},
 {'native_gate_radar_warm',true,'','fetch upcoming radar lookup data before the scan requests each object (Windows gate)'},
 {'native_gate_texture_find',true,'','the UI finds a texture by name where it found it last (Windows gate)'},
 {'native_gate_cache_prefetch',4,'','the view cache build prefetches the cache flags of the child 4 places ahead (presentation/render/cache_prefetch, Rust; the same world; cut 4 P11 -0.27..-0.45 ms a step)'},
 {'native_gate_holo_steponly',1,'','prepare the HUD holo maps only on step frames (presentation/render/holo_steponly, Rust; cut 4 P7a ~-0.40 ms a step)'},
 {'native_gate_pose_local',4,'','undrawn characters: refresh attachments and bounds every 4th visit (presentation/render/pose_local, Rust; with prefetch -0.27..-0.45 ms a step)'},
 {'native_gate_gravidar_key_all',true,'','Gravidar units keyed'},
 {'native_gate_gravidar_time_sync',true,'','Gravidar times on game time'},
 {'native_gate_gravidar_load_pass',true,'','Gravidar load pass fixed'},
 {'native_gate_gravidar_again_zero',true,'','Gravidar clock of an in-place reload zeroed at the start menu'},
 {'native_gate_gravidar_sector_order',true,'','Gravidar sectors in a fixed order'},
 {'native_gate_gravidar_deadlines',true,'native_gate_world_identities native_gate_gravidar_time_sync','Gravidar deadlines keyed'},
 {'native_gate_gravidar_wide','sort','native_gate_radar_serial native_gate_world_identities','stations radar in a deterministic zone order'},
 {'native_gate_event_order',true,'','due events in a fixed order'},
 {'native_gate_event_rng','key','native_gate_world_identities native_gate_event_order','event listeners draws keyed'},
 {'native_gate_ui_lazy','key','native_gate_world_identities','lazy cargo, trade offer and unit updates keyed per container; UI queries do not bring containers up'},
 {'native_gate_script_rng','key','native_gate_world_identities native_gate_interrupt_diag native_gate_nested_actions','MD and AI script draws keyed'},
 {'native_gate_script_rng_mask',7,'native_gate_script_rng','script RNG scopes: AI, MD, boot'},
 {'native_gate_script_rng_unmapped','key','native_gate_script_rng','AI owners without a portable ID keyed by marker and rank'},
 {'native_gate_ai_schedule',true,'','AI scripts scheduled in a fixed order'},
 {'native_gate_gravidar_scanned',true,'native_gate_gravidar_overlap','the radar pass sorts the zones of the sectors it scans alone (the same simulation, a client own choice)'},
 {'native_gate_gravidar_turn',40,'native_gate_gravidar_overlap native_gate_ai_schedule','the radar scans a 40th of the sectors without a player in a pass (3 Hz at 120 Hz; determinism/scripts/radar/gravidar_turn.h; every client alike)'},
 {'native_gate_md_timed_rng',true,'','MD timed cues keyed'},
 {'native_gate_md_resume_rng',true,'','MD resumed cues keyed'},
 {'native_gate_ai_wait_rng',true,'native_gate_world_identities','load-time AI waits keyed'},
 {'native_gate_boot_hold',true,'','the universe is held until the first gated frame'},
 {'native_gate_find_order','sort','native_gate_world_identities','find candidate lists in saved-ID order'},
 {'native_gate_region_rng','key','native_gate_world_identities','region passes keyed'},
 {'native_gate_spawn_rng','key','','ship loadout generation keyed'},
 {'native_gate_created_identities',true,'native_gate_world_identities','created objects get portable IDs'},
 {'native_gate_portable_created',true,'native_gate_created_identities','created objects keyed by their creation frame'},
 {'native_gate_created_load',true,'native_gate_world_identities native_gate_created_identities','load-created objects keyed'},
 {'native_gate_speech_game_time',true,'','NPC speech on game time'},
 {'native_gate_weapon_fire_rng',true,'native_gate_world_identities','weapon fire draws keyed'},
 {'native_gate_engine_refresh_rng',true,'native_gate_world_identities','engine parameter refreshes keyed'},
 {'native_gate_engine_event',true,'native_gate_engine_refresh_rng','a ship keeps its engine parameter refresh when a player takes or leaves its controls (far from every player its AI pilot never reached travel speed again until it docked), and a ship of an old save that lost it gets it back (Windows gate, off in mixed sessions)'},
 {'native_gate_player_timer',true,'','player timers on game time'},
 {'native_gate_hazard_check',true,'native_gate_player_timer','the hazard check of every player (the hazardous region signal Betty warns on) and its warning click on the tick grid, not on the real time of each PC'},
 {'native_gate_ship_sound_rng','split','','ship sounds on their own RNG word'},
 {'native_gate_move_rng',true,'','station people and signal leaks draw on their own RNG word'},
 {'native_gate_warp_rng',true,'native_gate_world_identities','warp draws keyed'},
 -- A hot joiner's load hands out other BodyIDs (hq129: 61 of 71 live bodies), and Jolt sorted each island's contacts by them
 -- (a docking transport's four contacts solved in another order at 21921, the census of 22200 apart).
 {'native_gate_island_order',true,'native_gate_world_identities','island contacts solved in an order keyed alike on every client'},
 {'native_gate_solver_init',true,'','the simulation objects X4 builds (2,299 pinned allocations: motion solvers, Agents, flight models, behaviours, movement controllers, AI contexts, components) start from zero bytes, filled at the allocation before X4 writes them: the bytes their constructors leave unset otherwise hold heap residue that differs per client'},
 -- Which body of a contact pair is body 1 (the narrow phase's space, the contact caches' keys, the constraint's r1 + u) was
 -- Jolt's lower BodyID: a joiner's or another process's BodyIDs can turn a pair round. Every client runs it, so the Linux
 -- gate needs the twin before Windows and Linux players share a session.
 {'native_gate_contact_orient',true,'native_gate_world_identities','the bodies of contact pairs in an order keyed alike on every client (not by BodyIDs)'},
 -- With the inline jobs too (complete command-list splices either way): a hot join needs the temporary zones' portable order
 -- (hjs1, 11 Nov, without it: 17 objects more on the joiner at the first step after the join).
 {'native_gate_tempzone_order','order','native_gate_world_identities native_gate_serial_pathing native_gate_travel_determinism','temporary zones in a fixed order'},
 {'native_gate_build_rng',true,'native_gate_world_identities','build storage reschedules keyed'},
 {'native_gate_economy_load_rng',true,'native_gate_world_identities','economy schedule keyed at the load'},
 -- The steering behaviours a save builds drew from the loading thread's own word: a loaded dogfighter strafed to the other
 -- side on one PC (10 Dec, a continued game split at step 2).
 {'native_gate_load_steer',true,'native_gate_world_identities','the ships a save puts in a dogfight, spiral or evasion fly the same way on every PC from the first step'},
 -- Every object a save loads drew from the loading thread's own word (import and activation): a crewman's first greeting
 -- test fell on another tick on each PC, his greeting much later split the game (10 Dec, the owner's 'get out of the chair').
 {'native_gate_load_keys',true,'native_gate_world_identities','what a save loads (people, stations, ships) starts out the same on every PC'},
 {'native_gate_anim_load','sync','','an animated part loads its animation file before the simulation reads it, on every PC (the bay platform of a docked ship one step apart after a continue, 10 Dec; costs short hitches in the first steps)'},
 {'native_gate_loadout_order','canonical','','restock wishes in macro-id order'},
 {'native_gate_order_canon','canonical','','generated loadouts and script tables in id order'},
 {'native_gate_pick_order','canonical','','weighted library picks in file order'},
 {'native_gate_macro_arena',true,'','macros in id hash order'},
 {'native_gate_shape_order','sync','','collision files loaded before the part is built'},
 {'native_gate_shape_keep',true,'native_gate_shape_order=sync','every collision file the builder asked for stays in the cache: it loads once a session, not each time a sector goes to high attention again'},
 {'native_gate_character_play','sync','','a body animation start loads its character and motion first and draws on a keyed word (stop 188): the DF2 wharf patrol split without it'},
 {'native_gate_body_clock',true,'native_gate_move_rng native_gate_character_play','a station person animation ends by the simulation time on every client'},
 {'native_gate_body_clock_observe',true,'native_gate_body_clock','a station person animation that started without a noted play (its first one when it is built) also ends by the simulation time, not by the camera-dependent stepping of each client (wharf people 3 ticks apart in 0.25.1)'},
 {'native_gate_body_clock_load',true,'native_gate_body_clock_observe','animations that start during loading use the first simulation step and a shared duration so the end event fires on the same tick for every client'},
 -- The assets the sync loads made resident stay resident (29 Nov, laptop rk9 flight: a motion loaded 9 times, 51-496 ms each, the
 -- flight's longest step; mixed runs with one client keeping and one not stayed in sync, the flight with and without A, the battle).
 {'native_gate_character_keep',true,'native_gate_character_play=sync','the assets a body animation start loaded stay resident (asked again every 30 ticks): a motion loads once, not each time it expired'},
 {'native_gate_portable_math',true,'','CRT math entries on the portable library'},
 {'native_gate_exact_reciprocal',true,'','RCPSS/RSQRTSS exactly rounded'},
 {'native_gate_decimal',true,'','saved values read by the portable decimal reader'},
 {'native_gate_fp_env','default','','MXCSR 0x1f80 on every X4 thread'},
 {'native_gate_cutscene_ready',true,'native_gate_serial_pathing','cutscene readiness at the join'},
 {'native_gate_speak_timer',true,'','speak timers on game time'},
 {'native_gate_speech_local',true,'native_gate_speak_timer','spoken lines only on the clients they are about: none while a joiner replays, none away from slot 1 sector'},
 -- X4 timed every spoken line by its text in the PC's own language: players with other Steam languages ended
 -- lines, and made what their ends make, at other steps. The launcher's table of the game's English counts times them all.
 {'native_gate_speech_language',true,'native_gate_speak_timer','a spoken line lasts as long on every PC whatever language each player runs: the game English text decides its length'},
 {'native_gate_speech_clock',true,'','the unpaused clock that times speech lines starts the session at one value on every client'},
 {'native_gate_fast_reads',true,'','small reads by a guarded copy (same values, faster)'},
 {'native_gate_tick_hz',30,'','30 simulation steps per second (the relay runs --tick-hz 30)'},
 {'native_gate_cpu_home',true,'','on a processor whose L3 caches differ in size (AMD X3D) this X4 runs on the cores of the largest; nothing else is changed anywhere (wall-clock only; lockstep_cpu_home.h)'},
 {'native_gate_full_speed',true,'','this X4 opts out of Windows power throttling: a host whose window is covered or minimized keeps its clocks (wall-clock only; lockstep_timer_resolution.h)'},
 {'native_gate_runtime_ids',true,'native_gate_world_identities','runtime IDs allocated alike on every client'},
 {'native_gate_runtime_ids_barrier',true,'native_gate_runtime_ids','the runtime ID word joins the digest'},
 {'native_gate_motion_digest',true,'native_gate_created_identities !native_gate_hybrid','the motion part joins the digest every step: the exact motion of every ship in a zone holding a player and of a 64-step slice of the sectors (diagnostics/motion_digest.h; Windows gate: a Linux client sets it false; not with the hybrid sectors, whose ships each owner moves alone), so a ship that parts in motion stops the game at its first step, not at the next census'},
 {'native_gate_runtime_ids_caller_rows','delta','native_gate_runtime_ids','log thinning: a RUNTIME_IDS_CALLER row only for a stack whose count moved since its last row (60% fewer bytes; census_runtime_callers.py rebuilds every table)'},
 {'native_gate_runtime_ids_local',true,'native_gate_runtime_ids native_gate_created_identities','client-local objects take local runtime IDs'},
 {'native_gate_runtime_ids_ui_elements',true,'native_gate_runtime_ids_local','a UI element attention change (part animations) takes local runtime IDs'},
 {'native_gate_runtime_ids_recycle',true,'native_gate_runtime_ids @wire3','freed shared runtime IDs come back once every playing client freed them, agreed through the ids input section (lockstep_runtime_ids.h rrc_*): sessions without a length limit (live 10 Dec, kit p5u: two clients in sync past 1.66x a 300,000 test limit); with hot join the package carries its state (RRCS)'},
 {'native_gate_render_rng_split',true,'','the render runs on its own RNG word'},
 {'native_gate_bullet_cadence','every','native_gate_bullet_rng','every bullet tested every frame (camera-independent)'},
 {'native_gate_nav_cadence','far','native_gate_nav_rng','navigation refresh cadence camera-independent'},
 {'native_gate_nav_probe_init',true,'native_gate_nav_cadence','obstacle probe deadlines fixed'},
 {'native_gate_nav_params_init',true,'native_gate_nav_cadence','parameter refresh deadlines fixed'},
 {'native_gate_nav_player',true,'native_gate_nav_cadence','the player ship in the navigation cadence'},
 {'native_gate_attention_all',true,'native_gate_attention_rng','attention high on every client where any player is'},
 {'native_gate_actor_rng_all',true,'native_gate_world_identities native_gate_agent_rng native_gate_ship_rng','every portable ship keyed'},
 -- Medium and large ships too (27 Nov, the showcase's observe battle: a corvette's turret rescheduled from the frame word, which
 -- one client had drawn once more that tick; its next target pick and a shot on one client only).
 {'native_gate_actor_rng_ml',true,'native_gate_actor_rng_all','medium and large ships keyed as well (their Move has its own entries)'},
 -- A client's own effects and combat check off the simulation's word (27 Nov: inside player 2's destroyer's keyed scope client 2
 -- spawned hull-hit effects and ran its player's combat pick alone, 1..12 draws a tick more).
 {'native_gate_present_rng',true,'','an effect draws from its call word (tick, site, owner, ordinal), the combat check from a private word, never from the simulation word'},
 {'native_gate_view_points','players','','the players ships are the view points on every client'},
 {'native_gate_character_near',9,'native_gate_character_play=sync native_gate_move_rng native_gate_view_points=players','a station person gets its character in its Moves only while its attention is 9 or more (a player within the nearby radius; the same on every client), else its body asks and gets none'},
 {'native_gate_character_near_activation',10,'native_gate_character_near','a station person is built with its character only while a player is in its interior (attention 10), else it gets it in its first Move near a player: about 1 GB less after a flight past stations (every person of every station passed was built with its character)'},
 {'native_gate_view_points_source','ship','native_gate_view_points','view points at the ships'},
 {'native_gate_view_present',true,'native_gate_view_points=players','a slot nobody is at (an open slot before its join, a player who left or was dropped) is no view point: nothing around its ship is kept at a player attention'},
 {'native_gate_view_triggers','block','native_gate_view_points','camera triggers blocked in the simulation'},
 {'native_gate_view_cameras',true,'native_gate_view_points native_gate_view_triggers','cameras of simulation cutscenes are viewers on every client: a comm call films its speaker'},
 {'native_gate_view_cameras_animated',true,'native_gate_view_cameras','an animated call camera films its speaker as a still one does (the call video was black)'},
 {'native_gate_view_ui','block','native_gate_view_points native_gate_runtime_ids_local','UI view queries blocked in the simulation'},
 {'native_gate_mass_traffic','sync','','mass traffic joined at the gate'},
 {'native_gate_region_pass','sync','','region passes joined at the gate'},
 {'native_gate_pass_stride',4,'native_gate_mass_traffic=sync','traffic and region passes every 4 ticks (30 Hz at 120 Hz)'},
 -- 4 Dec (the user's game: one temporary zone more on one client right after a sector change, the rid part apart for
 -- good; the third time of this class): a region cell's zone is the simulation's live zone at the cell centre, else the
 -- zone the region made there that is not in its sector yet, else a new one; never X4's lookup on the published view.
 {'native_gate_tempzone_record',true,'native_gate_tempzone_order=order native_gate_region_pass=sync','region cell zones decided from the simulation and a record the same on every client, not from the drawn view'},
 -- 25 Dec (players' games of 0.27.2 to 0.29.0.3, 18 of 321; the same in our busy game): a small traffic craft thrown
 -- twice as far with every change of its zone, 5e25 m in the end, saved with the game; X4 ended in a save past that.
 {'native_gate_tempzone_near',true,'native_gate_tempzone_order=order','a ship thrown out of its sector comes back over the middle: beyond 1e9 m its zone request asks there, the same on every client'},
 {'native_gate_region_pass_start',true,'native_gate_region_pass=sync','the region pass of a tick is started by the gate at its join and nowhere else: every client runs the same passes (live games had extra passes on one client)'},
 -- 'sim' (4 Dec, live: Getsu Fune's asteroids drawn for player 2 with player 1 in Mars, in sync): the region pass answers
 -- for each region store's own view point; 'view' answered for view point 1 only (3 Dec report: belts empty for players 2..N).
 {'native_gate_region_camera','sim','native_gate_view_points native_gate_region_pass=sync','region camera from the view points, the region pass for each store'},
 {'native_gate_region_fields','view','native_gate_view_points','region fields from the view points'},
 {'native_gate_field_fill','views','native_gate_region_fields','field objects from every view point'},
 {'native_gate_field_stores',true,'native_gate_region_camera=sim native_gate_field_fill=views','a region store per further player: asteroids, debris and field instances around every player'},
 -- 4 Dec: the stores' pass cost 42 ms a step with three players in three sectors with fields (a lock and a kernel call
 -- per cell and region while the gate tick waits for it); as one view cache reader it computes the same in a fraction.
 {'native_gate_region_reader',true,'native_gate_field_stores','the region pass registered once as a view cache reader (the same pass and results, without a lock and an event call per cell and region)'},
 -- field_scan (5 Dec, live on a second test PC: 3 clients far apart, 9.00, 150 ms; one client comparing every candidate
 -- with X4, one skipping, one without: in sync 9,940 ticks, 0 differences in 4.8 million candidates, the same objects and
 -- random state; the arrival's region pass took 350 ms on the skipping client against 7,059 ms without). A client's
 -- own choice: nothing of it reaches the other clients. Any difference it finds switches it off for the session (ERROR).
 {'native_gate_field_scan',true,'','the fill of a field skips the candidates certainly outside the field in bulk and hands the loop back to X4 at the next one (the same objects, order and random state; an arrival at big fields no longer holds every player for seconds)'},
 -- quiet_cells (5 Dec, live on a second test PC: 3 clients far apart, 9.00, 150 ms; check runs: X4 asked for every cell
 -- entry and each entry the gate called quiet compared before and after: 0 differences in 83.9 million entry calls a
 -- client, and X4 changed every entry the gate called active; mixed run check / skip / without: in sync 9,940 ticks, the
 -- same world; the region wait 0.46 ms a tick on the skipping client against 4.48 without; the highway scenario with a
 -- player riding gates and highways through belts, check mode on both clients: 0 differences in 67.1 million entry calls,
 -- 14,020 of them active). A client's own choice: nothing of it reaches the other
 -- clients. Any difference it finds switches it off for the session (ERROR).
 {'native_gate_quiet_cells',true,'native_gate_region_reader','the region pass asks X4 only for the cell entries it would act on; the others are answered by the gate with X4 own arithmetic (the same objects, zones, order and random state; the steady region pass no longer costs every player 4 ms a step)'},
 -- effect_views (4 Dec, live on a second test PC: 2 clients, hotfix, 150 ms, player 2 in Boron cluster 605 with player 1
 -- in Mars, then both there; in sync 7,244 ticks, the same 484 calls and 391 answered for view point 2 on both clients):
 -- an effect field's distance call answers for the nearest latched view point in the region's cluster (docs/P1_ONLY_CONTENT.md F2).
 {'native_gate_effect_views',true,'native_gate_region_camera=sim','an effect field (the Boron lightning) flashes near the nearest player in its cluster, not only near player 1'},
 {'native_gate_mass_traffic_camera','view','native_gate_view_points native_gate_mass_traffic=sync','mass traffic camera from the view points'},
 {'native_gate_effect_camera','view','native_gate_view_points','effects from the view points'},
 {'native_gate_highway_camera','view','native_gate_view_points','highways from the view points'},
 {'native_gate_highway_speed','key','native_gate_view_points native_gate_world_identities','highway speeds keyed'},
 -- A superhighway's scene (its tube, lanes and traffic) follows the player in it: slot 1 by X4's own answer, a player 2+
 -- in its own highway by this module, on every client alike (25 Nov: player 2 sat in a superhighway at 0 m/s as its traffic).
 {'native_gate_highway_players',true,'native_gate_view_points','every player in a superhighway is that highway player: its tube, its speed and its lanes'},
 {'native_gate_physics_scenes','viewpoints','native_gate_view_points','physics scenes per view point'},
 {'native_gate_view_scenes',true,'native_gate_physics_scenes','a physics scene per sector'},
 {'native_gate_view_scenes_anchor','latch','native_gate_view_scenes','anchor every managed physics scene at its shared view point and ignore local camera zone changes'},
 -- the owner's game of 14 Dec: player 2 teleported onto a station in an empty sector and fell through its floor (tele-live-1).
 {'native_gate_camera_context','view','native_gate_view_points','camera context from the view points'},
 {'native_gate_shape_refresh','view','native_gate_view_points','shape refresh from the view points'},
 {'native_gate_mining_camera','view','native_gate_view_points','mining from the view points'},
 {'native_gate_xs_camera','view','native_gate_view_points','XS ships from the view points'},
 {'native_gate_traffic_views','view','native_gate_view_points','traffic views from the view points'},
 {'native_gate_traffic_keep',true,'native_gate_traffic_views=view','a real mass traffic ship stays while it is near any player of its sector, not only player 1: two players in one sector no longer make and remove the traffic of the others every step'},
 {'native_gate_sound_rng','split','native_gate_view_points','sounds on their own RNG word'},
 {'native_gate_viewpoint_policy','sector','native_gate_mass_traffic_camera','view point stand-ins per sector'},
 {'native_gate_viewpoint_standins',8,'native_gate_viewpoint_policy','eight covered sectors (one per player)'},
 {'native_gate_nav_octree','agreed','native_gate_world_identities @wire3','navigation octrees shown when every client built them'},
 {'native_gate_nav_octree_snapshot',true,'native_gate_nav_octree','octrees built from the requesting join'},
 {'native_gate_status_stride',60,'','log thinning: every tick sampled and hashed, rows written every 60 ticks and before any stop'},
 {'native_gate_status_phase',true,'native_gate_status_stride','status rows on their own ticks: the statuses every 60 ticks at 20 past, the 300-tick tables at 50 past, neither on a census tick'},
 {'native_gate_trace_stride',60,'','trace rows every 60 ticks instead of every tick'},
 {'native_gate_crash_note',true,'','fail loudly: an unhandled exception leaves a CRASH line (x4lan-crash.txt)'},
 {'native_gate_step_watch',2000,'native_gate_crash_note','fail loudly: X4 holding the main thread 2 s or longer leaves STEP_HANG lines (both stacks, memory, I/O, CPU, UTC) in x4lan-crash.txt'},
 {'native_gate_picture_limit',200,'','a step waits this many ms at most for the desktop to give an image back, then steps go on without a picture until images flow again (presentation/render/picture_wait.h; false: X4 waits without end)'},
 {'native_gate_framegen_left',true,'','AMD frame generation (FSR 3) rests while the window is minimized, or left in full screen: X4 alone draws nothing there (presentation/render/framegen_left.h; false: it goes on, as before)'},
 {'native_gate_held_sound',true,'','quiet while the world stands (a friend joins, a Resync, a save on its way): X4 mutes in its own pause only (presentation/ui/held_sound.h; false: engines and alarms go on, as before)'},
 {'native_gate_call_open',true,'','a video call keeps its noise until this PC has drawn and loaded the caller, as in X4 (presentation/ui/call_open.h; false: the window opens empty, then a head without its body)'},
 {'native_gate_lookahead',1,'@wire3','protocol 4: a permit window of 1 tick (render frames, own-ship prediction and wire crypto need a fixed window)'},
 {'native_gate_tick_dynamic','20:120','native_gate_tick_hz native_gate_lookahead !native_gate_peer_window !native_gate_wire_crypto','the step rate is the highest the slowest client holds with room for extra frames, within 20..120 (from native_gate_tick_hz): the relay decides from every client load and every client switches dt at the same step (lockstep_tick_rate.h; Windows gate, off in mixed sessions)'},
 {'native_gate_lookahead_max',4,'native_gate_lookahead=adaptive','adaptive input delay (protocol 5): on only when the session sets native_gate_lookahead=adaptive (relay --adaptive)'},
 {'native_gate_adaptive_forward','@configured','native_gate_lookahead=adaptive','relay forwarding (protocol 5 extension 2): the input lag covers the slowest pair of players, not each round trip; on when the launcher sets it with the relay --adaptive-forward (X4LS_ADAPTIVE_FORWARD)'},
 {'native_gate_p2p','@configured','native_gate_adaptive_forward','peer-to-peer input paths (protocol 5 extension 3): each proposal also goes direct to every other player and the delay covers the best path of each pair; on when the launcher sets it with the relay --adaptive-p2p (X4LS_P2P=1)'},
 {'native_gate_wire_crypto','@credential','@wire3 @fixed','encrypted and signed relay path: on when the session has a credential (x4c1:...) and the relay --wire-crypto'},
 {'native_gate_peer_window','@configured','@wire3 @fixed !native_gate_wire_crypto','direct player links: on only when configured on every PC and the relay (--peer-window m); players see each other addresses'},
 {'native_gate_peer_rendezvous_port','@configured','native_gate_peer_window','NAT traversal for the peer links: on only when configured (relay --rendezvous-port)'},
 {'native_gate_player_identity',true,'@plan native_gate_world_identities native_gate_hash=battle native_gate_snapshot_sha','slot factions, ship ownership and starts from the identity plan'},
 {'native_gate_pilot_slots','@plan_ships','native_gate_player_identity','one slot ship per player, from the identity plan'},
 {'native_gate_slot_ship_stay_docked',true,'native_gate_player_identity','own companies: a player ship with its NPC pilot stays docked when its player gets up, as player 1 ship (its Wait order stays docked as for a player-owned ship; count: staydocked= in PLAYER_IDENTITY_APPLIED)'},
 {'native_gate_pilot_inputs',true,'native_gate_pilot_slots @wire3 native_gate_serial_pathing native_gate_world_identities','lockstep piloting'},
 {'native_gate_pilot_source','wire','native_gate_pilot_inputs','each client captures its own slot and proposes it on the wire'},
 {'native_gate_pilot_delay',3,'native_gate_pilot_inputs @fixed','pilot records apply 3 ticks after capture (lookahead + 2)'},
 {'native_gate_pilot_window','@plan_window','native_gate_pilot_inputs','controls from the tick after the identity setup to tick 72000 (40 minutes)'},
 {'native_gate_pilot_suppress_local',true,'native_gate_pilot_inputs','local controls parked: input only through the records'},
 {'native_gate_pilot_stock',true,'native_gate_pilot_inputs native_gate_pilot_suppress_local native_gate_pilot_source=wire','every slot flies through X4s own player control path'},
 {'native_gate_pilot_stock_slots','all','native_gate_pilot_stock','every slot is a stock slot'},
 {'native_gate_pilot_keys_closed','none','native_gate_pilot_stock','keys that stay refused, by X4s action ids in hex with commas (a key without a proof game: 0x133 flares, 0x149 drones, 0x159 satellite, 0x15a beacon, 0x15b probe, 0x15c mine, 0x15d laser tower, 0x15e 0x15f 0x160 the last item again, 0x81 comm, 0x157 0x158 wing, 0x13f guidance)'},
 {'native_gate_pilot_capture_source','@plan_stock','native_gate_pilot_stock','every client captures its own slot (stock)'},
 {'native_gate_pilot_device','@plan_nodevice','native_gate_pilot_stock','stock capture: no device sampler'},
 {'native_gate_pilot_present',true,'native_gate_pilot_stock native_gate_pilot_stock_slots native_gate_render_rng_split','client k presents slot k (camera, HUD, UI)'},
 {'native_gate_pilot_present_sound',true,'native_gate_pilot_present','a player 2+ hears the world around its own ship: X4 sound update runs as that player (guns, engines and travel drive were parked 173 km away)'},
 {'native_gate_sound_source',true,'native_gate_pilot_present','a sound or voice line of a player 2+ own player (the first line of a call, its ship computer, the UI feedback sounds) is heard on that player screen'},
 {'native_gate_sound_play_scope',true,'native_gate_pilot_present_sound','a player 2+ hears the shots of its own guns and every other short sound around its ship: a sound started by the simulation plays first where that player is (it was stopped at once as out of range)'},
 {'native_gate_ship_sound_context',true,'native_gate_pilot_present','the ship a player 2+ is in has its own cockpit sounds on that player screen, after boarding, sitting down, getting up and every ship change'},
 {'native_gate_ship_sound_open',true,'native_gate_pilot_present','the ship a player 2+ sits in is open to its pilot: the guns, engines and explosions outside it are not muffled by its hull, as for player 1 (on every client)'},
 {'native_gate_pilot_ship_state',true,'native_gate_pilot_inputs','slot ships state in the receipt'},
 {'native_gate_pilot_block_orders',true,'native_gate_pilot_inputs','stock menus that would act on one client are blocked; the UI replay reopens what it shares'},
 {'native_gate_pilot_fire','record','native_gate_pilot_inputs native_gate_actor_rng_all native_gate_world_identities native_gate_bullet_cadence=every','slot ships fire from the record trigger (record)'},
 {'native_gate_pilot_aim',true,'native_gate_pilot_fire=record native_gate_pilot_stock','each player guns follow that player cursor (manual aim), with the target speed in the gimbal turn'},
 {'native_gate_pilot_aim_assist',true,'native_gate_pilot_aim','each player guns lock onto that player target as in X4 (aim assist: crosshair near the target, or no mouse steering)'},
 {'native_gate_pilot_aim_source',true,'native_gate_pilot_aim','each player guns follow that player cursor only after a mouse fire, as in X4: a stick, pad or key fire aims straight ahead with the aim assist again (player report 17 Dec, 0.27)'},
 {'native_gate_pilot_aim_own_options',true,'native_gate_pilot_aim','each player keeps its own aim assist and shoot at the cursor options: not held at the session values, not in the per-step check; X4 player aim reads the record bits (owner 17 Dec)'},
 {'native_gate_pilot_aim_present',true,'native_gate_pilot_aim','each player sees its own guns, their aim dots and the aim assist icon follow its cursor at once (the shots keep the replayed aim)'},
 {'native_gate_hit_claims','victim','native_gate_pilot_inputs native_gate_world_identities native_gate_pilot_source=wire native_gate_bullet_cadence=every','player-versus-player hits decided by the victim slot'},
 {'native_gate_pilot_death',true,'native_gate_pilot_stock','a slot ship death does not end the session'},
 {'native_gate_pilot_respawn',300,'native_gate_pilot_death','a new slot ship after 300 ticks'},
 {'native_gate_pilot_death_suit',true,'native_gate_pilot_death native_gate_pilot_present native_gate_pilot_ship_state','a dead slot 2..N waits in its own spacesuit'},
 {'native_gate_pilot_death_suit_hatch',true,'native_gate_pilot_death_suit','a player 2..N leaving its ship in the spacesuit goes out as player 1 does: the ship suit hatch opens with its door and the push is kept'},
{'native_gate_pilot_death_stay',true,'native_gate_pilot_death_suit','a player whose ship is destroyed lives on in its spacesuit where it died, in that sector, as player 1 after X4 ejects it: no new ship at the start of the session (the teleport across the map)'},
 {'native_gate_pilot_scan_own_view',true,'native_gate_pilot_death','every player scans a signal leak through deterministic fixed optics and a fixed 1024x1024 scan viewport instead of this PC camera and local viewport dimensions'},
 {'native_gate_ui_replay','@families','native_gate_pilot_stock_slots=all native_gate_pilot_present native_gate_runtime_ids native_gate_world_identities','stock UI actions as events of the slot: every family'},
 {'native_gate_pilot_fire_both',true,'native_gate_pilot_fire=record native_gate_ui_replay','both triggers fire as in X4: guns in the active secondary group by the secondary trigger, launchers in either group by theirs, a missile that is not guided without a target'},
 {'native_gate_ui_guard','all','native_gate_ui_replay','every other world-changing stock UI entry refused, with an info line'},
 {'native_gate_ui_guard_wait',true,'native_gate_ui_guard','an order, a trade or a build a mod gives while the world still loads is refused: it was done on that PC alone, and the players were out of step from step 1 on'},
 -- The 0.26.3 playtest (7 Dec): the menus were slow to answer, a ware chosen in a popup showed late. Display only, own clicks.
 {'native_gate_ui_menu_catchup',true,'native_gate_ui_replay','a player sees a menu click at once: the chosen ware of an order shows at the click, and the open map, its ship pages and the dock menu are drawn again the moment that player own call has run (the input delay), not at the next click'},
 -- A menu's preview object (encyclopedia, player information, configuration maps) drew an object code on one client
 -- only: the codes seed the job quota draw, and that client's job engine built one ship more (9 Dec).
 -- A built module's element slots (turrets, shields) drew from the calling thread's word: an NPC station finished a module
 -- with 2 of 8 turrets in other slots on one PC (13 Dec, a live game split in a census of that module's elements only).
 {'native_gate_slot_walk',true,'native_gate_world_identities','element slots of a built module drawn keyed'},
 {'native_gate_ui_codes',true,'native_gate_ui_replay','the objects a menu shows on one client only (a preview ship) no longer change the codes of later ships, so every client builds the same job ships'},
 -- A slot 2+ ship's travel drive tells its player as X4's own does (its start, stop and disrupt run in the slot's scope):
 -- 25 Nov, player 2's activity read none while its autopilot travelled and it left a superhighway at 2.2 km/s.
 {'native_gate_pilot_travel',true,'native_gate_pilot_slots native_gate_ui_replay','the travel drive of every player tells that player: the travel mode, its notices, its end at a superhighway or a hit'},
 -- X4's own fault, live 6 Dec (plain X4 too): after an autopilot stopped by its key and some flight by hand, the next
 -- autopilot start took the old one's speed (3,646 m/s to 0 in one step).
 {'native_gate_autopilot_handover',true,'native_gate_pilot_travel','an autopilot engaged again after flying by hand keeps the speed of the ship'},
 {'native_gate_ship_bodies',true,'native_gate_view_points','a ship within 250 km of any player has its physics bodies, as near player 1: a player far from player 1 in one sector collides and passes accelerators and gates by hand'},
 {'native_gate_gate_sweep',true,'native_gate_view_points','a ship that passes a gate or an accelerator between two steps (travel mode) goes through it, as at the frame rate of the game alone'},
 -- X4 stores a docked ship to clear its pad, never one its player is aboard, and asks that of player 1 only: 6 Dec, player 2's
 -- ship went into a station's storage with player 2 in the pilot's seat (determinism/flight/dock_store.h).
 {'native_gate_dock_store',true,'native_gate_pilot_slots','a docked ship with any player aboard stays on its landing pad, as with player 1 aboard'},
 -- The turrets of a slot 2+ ship in "attack my current target" take that slot's target (X4's turret update asks X4's own
 -- player's): 25 Nov, player 2's turrets fired at player 1's target in that mode.
 {'native_gate_turret_assist',true,'native_gate_pilot_slots native_gate_ui_replay','the turrets of every player ship in attack my current target fire at that player target'},
 -- No turret weapon-mode update before the first admitted step (a turret's next update time is not saved; the Moves before
 -- the first step drew it per client): 5 Dec, a busy save's escort parted from tick 32 on (determinism/random/turret_boot.h).
 {'native_gate_turret_boot',true,'','turrets update their weapon mode only in lockstep steps, so their next update times are the same on every client'},
 -- The HUD weapon panel shows the weapons of the active groups as selected for every player (X4 asks the weapon's shoot
 -- controller, and the lease's is none of X4's player classes): 25 Nov, player 2's selected weapons and their bars grey.
 {'native_gate_hud_weapons',true,'native_gate_pilot_fire','the HUD weapon panel of every player shows the weapons of its active groups as selected, in the stock colours'},
 -- The suit's bomb launcher throws and detonates for every player, X4's own included (5 Dec, the video check's empbomb: in a
 -- session X4's trigger bytes stay 0 and the record's trigger reached only the leased guns, so nobody threw a limpet bomb).
 {'native_gate_pilot_bomb',true,'native_gate_pilot_fire','every player throws and detonates the bombs of its suit bomb launcher by its own trigger and camera pick'},
 -- An animation sequence goes on at the time its stages ended, not at the time somebody first looked again (26 Nov, the showcase's
 -- observe battle: a destroyer turret's deploy ran on two timelines, drawn on one client only; its target pick split the clients).
 -- 'events' (30 Nov, issue 109, the crisis cut of crisis6t: split 3,416): a unit whose state machine takes events and whose
 -- owner is a weapon (a turret, a gun, a launcher) does not go on in what a client draws either, even when nobody waits on it:
 -- a client that drew a capital's turrets put them in a state that takes the stance event, the other did not, and they got
 -- ready 107 ticks apart. Doors, bays and production modules go on as before (rooms: 27-37 holds a tick, not ~120).
 {'native_gate_anim_clock','events','','animated parts (turrets, doors, fences) on one clock: a sequence goes on when its stages ended, drawn or not; a weapon unit steps only in the simulation'},
 -- The render pass inside a client's presentation scope (GameRender::Move of slot k) is what that client draws too (crisis cut:
 -- the guns' step at 2,030 ran there).
 {'native_gate_anim_clock_present',true,'native_gate_anim_clock','the anim clock counts the render pass inside a presentation scope as drawn'},
 -- The first desync explains itself (7 Dec playtest: two splits were on one PC only, no replay brings them back): every PC
 -- writes the digest parts of its last 600 steps, the station people's body-clock answers of the last 150 and its frame
 -- rate and focus when it hears of the first differing step (tools/dev/desync_explain.py reads two PCs' logs).
 {'native_gate_desync_record',true,'native_gate_body_clock','at the first desync every PC writes its digest parts of the last 600 steps, the station people body-clock answers of the last 150 steps and its frame rate and focus'},
 {'native_gate_anim_clock_rest',true,'native_gate_anim_clock','the anim clock answers a sequence at rest at once, on every client alike'},
 -- Every player's cover (disguise) and ship stance: the cover and stance keys and the docked menu's cover and stance for
 -- every slot, client k's menus and HUD read its own player's cover (25 Nov: nobody could put a cover on in a session).
 {'native_gate_cover_slots',true,'native_gate_pilot_slots native_gate_pilot_present native_gate_ui_replay','every player puts on and takes off a cover (disguise) and switches a ship stance as player 1 does: keys, docked menu, notices and HUD'},
 {'native_gate_pilot_foot',true,'native_gate_pilot_stock native_gate_ui_replay native_gate_ui_guard','slot 1 gets up and walks on every client'},
 {'native_gate_nav_mesh','async','native_gate_pilot_foot native_gate_world_identities','interior nav helpers built off the tick and published at an agreed later join (stop 186): with on foot, the wharf patrol split without the agreed join (footlook5); a busy wharf spent 15% of its wall time in builds inside ticks with the builds there (sync)'},
 -- A build's gather reads simulation poses on the join's thread, never a client's published view caches (27 Nov, showcase crisis1:
 -- player 2's frigate rebuilt from other part poses on each client, snap= apart at 8,447).
 {'native_gate_nav_mesh_pose','sim','native_gate_nav_mesh=async','interior nav helpers built from the simulation poses (the live parent chain, the parts sampled at the join), the same on every client'},
 -- A build is released when every client built it, not at the model's T + K (29 Nov, laptop rk9 flight: 11 builds of 0.4-0.9 s
 -- against K of 8-10 ticks held the join 68-350 ms each, about two freezes a minute; the meshes' asset loads are no term of the model).
 {'native_gate_nav_mesh_release','agreed','native_gate_nav_mesh=async @wire3','interior nav helpers published at the first join every client has built them: no join waits for a late build'},
 {'native_gate_pilot_foot_bodies',true,'native_gate_pilot_foot native_gate_pilot_stock_slots','slots 2..N in their seats rooms'},
 {'native_gate_pilot_foot_slots',true,'native_gate_pilot_foot native_gate_pilot_stock_slots','slots 2..N get up and walk'},
 -- X4 moves its own player's pilot chair at the seat and the stand-up (TriggerAnimationEvents to the ship): players 2..N sat
 -- in a chair that never activated, so their get-up played nothing (24 Nov report: the get-up looked like a jump out of the seat).
 {'native_gate_pilot_chair',true,'native_gate_pilot_foot_slots','the pilot chair of players 2+ moves when they sit down and get up, as player 1 chair does (on every client)'},
 -- X4 sends a ship's NPC pilot away from the seat its own player takes and back at the stand-up (MD's npc state machine):
 -- player 2 given a crewed destroyer flew it from inside the seated NPC (showcase take crisis0, 27 Nov).
 {'native_gate_pilot_helm',true,'native_gate_pilot_foot_slots','the NPC pilot leaves the seat a player 2+ takes and returns when they get up, as for player 1 (on every client)'},
 -- X4 stands its own player up from the seat its camera holds (the seat's UI anchor); players 2..N stood up from the
 -- canonical camera's place, on an L bridge the floor near the room's origin (27 Nov).
 {'native_gate_pfslot_seed',true,'native_gate_pilot_foot_slots','a player 2+ who gets up starts from their own seat, as player 1 does (on every client)'},
 -- STOPGAP (27 Nov): a second stand-up of player 2+ on a bridge started 4.4 m ahead of the seat and fell to the hull (the
 -- seated first-person pose X4 glides to identity for its own player was left from the first stand-up).
 {'native_gate_pfslot_settle',true,'native_gate_pilot_foot_slots','STOPGAP: a player 2+ who gets up a second time on a bridge starts at the seat, as player 1 does, and does not fall through the floor (on every client)'},
 -- X4 makes its own player stand up when the ship under them changes hands (boarded, 25 Dec); players 2+ stayed seated in it
 -- and went over to the new owner themselves.
 {'native_gate_pfslot_owner',true,'native_gate_pilot_foot_slots','a player 2+ whose ship is taken over gets out of its seat, as player 1 does, and stays with their own company (on every client)'},
 {'native_gate_pilot_teleport',true,'native_gate_pilot_foot_slots native_gate_pilot_foot_bodies','a player 2+ who gets up where nobody may stand (a fighter docked inside a carrier) is put at the ship bridge transporter as player 1 is, in that player own scope on every client, the fade on its own screen only; X4 connecting such a player stops safely (222)'},
 {'native_gate_teleport_room_entry',true,'native_gate_pilot_teleport','run the game teleport handler for walking players in slots 2 and up, then refresh interiors and evaluate room attention with the arriving player'},
 {'native_gate_player_settings_per_slot',true,'native_gate_ui_replay~faction','each slot its own faction settings'},
 {'native_gate_missions_per_player',true,'native_gate_ui_replay~events native_gate_ui_replay~missions native_gate_script_rng native_gate_pilot_stock_slots','a mission slot k accepts runs as slot k player on every client (personal missions, first form)'},
 {'native_gate_own_ties',true,'native_gate_missions_per_player','behind a load, a Resync and a late join every waiting script step of players 2+ is tied anew to its own player: a mission taken before still counts what that player does (X4 ties them all to player 1 at a load)'},
 {'native_gate_missions_per_player_offers',true,'native_gate_missions_per_player','generic mission offers around every player, not only player 1'},
 {'native_gate_help_per_player',true,'native_gate_missions_per_player','X4 help hints of a cue nobody owns (near a wharf, a build storage: about player 1) on player 1s client only, not on every client'},
 {'native_gate_research_per_faction',true,'native_gate_missions_per_player','research and blueprints belong to a faction: shared in coop, each player faction its own in factions mode (a production module tells and credits its owner)'},
 {'native_gate_transfer',true,'native_gate_missions_per_player','own companies: a player gives another player credits (Multiplayer session page) or a ship of its company (the map: Give to); checked again and applied at one step on every client (native_gate_transfer.lua); nothing in coop'},
 {'native_gate_mod_options',true,'native_gate_ui_replay~events native_gate_ui_guard','the options of ordinary mods: what a mod hands to the scripts from its saved table is one table for the whole game, the one in the save or the host one, and a mod speaks to the scripts from the game first step on; nothing without such a mod (native_gate_mod_saved, the list of the launcher)'},
 {'native_gate_mod_answers',true,'native_gate_mod_options native_gate_ui_replay~events','one answer to one question of a mod: its scripts run on every PC and ask the Lua of every PC, one PC answers (the asked player, else the host), and what a mod writes into a notebook is an order at one step; nothing without a mod that has Lua'},
 {'native_gate_transfer_stations',true,'native_gate_transfer','own companies: a player gives another player a station of its company (the map: Give to), with its manager, workforce, wares and the ships under its command; never a headquarters, a mission station or one being built'},
 {'native_gate_research_known',true,'native_gate_research_per_faction','a research unhidden by a script of slot k (a Timelines reward such as the Odachi) shows in the research menu of the company of slot k: the researchables list goes with the library (proven live 15 Dec)'},
 {'native_gate_diplomacy_company',true,'native_gate_research_per_faction','influence and diplomacy agents belong to a company as its research does: what any player of a shared company earns or hires is on the one embassy page, with own companies each page shows its own'},
 {'native_gate_userdata_view',true,'','the profile userdata is one table of the session: it starts empty on every client (each client keeps its own keys for its menus), MD writes it alike everywhere, a menu write stays on its client, a joiner gets the session table (Windows gate)'},
 {'native_gate_timelines',true,'native_gate_missions_per_player native_gate_ui_replay~events','every player gets the main-game Timelines rewards its own profile earned (its launcher reads its own userdata): its own abandoned ships, their paint mods, research and blueprints, the Khaak cache; the sectors open when any player has them (our own MD, notifications on the owner client only)'},
 {'native_gate_pilot_present_walk_hud',true,'native_gate_pilot_present native_gate_pilot_foot_slots','no cockpit HUD and no radar on a player 2+ own screen while that player walks'},
 -- X4's player keeps slot 1's seated camera chain on client k; walking, X4's GetOffset applied it in the scope and put the
 -- camera in front of the walking HUD (24 Nov report: the UI on foot after a get-up was wrong, twice its size).
 {'native_gate_pilot_present_walk_camera',true,'native_gate_pilot_present native_gate_pilot_foot_slots','the HUD and the menus of a player 2+ on foot at their own size: that player camera sits on its eye as after X4 own stand-up'},
 -- The camera chain's head link (X4's CockpitHead controller: the travel push, its easing when a menu opens) moved the
 -- world-space UI of a seated player 2+ toward the eye, which rests at the seat (24 Nov: the map drawn too large after a
 -- sector change, the UI gliding on M and on a mission click).
 {'native_gate_pilot_present_seat_camera',true,'native_gate_pilot_present','the map, the menus and the HUD of a seated player 2+ at their own size in travel and while a menu opens: no head movement on that player UI'},
 -- X4's HUD lists the objects of ONE zone and its neighbours, the zone of the UI's player (X4's own, slot 1's on every
 -- client): player 2 in another zone had no box and no target on the ships around it (rk9, 24 Nov, a continued game).
 {'native_gate_pilot_present_hud_zone',true,'native_gate_pilot_present','the HUD of a player 2+ marks and targets the ships around that player: its target elements come from that player zone, not player 1 zone'},
 -- X4 gives its own player's cockpit the gate effect (a flash and a rumble) when its ship passes a gate or an accelerator:
 -- the test reads X4's player, slot 1's on every client, so a player 2+ passed every gate without it (25 Nov).
 {'native_gate_pilot_present_transit',true,'native_gate_pilot_present','a player 2+ passing a jump gate or an accelerator gets the cockpit gate effect on its own screen, as player 1 does'},
 {'native_gate_pilot_slots_post',true,'native_gate_pilot_stock_slots','a player 2+ own ship answers that player as its pilot while the game runs as that player (the autopilot check)'},
 {'native_gate_pilot_seat_vector',true,'native_gate_pilot_stock_slots','a player 2+ who sits down again at the controls of its ship is its pilot again, as player 1 is (the autopilot after a stand-up)'},
 {'native_gate_pilot_seat_settle',true,'native_gate_pilot_stock_slots','a player 2+ ship is taken over at the session start from the same state on every PC (its navigation state settled, its pose read live and not from what this PC last drew), so a parked ship does not move on its own player PC only'},
 {'native_gate_pilot_slots_room_attention',true,'native_gate_pilot_stock_slots','a player 2+ room in its own ship (or where it walks) is at the attention the game gives its own player room, so that player ship computer runs its autopilot through every zone change as player 1 does (it ended unheard when the cockpit dipped below visible for one tick: the autopilot stayed on and missed its arrival)'},
 {'native_gate_room_attention_player1',true,'native_gate_pilot_slots_room_attention','player 1 room (where it sits or stands, also after a transporter ride) is at the attention the game gives its own player room, so the people in it can be aimed at and talked to (they could not: playtest row 74)'},
 {'native_gate_pilot_slots_player_attention',true,'native_gate_pilot_stock_slots','a player 2+ who sits in its ship (also after a continue on foot) is at the attention the game gives its own player there, and so is its ship computer, so its autopilot flies (it said engaged and the ship never moved)'},
 {'native_gate_missions_per_player_ai_frames',true,'native_gate_missions_per_player','the autopilot and other scripts of a player 2+ own ship computer, and the turret and repair scripts of the ship that player flies, run as that player'},
 {'native_gate_company_ai_frames',true,'native_gate_missions_per_player_ai_frames','own companies: the scripts of a player 2+ company ships and stations (blacklists, fight rules, restock, the player trader, a mod behaviour) run as that player: X4 asks there whether the ship is the player own, and until now only player 1 ships were'},
 {'native_gate_notices_per_player',true,'native_gate_missions_per_player','the game notices about a player ship (docking, Successfully docked, the station welcome, the bridge lines) are said and shown for that player on its own screen (player 1 docking was heard on both screens, player 2 docking on none)'},
 {'native_gate_mission_waypoint',true,'native_gate_missions_per_player','in a script frame player.activemissionwaypoint is the waypoint of the simulation active mission of that player, the same on every client, not the record of a plotted course of one client (the gate line of the autopilot navigator parted a live game at 5314, 3 Dec; Windows gate, off in mixed sessions)'},
 {'native_gate_offer_discovery',true,'native_gate_missions_per_player','mission offers are discovered in lockstep by every player (in its own space and radius, each second): the same on every client, not only on the client whose menu listed them (event_player_discovered_mission_offer, the trigger audit of 4 Dec)'},
 {'native_gate_md_media',true,'native_gate_pilot_stock_slots','a mission call on the target monitor starts in the simulation at one tick on every client and shows on its owner client only'},
 {'native_gate_offer_monitor',true,'native_gate_md_media','a click on a mission offer on the target monitor opens that offer conversation and briefing for the player who clicked, on every client at one tick (it did nothing for every player: the click was refused)'},
 {'native_gate_speech_line_picture',true,'native_gate_md_media native_gate_speech_local','each player own newest call picture is the one on the line for its requests to speak: another player call does not put its lines into the comm delay (Windows gate)'},
 {'native_gate_md_fullscreen',true,'native_gate_md_media','a mission full-screen cutscene (a story scene camera shot) shows, with the hidden HUD and its input context, on its owner screen only; the other players keep their own view, HUD and controls'},
 {'native_gate_scene_bar',true,'native_gate_ui_replay','X4 top bar (docked: Ship Interactions) opens again on this player own screen half a second after a full-screen scene of theirs (a live stream, the cinematic camera), with no menu open; false: after a stream it stays away until another menu closes'},
 {'native_gate_conversation_slots',true,'native_gate_missions_per_player native_gate_ui_replay~conversation','a conversation belongs to the player who started it: players 2..N talk, answer and hire as player 1 does (one conversation in the world at a time)'},
 {'native_gate_player_groups',true,'native_gate_pilot_stock_slots','the stock scripts lists of the player ship, container and controlled object hold every player (scans, docking and damage notices, cover count for all)'},
 {'native_gate_guilds_per_player',true,'native_gate_missions_per_player native_gate_player_groups','the war guilds, the trade guilds and the pirates pact offer their missions to every player: own offers, one own running mission and an own pause of five minutes behind a cancelled one (X4 keeps one of each for its one player)'},
 {'native_gate_waits_end',true,'native_gate_player_groups','as a player sits down in a ship every wait its captain made for a player who got up ends, wherever it stands in the list of orders (row 603)'},
 {'native_gate_scan_long',true,'native_gate_pilot_stock_slots','the long-range scan for every player: the mode for players 2+, the charge on the secondary trigger, the send at its release'},
 {'native_gate_scan_mode',true,'native_gate_pilot_stock_slots','the scan mode for every player: its key is shared, players 2+ get the mode on their own player'},
 {'native_gate_scan_mode_hud',true,'native_gate_scan_mode','each player sees its own ship scan and no other: the HUD scan bar with its done and aborted sounds for players 2+, never another player scan on it'},
 {'native_gate_seta','all','native_gate_pilot_stock_slots','SETA by vote, the session rule the host picks (all players, a majority, the host alone; false: off): each player votes with its own SETA key and the game runs at 6x for everybody when the rule is met; any cancel ends every vote (docs/SETA.md; Windows gate, off in mixed sessions)'},
 {'native_gate_area_jobs',true,'native_gate_pilot_stock_slots','a sector resource area job runs at the tick of its request on every client (its finish on a job thread decided the tick before)'},
 {'native_gate_area_jobs_defer',true,'native_gate_area_jobs','the resource area job runs on X4 job thread beside the simulation and its result is posted 600 ticks after the request on every client, or behind the step of a save: no step waits for it (46-590 ms steps before, 6 Dec; 0.5 to 2.8 s now and then until 30 Dec, at 30 ticks; Windows gate, off in mixed sessions)'},
 {'native_gate_zone_pending',true,'native_gate_pilot_stock_slots','the frame work on physics bodies that wait runs in every frame on every client: X4 skipped it when a lock was busy, and two clients built the same bodies a tick apart (Windows and Linux gates; soaked 108,116 ticks in sync)'},
 {'native_gate_shield_settle',true,'native_gate_world_hash_shields native_gate_pilot_stock_slots','a recharged shield is written down as full by the step alone, never by the menu or HUD of the PC that looks at it: what a changed generator makes of it is alike on every PC'},
 {'native_gate_write_back_order',true,'native_gate_world_identities','behind the physics step the pushed bodies are written back first, by their portable names, and those that only follow their object last: a rock pushed beside a ship stands alike for its steering on every PC, also for a player who came in later'},
 {'native_gate_anim_listeners',true,'native_gate_pilot_stock_slots native_gate_view_points','an animation event its listeners wait for is posted by the simulation only: a client that draws a station no longer rebuilds its walk mesh alone'},
 {'native_gate_undock_screen',true,'native_gate_pilot_stock_slots','an undock closes the dock menu and brings the HUD top menu back on the undocking player screen only (one player undock closed the other player dock menu; player 2 got no top menu after its own)'},
 {'native_gate_faction_present',true,'native_gate_pilot_stock_slots native_gate_pilot_present','factions mode: a player with a faction of its own sees that faction as the player faction in its own menus and HUD (its own stations and ships under Property Owned, not those of player 1)'},
 {'native_gate_faction_discover',true,'native_gate_faction_present','own companies: the faction of a player 2+ discovers the sector its ship enters, as that of player 1 does (the sector name on the HUD and the map, the known path of the autopilot)'},
 {'native_gate_faction_ui_owner',true,'native_gate_faction_present','own companies: the relation word and colour a player 2+ sees for a faction (its diplomacy screen, the relation status of objects) are its own company ones, not those of player 1 (presentation only)'},
 {'native_gate_company_accounts',true,'native_gate_faction_present','own companies: a ship that becomes a player 2+ company drops its NPC account and its income goes to that company, as for player 1 (a sale paid player 2 nothing, 30 Nov)'},
 {'native_gate_price_owner',true,'native_gate_company_accounts','own companies: a discount or commission given to a player 2+ counts for that player own company (its trades pay its own price, its own trade menu shows it), not for player 1 (a reward discount gave player 2 nothing, 18 Dec)'},
 {'native_gate_player_colours',true,'native_gate_player_groups native_gate_ui_replay','every other player in its own colour (the players colours, the chat names too: colours the game does not use) on every player screen: the HUD target brackets, the radar and map icons and the map lists of its ship and its figure on foot, its fleet in a lighter tint; each player own ship as the game draws it (presentation only)'},
 {'native_gate_hud_boxes',true,'native_gate_player_colours','the HUD boxes around ships placed again in every drawn frame (between the steps too), on the drawn ships (presentation only)'},
 {'native_gate_escort_present',true,'native_gate_player_groups native_gate_ui_replay','a ship that protects a player own ship (a story wingman: the Terran cadet wingmate) shows in the player colour, as an ally, on that player screen only: HUD target, target monitor, map icon and list, radar (presentation only; its owner and relations stay the game ones)'},
 {'native_gate_swarm_seed',true,'native_gate_pilot_stock_slots','swarm missiles keep the same formation on every client (X4 seeds the offsets of a swarm with a memory address, so each client flew its missiles elsewhere)'},
 {'native_gate_shared_listeners',true,'native_gate_pilot_stock_slots','a script no player owns (world plots, story activators, statistics) hears the events of every player, each inside that player scope'},
 {'native_gate_shared_chains',true,'native_gate_shared_listeners native_gate_missions_per_player','what an event of player 2+ starts in a script no player owns is that player (its later steps: a LIB_Generic handler default object, a poll of player.sector): not player 1 (the trigger audit of 4 Dec, gap B)'},
 {'native_gate_shared_groups',true,'native_gate_missions_per_player','an event about a player 2+ ship (docked, attacked, killed) reaches the scripts no player owns as that player (not player 1)'},
 {'native_gate_mod_events',true,'native_gate_missions_per_player','what a mod runs in the background hears an event about a ship or station of a player 2+ company, and what happens in a player 2+ own frame, as that player (not player 1): its orders, notices, payments; nothing without a mod (native_gate_mod_scripts, the list of the launcher)'},
 {'native_gate_conversation_ends',true,'native_gate_conversation_slots','the end of a player 2+ conversation reaches the scripts no player owns as that player (not player 1)'},
 {'native_gate_shared_kinds',true,'native_gate_shared_listeners','a signal, an inventory change or a relation change of player 2+ reaches the scripts no player owns, and their event.object is that player'},
 {'native_gate_faction_notices',true,'native_gate_shared_listeners','a company notice about the ship of player 2+ (a trade, a kill, a collection) or, in factions mode, about its own company goes to that player'},
 {'native_gate_computer_forward',true,'native_gate_shared_listeners native_gate_notices_per_player','a player 2+ ship computer says Autopilot engaged and disengaged to that player (its signals reached no script)'},
 {'native_gate_ui_plan_events',true,'native_gate_ui_replay','a module put into or taken out of a station plan reaches the scripts (the HQ and station building tutorials) on every client at the same tick: it made a cue instance on the editing client alone'},
 {'native_gate_ui_bulk_orders',true,'native_gate_ui_replay','an order given to many selected ships at once (assign to a station or commander, remove the assignment, a behaviour, dock at, fly to, attack, follow) reaches every player as one batch and takes effect for all of the ships at the same step, as in X4 alone (until 14 Dec the ships changed one after another, about two seconds each)'},
 {'native_gate_ui_build_long',true,'native_gate_ui_replay','a station plan of any size reaches every player whole: it travels in parts over several steps, checked, and is built on every PC at the same step once all of it has arrived; the sender sees that it is being sent (until 14 Dec a plan of more than about 120 modules was refused as too large to share in one go)'},
 {'native_gate_ui_reload_hold',true,'native_gate_ui_guard','a window resize, a UI scale change or a controller-mode switch no longer ends a player session: X4 reloads its UI after the session'},
 {'native_gate_ui_compslot',true,'native_gate_ui_guard native_gate_pilot_foot_slots','on foot a click works: the pilot seat (sit down) and the transporter terminal (its menu, Use Spacesuit) for every player'},
 {'native_gate_ui_compslot_parts',true,'native_gate_ui_compslot','a ship lift, a locker, a hatch or a press-to-open door moves when a player presses it, for every player, and the next press sends it the other way'},
 -- X4 grants its player the map's Teleport in a spacesuit and its handler ends the suit (13 Dec; 14 Dec).
 {'native_gate_suit_teleport',true,'native_gate_ui_compslot','the map Teleport works from the own spacesuit for every player as X4 gives it to player 1: the suit is stowed and the player arrives on foot aboard'},
 {'native_gate_ui_holds',true,'native_gate_pilot_foot_bodies','what a client UI refers to holds no temporary ship in the simulation'},
 -- A client's view key (cockpit, external, target, floating view) posted X4's view event on the player in the simulation on that
 -- client alone: MD frames on one client (#121, 30 Nov). Only the tutorials hear them; in a session they go nowhere.
 {'native_gate_view_events',true,'','a client view key raises no view event in the simulation (only the tutorials hear them)'},
 -- A client's map (and HUD radar) asked X4 to republish the poses of what it shows, from its own frame: a look at a far
 -- place republished poses there on that client alone, and its Gravidar saw other contacts there (#117, 30 Nov).
 {'native_gate_map_specs',true,'','a player map or radar no longer refreshes the positions the simulation reads (the radar of a far place looked at on one client saw other contacts there)'},
 -- ...and the refresh comes back on every client alike (6 Dec: far ships stood still on the map).
 {'native_gate_map_fresh',true,'@wire3 native_gate_map_specs','the sectors a player map shows are refreshed on every client at the same tick, so the map shows ships where they are'},
 -- X4 plays music and region ambience through one music system per PC, fed by whichever player X4 moves (every
 -- client heard every player's ambience and combat edges, and player 1's cluster music); the collect sound only for
 -- player 1's ship (4 Dec, docs/P1_ONLY_CONTENT.md). The sounds a client then starts alone draw from the sound words
 -- (sound_rng), the combat check's music step from its private word (present_rng): no simulation draw.
 {'native_gate_local_audio',true,'native_gate_sound_rng=split native_gate_present_rng','each player hears the music, the region ambience (Getsu Fune, nebulae) and the pick-up sound of its own place and ship, not player 1 ones'},
 -- X4's "enemy attacks you" alert goes to the pilot of the attacked ship: player 1's object on every client, never a
 -- player 2..N (9 Dec: the alert of an enemy attack on player 1 was heard on both clients). native_gate_local_audio
 -- keeps it to its player's client; this runs X4's own alert for players 2..N on their own client.
 {'native_gate_attack_alert',true,'native_gate_local_audio','each player hears the alert of an enemy starting an attack on its own ship, and no other player hears it'},
 -- X4 copies each client's own camera into the player's eye base (the FPC's base pose), from which the player's entity is
 -- published: client k's camera put player 1 at slot k's seat, and a fighter's chatter-range check saw it there (#131);
 -- seated players 2..N, once they had stood up, got it every tick as well: their aim assist cone apart (3 Dec, 10805).
 {'native_gate_fpc_base',true,'','the player positions the simulation reads are their seats on every client, not the camera of each client (a fighter radio line started on one client only; the aim assist of a seated player apart)'},
 -- A local conversation camera must not leave its player facing a different direction after the talk.
 {'native_gate_fpc_seat',true,'','a walking player keeps walking and turning by its inputs on every client while a conversation camera looks for it on its own client (a talk on foot no longer moves that player apart)'},
 -- Use the same standing partner target on every client, even when only one renders the speaker.
 {'native_gate_talk_look',true,'','a walking player looks at the same point on the speaker on every client'},
 -- X4 sways a seated player's head (the option Head Movement Intensity) by the PlayerController its head was made for, and
 -- another player's sit-down made that head on this client's camera, its stand-up dropped this client's own: player 1's
 -- map moved with player 2's turns, boost and travel (7 Dec, 0.26.3-pre1; 3 Dec).
 -- An object's timed influences (U::Object +0x3d8: hits, influence fields, stances) are swept at a read when due, at the
 -- reader's game time; the render's reads made a client that draws the object sweep first, so the sweep schedule and what
 -- Weapon::Fire and Ship::Move read after it depended on what each PC drew (7 Dec, a latent split).
 {'native_gate_timed_sweep',true,'','the timed influences of an object are swept by the simulation alone: what one PC draws no longer decides when they expire'},
 -- X4 zeroes the throttle setpoint when a player picks up a pad (GameClient::Move, every frame, outside the record): on a PC
 -- with a pad and a mouse every touch of the other device slowed player 1's ship on that PC only (9 Dec, two-PC games).
 {'native_gate_ctl_setpoint',true,'','a change of input device (pad or mouse) no longer moves player 1 throttle on one PC, nor rounds any player turn on the PC with the pad: the ships fly by the recorded inputs alone'},
 {'native_gate_head_own',true,'','each player view and map sway only with its own ship (Head Movement Intensity): another player flying no longer moves them'},
 {'native_gate_head_own_teleport',true,'native_gate_head_own','a teleport of another player (Shift+D on foot, a return from the spacesuit) no longer moves this PC view into that player ship'},
 {'native_gate_foot_avatars',true,'native_gate_missions_per_player native_gate_pilot_foot_slots','players see each other on foot: a figure stands where each walking player is'},
{'native_gate_foot_avatar_lift',true,'native_gate_foot_avatars','a player that a lift carries is seen riding it: its figure stands on the moving platform with it'},
 -- The owner's hand test of 10 Dec: the other player's figure walked on after its player stopped, sometimes on its own,
 -- or into walls before it was placed again; it floated 15-19 cm.
 {'native_gate_foot_avatar_follow',true,'native_gate_foot_avatars','the figure of another player stops when its player stops, walks for where its player is (not 1.5 s ahead, through walls), does not walk round its player that turns on the spot, and stands on the floor'},
 -- The Hyperion runs of 14 Dec (and the owner's report): after the hangar lift X4 put player 2's figure into the carrier's
 -- bridge at its place on the deck, and nothing placed it again while its player stood near: seen in another room.
 {'native_gate_foot_avatar_room',true,'native_gate_foot_avatars','the figure of another player that the game moved into another room (after a lift ride) is placed in its player room again'},
 {'native_gate_guidance_local',true,'native_gate_pilot_present native_gate_runtime_ids_local native_gate_script_rng native_gate_md_timed_rng','a client own guidance takes local runtime IDs'},
 -- A course to a place in empty space (the map's or the HUD's right-click, Plot course) made a temporary zone on the
 -- plotting client alone (GetZoneAt), and the map's and the course's own route displays made and stamped zones there too:
 -- the showcase's 4-client take of 2 Dec parted at tick 491 on such courses.
 {'native_gate_tempzone_local',true,'native_gate_runtime_ids_local','a course to a place in space is plotted on the sector itself: no temporary zone is made and no zone use stamped for one client display (the map, a course and its route); the flight makes its zones on every client alike'},
 -- X4's order and account ID maps outlive a load in the same process (norestart-13, 12 Dec: the owner's round 4 after
 -- three in-place resyncs: build task IDs apart, slot 2's cancel of a ship build missed on the host, out of sync at 29246).
 {'native_gate_id_maps',true,'','every load starts the order and account IDs of X4 where a freshly started X4 starts them: an in-place resync hands out the same build task, trade and order IDs on every PC'},
 {'native_gate_render_fps',240,'native_gate_lookahead native_gate_tick_hz native_gate_snapshot_sha native_gate_serial_pathing native_gate_radar_serial native_gate_render_rng_split native_gate_mass_traffic=sync native_gate_region_pass=sync native_gate_runtime_ids_local','frames drawn between the steps, up to the display refresh rate (at most 240 per second; 60 while the game window is in the background)'},
 -- What X4 animates from the game time stood still in the midstep and the render-only frames (40-51% of the drawn frames,
 -- 7 Dec): effects and glows are drawn at the frame's display time, the main thread's shader time and render delta too.
 {'native_gate_display_clock',true,'native_gate_render_fps','effects, glows and shader animation move in every drawn frame, not once a step (true, or {slots} for those clients only)'},
 {'native_gate_render_midstep',true,'native_gate_render_fps','one more frame drawn in each step, after its pathing join: about twice the frames shown at the 30 Hz tick in a busy scene (display only)'},
 {'native_gate_ui_frames',true,'native_gate_render_fps','the map and the fullscreen menus move in every drawn frame, between the steps too: the map camera, its drag and zoom, the menus (presentation only)'},
 {'native_gate_render_camera','extrapolate','native_gate_render_fps','the camera moves in the render-only frames'},
 {'native_gate_render_motion','extrapolate','native_gate_render_fps','moving objects drawn smoothed in the render-only frames'},
 {'native_gate_own_predict','present','native_gate_pilot_stock native_gate_render_rng_split','the own ship answers the controls at once (display only)'},
 {'native_gate_own_predict_hud',true,'native_gate_own_predict=present','the HUD brackets and lead marks placed for the camera the picture is drawn with'},
 {'native_gate_own_throttle',true,'native_gate_own_predict=present','the own set speed, boost and travel drive show on the HUD in the frame of the key, and the drawn ship answers a wheel step or a stop at once (display only)'},
 {'native_gate_render_radar',true,'native_gate_render_rng_split','the HUD radar turns with the drawn own ship in every frame, not in steps behind it (display only)'},
 {'native_gate_render_radar_bars','observe','native_gate_render_radar','the HUD radar hull and shield bars measured against the radar camera the picture is drawn with (true: made with it; display only)'},
 {'native_gate_render_shots',true,'native_gate_render_motion native_gate_bullet_rng','bullets drawn moving between the steps, own shots leaving the drawn guns (display only)'},
 {'native_gate_render_foot','carry','native_gate_render_motion native_gate_render_camera','the other players on foot drawn at their own place and height (their jumps, a lift of a ship carrying them) and the own walking camera moving between the steps (display only)'},
 -- The live 3-player game of 3 Dec (relay, 133 ms input delay): walking answered the keys and the mouse that late.
 {'native_gate_foot_predict','present','native_gate_render_camera native_gate_pilot_stock','the own walk answers the keys and the mouse at once: the walking camera drawn where the own pending inputs take it, eased back to the simulation as they land; never across a room change or a transporter (display only)'},
 {'native_gate_walk_smooth','on','native_gate_foot_predict','the own walking view moves evenly between the steps: the walking eye drawn at a clock of its own that follows real time (the scene clock when that one proves more even), the mouse turn since the step drawn at once (display only)'},
 {'native_gate_foot_look_sum',true,'native_gate_pilot_foot','on foot the mouse look of every frame turns the view as in X4: the look values of a step summed into its record (false: only the last frame of a step turns it)'},
 -- The hand test of 10 Dec (two players on foot on a lift ship): a turning player's figure circled round an outside axis
 -- instead of turning in place; the figures faced where they walked, not where their player looked.
 {'native_gate_foot_figure_pivot','on','native_gate_render_foot=carry','another player on foot is drawn where that player stands and turned where that player looks: a turn on the spot turns the figure in place, a player walking sideways or backwards is seen facing its view; drawn one step behind the newest, never past what the simulation has (display only)'},
 {'native_gate_join_start_money',true,'native_gate_ui_replay','in coop an open slot start money reaches the shared wallet when its player joins'},
 -- Live traces of 14-15 Dec (kept games, 150 ms): without it the joiner alone repaired its loaded plot references at its
 -- own next periodic watch check (two story watch instances, two runtime IDs only it took), the commonest join split; with
 -- it no such split in six joins.
 {'native_gate_join_plot_watch',true,'native_gate_player_groups','hot join: every client names the rebuilt players at T+1 and each plot copy repairs its player references in one shared instance once the named player exists (watch form 7)'},
 -- Live traces of 14-15 Dec (kept games, 150 ms): a docking ship of the session jumped many km on the joiner a few dozen to
 -- 150 steps after the join (its navigation reference taken from the load, not the session's) in every join without these
 -- three; with them none (R7g-R7k, R7p).
 {'native_gate_join_forced_ref',true,'','hot join: a joiner carries the forced navigation reference of each ship apart from its active reference'},
 {'native_gate_join_anit',true,'','hot join: the session pending animation ticks and their fence/cockpit listeners written at the admission (ANIT)'},
 {'native_gate_join_fence_ticks',true,'native_gate_join_anit','hot join: a verified fence tick of an empty bay restored before later ticks without listeners'},
 -- rs-0296-join and j8-ride-p1-0295j4 (27 Dec, 26 Dec): the two late joins of ours that left a tick with no known listener both
 -- split. A ship going into a station's store holds its bay until that tick (X4's StoreShipStateListener frees it, 0x116e8e0);
 -- without it the bay stays taken at the late guest alone, and the next ship docks elsewhere there.
 {'native_gate_join_storage_ticks',true,'native_gate_join_anit','hot join: the pending end of a ship going into or out of a station store, with its listener, so that the bay gets free at the late guest too'},
 {'native_gate_hud_ship_refresh',true,'native_gate_pilot_present native_gate_ui_replay','each client radar, crosshair and weapon panel on its own player ship'},
 {'native_gate_own_predict_rows',0,'native_gate_own_predict','no per-step OWN_PREDICT row (diagnostic); OWN_PREDICT_STATUS every 600 ticks stays'},
 {'native_gate_render_ahead',true,'native_gate_render_motion native_gate_own_predict=present','the ships around drawn ahead as the own one, once the player types /ahead on in the chat (display only)'},
 {'native_gate_chat',true,'@wire3','text chat between the players: the / key or the backslash key opens a box (or keys picked with /chatkey), every client shows each line at the same tick, low on the left of the HUD, and a line for every death of a player (killed by whom); presentation only, never in the declared state (native_gate_chat.lua)'},
 -- Observe only: the first unlike step is a row in the log (in the chat's section); 'rings' (a test game) also writes the rings of that moment.
 {'native_gate_script_draws',true,'@wire3 native_gate_script_rng','the scripts of every PC compared by their random draws every 20 steps; written into the log only'},
 -- Presentation only: it travels in the chat's section and only behind a split. 'hear': sends nothing of this PC's own.
 {'native_gate_split_sides',true,'@wire3 native_gate_desync_record native_gate_motion_digest','behind the first unlike step the PCs tell each other the sums of the ships in that step and the values of the unlike ones, so that the report of one player names the ship (SPLIT_SIDES rows, log only)'},
 {'native_gate_sync_view',true,'@wire3','the sync view: the session page shows the relay verdict (in sync, out of sync since step N), the digests, the speed, the network and the players, and Ctrl+Shift+S a small box at the top right of the HUD with the same; presentation only (native_gate_syncview.lua)'},
 {'native_gate_save_level',1,'','periodic, milestone and player saves compressed by X4 at deflate level 1 for that save (X4 compresses on one thread the step waits for: 45% of a 13.4 s hold on a 136 MB save); the file stays a standard .xml.gz. The hot-join save keeps X4s own level'},
 {'native_gate_save_adapt',true,'','the periodic saves keep their holds under 2% of the play time: after each save the next is the first multiple of the interval from T + hold/0.02 on, at most 6 intervals (each client sends its X4 save time in the save input section; PERIODIC_SAVE_NEXT rows); the players own X4 autosave settings are untouched'},
 {'native_gate_save_notice',true,'native_gate_chat','a timed save said in the log and the open chat box 5 s before it (Autosaving in 5 s) and after it with its stop (Autosaved in 2.8 s), on every client; nothing on the HUD'},
 {'native_gate_company_vision',true,'native_gate_faction_discover','own companies: each company sees by its own assets: a scout reveals the sector for its own company (ON for 0.27.2.2 by main 19 Dec 10:59: mv5c + mv5d fix the owner reports; known issue: a sector explored by one company can also appear on the map of the other)'},
 {'native_gate_company_known',true,'native_gate_company_vision','own companies: a ship or station is known to its own company from the moment it belongs to it, as X4 does for player 1 (without: a ship player 2 bought is called Unknown Ship on his own pages until a radar sees it)'},
 {'native_gate_company_attacked',true,'native_gate_faction_notices','own companies: X4 tells the player whose ship or station is attacked (the logbook, the ticker, the pilot), as it tells player 1 of his (without: only player 1 is ever told)'},
}
-- Why a '!' conflict won (added to the skip reason).
D.CONFLICTS={
 native_gate_wire_crypto='the relay refuses --peer-window with --wire-crypto (the sealed peer hello is not joined yet)',
}
-- The UI replay families (players/input/pilot_inputs.h UIREP_FAMILY_*, docs/LOCKSTEP-REGISTRY.txt), in bit order, with what
-- each needs beyond the replay itself: a key that must be on, or a guard group.
D.FAMILIES={'travel','target','orders','autopilot','dock','weapons','missiles','queue','events','flight','trade','missions','build',
 'assets','conversation','faction','inventory'}
D.FAMILY_NEEDS={missiles='native_gate_pilot_fire',missions='guard:missions',conversation='guard:conversation',build='guard',assets='guard',faction='guard',
 inventory='guard'}
-- Diagnostics and measurement: off by default (they only log, capture, trace, profile, watch or measure). {'key','why'}.
D.DIAGNOSTIC={
 {'native_gate_ui_seat_banner','test only: the old chair info line of ours (Click the captain-s chair to take control) for players 2..N; off: the chair label and click of X4 itself, as player 1 (owner 18 Dec)'},
 {'native_gate_test_ui_speeds','GetDefensibleSpeeds calls on one client (test: UI queries that run the equipment walk)'},
 {'native_gate_slot_walk_rows','SLOT_WALK_ROW rows: per equipment walk of a built module its key, ordinal, macro, draws and elements made'},
 {'native_gate_map_fresh_rows','MAP_FRESH_ROW every N ticks: how far the drawn positions in the sectors the maps show are from the simulated ones'},
 {'native_gate_pace_debt','on by default (the probe arms it for every step), false = off, {from, to, slot} = those steps only: what the clock lost to a slow step or a late permit is paid back by the next steps, 5 % of a step at most, as far as the permits let them (core/tick.h; client-local)'},
 {'native_gate_talk_look_rows','TALK_LOOK_ROW rows: the box and place a talking player looks at, the one of X4 and the one used, every 5th step'},
 {'native_gate_tick_test_load','test only: busy time in each step of a tick window, to force the dynamic step rate down ({ms, from, to, slot})'},
 {'native_gate_navmesh_post_observe','Linux navmesh post attempts during startup and a bounded live tick window'},
 {'native_gate_overhead_off','measurement of the cost of our own code: {checks=N} the per-tick module checks of the gate on every Nth tick only, {rows=true} no probe rows but errors and the stop'},
 {'native_gate_economy_watch','Linux saved-station deadline observation'},
 {'native_gate_economy_watch_window','Inclusive station deadline observation window'},
 {'native_gate_world_motion_watch','Linux saved-ID Nav evidence; independent of full census bookkeeping'},
 {'native_gate_world_motion_window','explicit bounded tick window for canonical Nav motion/timing evidence'},
 {'native_gate_world_nav_stride','nav-only world hash every N ticks between census captures (soak split location)'},
 {'native_gate_checkpoint_at','x4ls --checkpoint-at: every client saves after tick T (the save pauses the game: the session ends)'},
 {'native_gate_event_rng_play_rows','EVENT_RNG rows in play mode (soak attribution)'},
 {'native_gate_path_transforms_rows','PATH_TRANSFORMS rows of a tick window'},
 {'native_gate_dock_path_rows','DOCK_PATH rows {from, to}: every ship flying a dock or undock path, before and after its pathing update (order, thread, behaviour fields)'},
 {'native_gate_path_transforms_dock_rows','PATH_TRANSFORMS dock rows (the dock range test inputs) and the stepping ship in every row, every tick'},
 {'native_gate_path_transforms_rows_all','PATH_TRANSFORMS rows of every native fallback (a read of the published view caches) in the row window'},
 {'native_gate_path_transform_observe','Linux path-transform observation in a bounded tick window'},
 {'native_gate_world_pages_window','per-object world pages of a tick window in play mode (x4ls triage)'},
 {'native_gate_world_detail_rows','false suppresses per-object log rows; all world captures and relay digests remain enabled'},
 {'native_gate_world_rolling_slices','Linux diagnostic only: sample one of N ranges each tick; not an instantaneous census'},
 {'native_gate_ui_events_log','UI_EVENT rows of AddUITriggeredEvent calls (UI census)'},
 {'native_gate_ui_exports_test','one client makes an unrelayed UI write at tick T (guard and relay check)'},
 {'native_gate_mp_menu','false removes the in-session Multiplayer session page from the options menu (on in every session)'},
 {'native_gate_desync_save','false disables the automatic save when the session goes out of sync'},
 {'native_gate_desync_save_apart','the host waits for an apart verdict before saving by default. false saves at the first differing step'},
 {'native_gate_mod_saved','the names of the saved tables of the mods in this game (ui.xml savedvariable, storage userdata), written by the launcher: native_gate_mod_options makes one of each that a mod hands to the scripts'},
 {'native_gate_mod_scripts','the names of the background scripts of the mods in this game (md/*.xml), written by the launcher: native_gate_mod_events lets them hear an event as the player it concerns'},
 {'native_gate_host_slot','the slot of the PC that hosts when it is not 1: a continued game hosted by its player K (hostslot, 7 Dec); the host-left watch, the desync save and the Remove buttons follow it (the launcher writes it)'},
 {'native_gate_conversation_gone','false: the talk a player left open when they left the game stays open, and nobody else can talk to anybody (an A/B switch; unset = it ends as they are gone)'},
 {'native_gate_conversation_waits_end','false: a talk a player leaves open holds the talk a story has for another player for as long as it stands (an A/B switch; unset = three minutes behind the last answer it ends)'},
 {'native_gate_host_left','false: when the host leaves (or the relay goes silent) the others play on as before, with no host-left save and no end of their session (on in every session: docs/NETPLAY.md "When the host leaves")'},
 {'native_gate_mp_menu_test','one client opens the Multiplayer session page at tick T and logs the page shown (menu check)'},
 {'native_gate_test_leave_at_start','test only: {slot=pK, frames=N} client K, waiting at the start menu with the next gate copy, leaves as Back to the Multiplayer page does after N frames (X4 quits)'},
 {'native_gate_sound_watch','SOUND_WATCH rows each time one of the listed sounds starts on this client (a warning sound count, read only)'},
 {'native_gate_map_test','one client opens and closes the map at two ticks (input traces: the SPACE context edge)'},
 {'native_gate_region_pass_start_test','test only: {slot} that client alone keeps the stock start of the region pass at the end of the frame (native_gate_region_pass_start)'},
 {'native_gate_fx_clock','FX_CLOCK rows: per drawn frame the game time of the drawing thread, the real time of X4 and the age and fade of every effect in the zone of the camera and of the scan pulses, moved or still between two drawn frames (read only)'},
 {'native_gate_map_watch','MAP_WATCH rows every step: the map of this client (focus, centre, rotation, distance, their targets, its drawn camera), the map input, the player camera (chain, shakes), the drawn banks in slot 10 and every slot ship heading (read only)'},
 {'native_gate_pause_test','one client calls the Lua globals Pause and Unpause at two ticks (pause under the gate, Lua guard check)'},
 {'native_gate_stop_test','the session ends at tick T on one client or all: a deliberate probe error or a gate stop (the ended page and pause check)'},
 {'native_gate_frame_timing','FRAME_TIMING per frame (measurement)'},
 {'native_gate_phase_summary','PHASES rows every N steps (true: 1800): mean and max ms a step of each phase, steps and frames a second (the reports keep the last 30)'},
 {'native_gate_phase_summary_plan','test only: {ticks={T1,...}} the PHASES rows OFF first, then OFF/ON at each tick (a cost bracket of the rows; measurement)'},
 {'native_gate_perf_plan','PERF_PHASE plan: background stage + picture 4 on/off at listed ticks (one-game picture-vs-mod bracket; measurement)'},
 {'native_gate_probe_profile','PROBE_PROFILE timing (measurement)'},
 {'native_gate_probe_profile_calls','PROBE_CALLS rows: every gate call of the probe counted and timed, with native_gate_probe_profile (measurement)'},
 {'native_gate_character_play_noload','measurement only (one client, not deterministic): character play keys the plays but loads nothing (the memory A/B of its sync loads)'},
 {'native_gate_memory_rows','MEMORY rows every N ticks (absent: 1800; false: none): private bytes, working set, heap and VirtualAlloc bytes of the gate, UI Lua (measurement)'},
 {'native_gate_sample_profile','MoveWorker stack sampler (measurement)'},
 {'native_gate_ui_half','the map Anark scene update and script engines at most N times a second while a fullscreen menu is shown (perf experiment, stage 3a of the UI thread plan; presentation only, client local): off'},
 {'native_gate_anark_watch','the UI step Anark scenes by name and time (measurement)'},
 {'native_gate_sample_profile_thread','the sampler follows the region or the mass traffic thread instead of the MoveWorker (measurement)'},
 {'native_gate_sample_profile_rows','SAMPLE_PROFILE_ROW_AT rows: the rows of the sampler every N ticks too (measurement: a run with phases)'},
 {'native_gate_attention_census','ATTENTION_CENSUS rows every N ticks: live components by attention level, class and sector (measurement, reads only)'},
 {'native_gate_path_join_rows','PATH_JOIN rows: the parts of every pathing join this many ms or longer (measurement)'},
 {'native_gate_sample_spike_ms','SAMPLE_SPIKE rows: the marks and top functions of every step this long (measurement)'},
 {'native_gate_sample_profile_dumps','SAMPLE_PROFILE_DUMP rows: every sampler row so far at these ticks, the phases of a run as differences (measurement)'},
 {'native_gate_world_hash_watch','WORLD rows of watched objects'},
 {'native_gate_world_health_ticks','WORLD_HEALTH rows'},
 {'native_gate_world_hash_join','hot join census: one more world capture at the join T+1'},
 {'native_gate_bullet_diag','BULLET rows (the bullet keys are bullet_rng)'},
 {'native_gate_death_diag','DEATH rows'},
 {'native_gate_mass_diag','MASS rows'},
 {'native_gate_flight_diag','FLIGHT and AVOIDANCE rows'},
 {'native_gate_agent_diag','AGENT rows'},
 {'native_gate_ship_diag','SHIP rows'},
 {'native_gate_params_diag','PARAMS rows'},
 {'native_gate_nav_diag','NAV rows'},
 {'native_gate_velocity_diag','VELOCITY rows'},
 {'native_gate_probes_diag','PROBES rows: the fixture ships obstacle probe vectors'},
 {'native_gate_impulse_diag','IMPULSE rows'},
 {'native_gate_ik_diag','IKJOINT rows'},
 {'native_gate_object_watch','OBJECT_WATCH rows: listed objects words and joints at the trace window ticks'},
 {'native_gate_weapon_check','WEAPON_CHECK rows: a weapon launch frame and its target pick arc check at the trace window ticks'},
 {'native_gate_anim_watch','ANIM_SET_ROW rows: every animation set-state of the listed objects and what is under them, with scope and stack'},
 {'native_gate_nav_mesh_slow_ms','test only: this many ms more for every background nav mesh build of slot native_gate_nav_mesh_slow_slot'},
 {'native_gate_nav_mesh_slow_slot','test only: the slot native_gate_nav_mesh_slow_ms slows'},
 {'native_gate_shape_keep_slot','test only: native_gate_shape_keep on this slot alone (the mixed proof)'},
 {'native_gate_character_keep_slot','test only: native_gate_character_keep on this slot alone (the mixed proof)'},
 {'native_gate_area_jobs_slow_ms','test only: this many ms more for every deferred area job of slot native_gate_area_jobs_slow_slot'},
 {'native_gate_area_jobs_slow_slot','test only: the slot native_gate_area_jobs_slow_ms slows'},
 {'native_gate_character_view_loads','true: a character lookup in a client-local scope (render, UI) loads synchronously as before 6 Dec (an A/B switch; unset = it passes, X4 queues the file)'},
 {'native_gate_nav_mesh_watch','NAV_MESH_REQ_ROW and NAV_MESH_GEOM_ROW rows: every interior nav mesh rebuild request (caller, listener, box) and every gathered geometry (owner, kind, pose source)'},
 {'native_gate_shape_diag','SHAPE rows'},
 {'native_gate_attention_diag','ATTENTION rows'},
 {'native_gate_damage_diag','damage trace'},
 {'native_gate_contact_diag','CONTACT rows'},
 {'native_gate_constraint_diag','CONSTRAINT rows: the fixture contact constraints at the velocity solve and their stored lambdas'},
 {'native_gate_fit_rows','FIT_ROW rows: the Steering flight integration calls in a tick window, arguments before and after'},
 {'native_gate_solver_init_only','the site indices {lo,hi} the measure and cross modes of native_gate_solver_init apply to (a bisection aid; the others zero-filled)'},
 {'native_gate_solver_init_fill','the byte native_gate_solver_init measure and cross fill with (default 165 = 0xa5, close to zero as a double; 255 = 0xff: NaN)'},
 {'native_gate_solver_init_skip','the object families native_gate_solver_init leaves unpatched (a bit each as for _cats; bit 7 the inline-constructed blocks)'},
 {'native_gate_solver_init_cats','the object families the measure and cross modes of native_gate_solver_init apply to (a bit each: pathing, movement, AI, physics, JPM, components, motion solvers, inline; default all), the others zero-filled'},
 {'native_gate_contact_order','CONTACT_ORDER rows'},
 {'native_gate_contact_properties','CONTACT_PROPERTIES rows'},
 {'native_gate_body_diag','BODY rows'},
 {'native_gate_boost_diag','boost samples'},
 {'native_gate_travel_diag','travel samples'},
 {'native_gate_address_order','ADDRESS_ORDER rows (read only)'},
 {'native_gate_build_rows','who-gets-built rows (only watches)'},
 {'native_gate_supply_rows','SUPPLY_POST rows'},
 {'native_gate_supply_wants','SUPPLY_WANTS rows'},
 {'native_gate_effect_rows','EFFECT rows'},
 {'native_gate_traffic_rows','traffic rows'},
 {'native_gate_view_rows','view point rows'},
 {'native_gate_unwind_compare','UNWIND compare=: every stack test also decided on RtlCaptureStackBackTrace, the differences counted (Windows gate)'},
 {'native_gate_check_turns','the heaviest of the gate code checks at every Nth gate tick (16 in the gate): 1 checks all of them at every tick (Windows gate)'},
 {'native_gate_gravidar_plans','the kept plans of the radar zone sort (on in the gate): false plans every sector anew at every step (Windows gate)'},
 {'native_gate_unwind_fast','the kept unwinds of the stack walks (on in the gate, every 256th walk compared): false off, verify (a string) every walk compared (Windows gate)'},
 {'native_gate_unwind_audit','UNWIND_AUDIT rows: the executable private regions with their unwind entries at tick 300 (Windows gate)'},
 {'native_gate_viewpoint_policy_rows','view point policy rows'},
 {'native_gate_viewpoint_policy_rows_from','view point policy rows: the first tick of the window (default 1)'},
 {'native_gate_highway_rows','highway rows'},
 {'native_gate_highway_rows_from','highway rows start'},
 {'native_gate_highway_trace','highway fixture pose trace'},
 {'native_gate_rng_rows','RNG rows'},
 {'native_gate_actor_rng_rows','actor RNG rows'},
 {'native_gate_command_order_rows','command order rows'},
 {'native_gate_created_rows','created identity rows'},
 {'native_gate_move_rng_rows','move RNG rows (the station people and signal leaks that drew, per tick)'},
 {'native_gate_body_clock_rows','body clock rows (what the animation system answers a station person each tick)'},
 {'native_gate_transport_connection','transporter test ops: the connection names asked for'},
 {'native_gate_created_load_stacks','load-created object stacks'},
 {'native_gate_join_walkers','hot join: rows of everybody who walks behind a late join (diagnostic, read only)'},
 {'native_gate_join_watch','hot join watched object rows'},
 {'native_gate_join_watch_span','hot join watched object rows after T+1 .. T+n'},
 {'native_gate_join_refwatch','hot join watched field writes'},
 {'native_gate_join_refwatch_from','hot join watched field writes from a step'},
 {'native_gate_join_refwatch_peek','hot join watched execution rows memory copies'},
 {'native_gate_join_refwatch_at','hot join watched field writes from a step of the watch'},
 {'native_gate_join_shape_refresh','hot join: every client refreshes the fixture body shapes at T+2'},
 {'native_gate_nav_refresh_watch','nav refresh rows: which thread refreshes a navigation controller first after a bank flip (diagnostic)'},
 {'native_gate_nav_stores','nav refresh stores counted per thread (true; batched: split by the step walk set) (diagnostic)'},
 {'native_gate_nav_store_owner','nav refresh stores held on every thread but the step walk thread (diagnostic; three runs: it held nothing after the load)'},
 {'native_gate_nav_early_read','test switch {every=N,count=K}: client 1 alone refreshes K batched controllers before the walk every N ticks (diagnostic)'},
 {'native_gate_nav_refresh_watch_owner','nav refresh rows only for the controller of this runtime ID, each with its stack (diagnostic)'},
 {'native_gate_nav_refresh_watch_handover','nav refresh rows from H-N to H+N around a hot join handover, the window set once H is known (diagnostic)'},
 {'native_gate_spline_calc_watch','spline calc rows: when the spline route calculator runs relative to the gated frames (diagnostic)'},
 {'native_gate_nav_search_watch','nav search rows {from,to}: a row a nav graph search, its caller, steps, how it stopped and whether it found a path (diagnostic)'},
 {'native_gate_route_queue_watch','route queue rows {from,to}: what each phase point of the route calculator drains, its queues in order by portable keys and the times of the jobs (diagnostic)'},
 {'native_gate_spline_calc_delay','test only: {slot, ms}, the route calculator of that client sleeps ms at every job (a busy PC)'},
 {'native_gate_gravidar_first_test','test only: {slot, ...} those clients publish the radar pass after the first drain of the route calculator (without native_gate_gravidar_first)'},
 {'native_gate_gravidar_turn_test','test only: N, every client alike: the radar turn of native_gate_gravidar_turn for N ticks, then that of X4 for N (what it saves, in one run)'},
 {'native_gate_gravidar_scanned_test','test only: {slot, ...} those clients sort the zones of every sector for the radar pass (without native_gate_gravidar_scanned)'},
 {'native_gate_gravidar_players_test','test only: N, every client alike: the radar pass takes every player sector for N ticks, then not for N (what it costs, in one run)'},
 {'native_gate_gravidar_overlap_test','test only: {slot, on} that client runs the Gravidar pass beside the pathing pass (on) or not'},
 {'native_gate_render_display_test','test only: the display refresh rate the frame cap assumes, the window taken as the foreground one (a test client on a shared test PC)'},
 {'native_gate_picture_desk','test only: {kind, ms, from, to}: a desktop that holds pictures back in the steps from..to-1, on any PC (kind 1: images come back every ms; 2: each show takes ms; picture_wait.h)'},
 {'native_gate_render_clock_test','test only: {slot, mode} that client draws with its own display clock (auto, best, gap, smooth or steady): an A/B of the shown frames in one session (display only)'},
 {'native_gate_view_present_test','test only: {slot, mode} that client alone runs native_gate_view_present with this mode (false, left, all): a mixed run'},
 {'native_gate_region_reader_test','test only: {slot} that client alone runs the region pass without the single view cache reader registration (native_gate_region_reader)'},
 {'native_gate_field_scan_test','test only: {slot, ...} those clients run the fills of fields without the bulk skip (native_gate_field_scan)'},
 {'native_gate_field_scan_check_test','test only: {slot, ...} those clients run native_gate_field_scan in its check mode (nothing skipped, every candidate compared)'},
 {'native_gate_quiet_cells_test','test only: {slot, ...} those clients ask X4 for every cell entry of the region pass (without native_gate_quiet_cells)'},
 {'native_gate_quiet_cells_check_test','test only: {slot, ...} those clients run native_gate_quiet_cells in its check mode (X4 asked for every entry, the quiet ones compared)'},
 {'native_gate_path_lean_test','test only: {slot, ...} those clients run the parallel pathing pass without native_gate_path_lean'},
 {'native_gate_path_lean_check_test','test only: {slot, ...} those clients run native_gate_path_lean in its check mode (the old identity computed beside the handed-over one)'},
 {'native_gate_path_pass_test','test only: {slot, ...} those clients run the pathing pass of X4 itself around the agents (without native_gate_path_pass)'},
 {'native_gate_path_pass_from_test','test only: N, the check mode of native_gate_path_pass turns into the pass itself at tick N, if nothing differed until then'},
 {'native_gate_path_pass_check_test','test only: {slot, ...} those clients run native_gate_path_pass in its check mode (the pass of X4, what the module rests on compared)'},
 {'native_gate_path_stamp_test','test only: {slot, ...} those clients run the walk of the navigation stamps without native_gate_path_stamp'},
 {'native_gate_path_stamp_check_test','test only: {slot, ...} those clients run native_gate_path_stamp in its check mode (the walk as before, every stamp compared)'},
 {'native_gate_path_keyed_test','test only: {N, P1, P2, ..} steps in turns of N with each native_gate_path_keyed (0: X4 own deal), every client alike'},
 {'native_gate_path_parallel_test','test only: {slot, H[, order]} that client runs its pathing batches with H helpers (and the order: size, forward, reverse)'},
 {'native_gate_worker_layout_test','test only: {slot, W} that client lays out its pathing batches and Jolt jobs as for W job threads (another PC); {slot, P, W} first as X4 does for P'},
 {'native_gate_safe_pos_dump','safe pos dump rows: the GetSafePos solver calls in a tick window, every box as given (diagnostic)'},
 {'native_gate_world_static','world static rows: the published poses of uncompared positional objects at ticks (diagnostic)'},
 {'native_gate_join_hold_boot_events','hot join boot event passes held'},
 {'native_gate_join_precise','hot join save at full precision'},
 {'native_gate_join_in_window','hot join save inside the pilot window, measured (diagnostic)'},
 {'native_gate_pilot_dump_tick','pilot slot ship, controller, agent and solver bytes at this tick (diagnostic)'},
 {'native_gate_pilot_first_stores','pilot slots: an absent slot first store from the canonical block at the take, every first store carried to a hot joiner'},
 {'native_gate_pilot_seat_live_pose','a late seat (hot join handover, H-1) reads the slot ship pose live on every client, past its view caches'},
 {'native_gate_pilot_dump_handover','pilot slot ship, controller, agent and solver bytes from H-1 to H+N around a handover (diagnostic)'},
 {'native_gate_pilot_spawn_rows','each slot ship spawn time bits with its PILOT_SHIPS row (diagnostic)'},
 {'native_gate_join_passes_admit','hot joiner: the synced passes, stand-ins and travel snapshot of T at its admission (diagnostic)'},
 {'native_gate_join_ids','hot joiner saved objects at the session runtime IDs'},
 {'native_gate_join_view_skip','hot join view-bank writes a joiner leaves out (diagnostic)'},
 {'native_gate_join_anis_state','hot join: the animation units of a joiner take the state, queue and waiting listeners of the session (ANIS, ANIL)'},
 {'native_gate_join_anis','hot join: the part animation sequences of a joiner take the start times of the session (ANIS)'},
 {'native_gate_join_viewl','hot join: a joiner runs the live and player view handlers where its flags differ (VIEWL)'},
 {'native_gate_join_shpw','hot join: a joiner takes the session ship words a load leaves at defaults (SHPW)'},
 {'native_gate_join_shpw_words','hot join experiment: the SHPW words the admission writes (bit k = word k)'},
 {'native_gate_join_trdn','hot join: a joiner takes the session next trade offer updates the load leaves at -1 (TRDN)'},
 {'native_gate_join_npca','hot join: a joiner takes the session NPC activations its load does not repeat (NPCA)'},
 {'native_gate_join_jobg','hot join: a joiner takes the session job generator words its load reseeds (JOBG)'},
 {'native_gate_join_jobw','hot join experiment: a joiner writes the session job state +0x48 (JOBS)'},
 {'native_gate_join_code','hot join: a joiner takes the session object code counter its load restarts (CODE)'},
 {'native_gate_join_slotk_quats','hot join in window experiment: slot k takes the session PlayerController double quaternions'},
 {'native_gate_join_slotk_words','hot join in window experiment: the slot-1-only word groups slot k takes (mask)'},
 {'native_gate_join_engr','hot join: a joiner takes the session engine boost ramps its load restamps (ENGR)'},
 {'native_gate_join_omgs','hot join: a joiner takes the session steering ships OmegaSwitched controllers (OMGS)'},
 {'native_gate_join_bnds','hot join: a joiner takes the session stations bounding structs (BNDS)'},
 {'native_gate_join_resv','hot join: a joiner takes the session zones space reservation boxes and expiries its load re-derives (RESV)'},
 {'native_gate_join_zref','hot join: a joiner takes the session zone reference table, which no save holds and a temporary zone kill check asks (ZREF)'},
 {'native_gate_join_pcsv','hot join: a joiner takes the session PlayerControllers own motion solvers its load rebuilds (PCSV)'},
 {'native_gate_join_conn','hot join: a joiner connects the NPC connections a waiting ship load leaves without a partner (CONN)'},
 {'native_gate_join_warp','hot join: a joiner takes the session pending warps destinations its load rebuilds from angles (WARP)'},
 {'native_gate_motion_slice_watch','motion digest: the ships of slice index k-1 (k = 1..64) every step in the ring rows, both pathing banks and Agent words, never hashed (default off)'},
 {'native_gate_join_motion_from','hot join: start the join motion log this many steps (0..4096) after T+1 (default 0)'},
 {'native_gate_join_motion_steps','hot join: log motion hashes and ship state for 1..512 steps from T+1 on each client (diagnostic, default off)'},
 {'native_gate_join_dock_queues','hot join: trace pending path reference removals, waiting docking requests and associated bays for 720 steps (default off)'},
 {'native_gate_join_probe_roles','hot join: true carries cached obstacle probes by role, trace also reports them, observe only reports (default off)'},
 {'native_gate_join_event_types','hot join: log selected event types from the event ring (list of type numbers, default off)'},
 {'native_gate_join_event_steps','hot join: keep selected events for 1..2048 steps from T+1 (defaults to the motion window)'},
 {'native_gate_join_agcb_nav','hot join: the nav ships Agent command and probe blocks written at the admission (AGCB)'},
 {'native_gate_join_srcs','hot join: each keyed event listener gets the session sources (SRCS)'},
 {'native_gate_join_fobj','hot join: the joiner fills its region fields spawned-object lists as the session (FOBJ)'},
 {'native_gate_join_lstn','hot join: the joiner orders each event source script listeners as the session (LSTN)'},
 {'native_gate_join_gravp_settled','hot join: the published pose restore also takes settled objects below attention 6 (GRAVP settled)'},
 {'native_gate_join_sref','hot join: script positions and rotations keep the session bits, which the save text does not hold (SREF)'},
 {'native_gate_join_pmod','hot join: processing modules take the session due times, which no save holds (PMOD)'},
 {'native_gate_join_need','hot join: containers take the session resource needs, which a load leaves unset (NEED)'},
 {'native_gate_join_acct','hot join: containers take the session accounts, which a load sets back to the default (ACCT)'},
 {'native_gate_join_kids','hot join: objects list their children in the session order, which a load lists as saved (KIDS)'},
 {'native_gate_join_door','hot join: dock doors are set up where the session has them set up; a load sets all up (DOOR)'},
 {'native_gate_join_dron','hot join: pending and user drone modes take the session values, which the save writes as the current modes (DRON)'},
 {'native_gate_join_refp','hot join: reference and override prices take the session values to the hundredth, which the save rounds (REFP)'},
 {'native_gate_join_spwn','hot join: field-spawned objects take the field and resource area they came from, which the save leaves out (SPWN)'},
 {'native_gate_join_bclk','hot join: the animations the people run at T end at the session ticks: the joiner takes the session body clock notes (BCLK)'},
 {'native_gate_join_hwcf','hot join: the route planner picks the session highway access points: the joiner takes each highway list of junctions (HWCF)'},
 {'native_gate_join_defr','hot join: the joiner posts again the events the session had deferred at T, drone flights that landed in its last pass (DEFR)'},
 {'native_gate_join_porders','hot join: the joiner drops the pathing manager queued Path orders at the admission (PORD)'},
 {'native_gate_join_undk','hot join: the session undocking behaviours written at the admission (UNDK)'},
 {'native_gate_join_ares','hot join: the session Agent result banks written at the admission (ARES)'},
 {'native_gate_join_attn_set','hot join: ATTN runs SetAttention where its write leaves the load per-level state, its attention events dropped (ATTN set)'},
 {'native_gate_join_bootev_session','hot join: the boot hold re-posts only the kept events whose source and class the session had due at T'},
 {'native_gate_join_hold_all_events','hot join: the boot hold keeps the due events of every class (with native_gate_join_bootev_session)'},
 {'native_gate_join_collide_busy','hot join: the saver declines a save with a collision at T (an applied OnCollisionOrder or a pending ObjectCollidedEvent) as busy (default off)'},
 {'native_gate_join_body_make','hot join: the IDs of physics bodies the session has and the joiner lacks at its admission go off the shared route when X4 makes them (BODY make)'},
 {'native_gate_join_grav_dead','hot join: the joiner radar lists keep the contacts destroyed before the join until the next scan (GRAVC dead)'},
 {'native_gate_join_hold_fire','hot join: the joiner weapons make no shot between the load and the admission (needs native_gate_weapon_fire_rng)'},
 {'native_gate_join_hold_bullets','hot join: the joiner bullets do not move between the load and the admission (needs native_gate_bullet_rng or native_gate_bullet_diag)'},
 {'native_gate_join_keep_stamps','hot join: the republication of the joiner first step leaves the navigation stamps the session did not write'},
 {'native_gate_join_mute_load_npcs','hot join: the joiner MD does not hear the NPC created events of its load before the admission'},
 {'native_gate_join_mute_mod_load','hot join: the scripts of the mods do not hear that a game was loaded while the joiner loads; the joiner alone loads'},
 {'native_gate_join_cue_ids','hot join: the joiner loaded MD cue instances take the runtime IDs the join save names (missions, offers)'},
 {'native_gate_join_shoot_far','hot join: SHOOT also writes the session last shot time where the joiner gun was reset by its load (class A)'},
 {'native_gate_join_shape_hold','hot join: every physics compound refreshed from the poses of the join step on every client and held for one step'},
 {'native_gate_join_traffic_watch','hot join: a joiner logs its traffic objects on for 12 ticks after its restart (diagnostic)'},
 {'native_gate_join_pord_drain','hot join: false declines a save at a T with queued Path orders as busy again (an A/B switch; unset = every session client applies them at the boundary after T, PORD drain)'},
 {'native_gate_join_sjob','hot join: false lets a save go ahead at a T with a pending steering path job (an A/B switch; busy = declined as busy; unset = the session releases the jobs after T, SJOB)'},
 {'native_gate_join_stnw','hot join: false leaves the containers float +0xa14 as the load set it (an A/B switch; unset = a joiner takes the session value on stations and ships, STNW; 1 stations only, 2 ships only)'},
 {'native_gate_join_avatar_tell','hot join: false lets a joiner tell the figures lift, follow and walk again at its first tick (an A/B switch; unset = only at the tell tick, a joiner takes the told state from the world it loaded)'},
 {'native_gate_join_viewm','hot join: false leaves the published motion of the view blocks out of the package and the joiner its own (an A/B switch; unset = the session motion at T rides along, VIEWM)'},
 {'native_gate_join_spoken','hot join: false leaves the lines that are spoken at T out of the package, so that the joiner ends each two steps after it (an A/B switch; unset = they end at everybody in the same step, SPOKEN)'},
 {'native_gate_speak_order','false: spoken lines that are due at one moment end in the order X4 keeps them in memory, another one on every PC (an A/B switch; unset = by their speakers shared IDs)'},
 {'native_gate_join_speakers','hot join: false leaves the notes of which player a speaker belongs to out of the package, so that every line in progress is player 1s at the joiner (an A/B switch; unset = the session table at T rides along, SPEAKERS)'},
 {'native_gate_join_plans','hot join: false leaves the places of the stations planned modules out of the package and the joiner those its load worked out of angles (an A/B switch; unset = the session places at T ride along, PLANS)'},
 {'native_gate_join_avdc','hot join: false leaves every avoidance cache as each client holds it at T+1 (an A/B switch; unset = every client refreshes them in step T+1, AVDC)'},
 {'native_gate_join_dockp','hot join: false leaves a docking ship DockPathBehaviour as the joiner load made it (an A/B switch; unset = UNDK carries the session state, DOCKP)'},
 {'native_gate_join_pk_attn','hot join: false leaves a rejoining slot rebuilt P_k and Computer at the attention level X4 gives new objects (an A/B switch; unset = the session level, PKAT)'},
 {'native_gate_join_mpp_admit','hot join: false leaves the missions-per-player table to the probe restore after T+1, as before 6 Dec (an A/B switch; unset = the admission restores it)'},
 {'native_gate_join_attn_arrive','hot join: with ATTN set, a level written up to 9 or more is made by SetAttention from the load level (the compound and nav helper of level 9)'},
 {'native_gate_join_attn_leave','hot join: with ATTN set, a level written down from 9 or more is made by SetAttention from the load level (the nav helper released as on the session)'},
 {'native_gate_join_attn_states','hot join: with ATTN set, SetAttention at the admission for every object whose per-level state is apart there and settled on the session, its allocations on the load list'},
 {'native_gate_join_gravn_extra','hot join: GRAVN keeps the joiner zone groups the session adds later in the neighbour lists (GRAVN extra)'},
 {'native_gate_join_shgr','hot join: a joiner takes the session shield recharge groups of docked ships its load restamps (SHGR)'},
 {'native_gate_join_ecos','hot join: a joiner takes the session economy schedules of stations and ships (ECOS)'},
 {'native_gate_join_rcnt','hot join: a joiner compares the created objects reference counts with the session (RCNT); report only'},
 {'native_gate_join_pend','hot join: a joiner takes the session pending view cache flags (PEND)'},
 {'native_gate_join_pctl','hot join: a joiner takes the session X4 PlayerController values at T (diagnostic)'},
 {'native_gate_join_viewf_bits','hot join VIEWF flag bits a joiner takes from the session (diagnostic; 0 off)'},
 {'native_gate_join_viewf_write','hot join VIEWF writes on a joiner (diagnostic; off: no flip after STOP)'},
 {'native_gate_join_shipyards','hot join shipyard capacity rows at these ticks (diagnostic)'},
 {'native_gate_join_refresh_builds','hot join: every station build state refreshed at T+1 on every client'},
 {'native_gate_join_shipyards_mask','hot join shipyard rows: which reads run (diagnostic)'},
 {'native_gate_event_rows','event rows'},
 {'native_gate_event_rows_from','event rows from this tick (the window of a hot joiner)'},
 {'native_gate_spawn_rng_rows','SPAWN_RNG rows in a play session (which job made which ship; diagnostic)'},
 {'native_gate_event_rng_rows','event RNG rows'},
 {'native_gate_script_rng_rows','script RNG rows'},
 {'native_gate_script_rng_rows_ticks','script RNG rows window'},
 {'native_gate_script_rng_rows_window','script RNG rows window'},
 {'native_gate_script_rng_natural','natural script RNG rows'},
 {'native_gate_script_rng_trace','script RNG trace rows (nested scopes, PCs, range bounds)'},
 {'native_gate_runtime_ids_rows','runtime ID rows'},
 {'native_gate_runtime_ids_removes','saved object removal rows'},
 {'native_gate_runtime_ids_limit','test: the runtime ID limit N slots past the load (the long-session notices, the save at 98 % and the stop within minutes)'},
 {'native_gate_world_controller_rows','WORLD_CONTROLLER rows (watched objects movement controllers, raw)'},
 {'native_gate_wreck_clock_rows','WRECK_CLOCK rows (a wreck pose read: time asked, thread clock, caller)'},
 {'native_gate_death_all_rows','DEATH_ALL_ROW rows (keyed deaths: time argument and thread clock)'},
 {'native_gate_runtime_ids_callers','runtime ID caller rows'},
 {'native_gate_runtime_ids_caller_stride','RUNTIME_IDS_CALLER rows every N ticks'},
 {'native_gate_log_rows','hosted: module status rows every 240 ticks, RUNTIME_IDS_CALLER every 1800 (the launcher sets it in a release hosted game); full: every row'},
 {'native_gate_log_cost','test: LOG_COST rows, what making and writing the status rows takes of their step'},
 {'native_gate_loadout_order_rows','LOADOUT rows'},
 {'native_gate_order_canon_rows','ORDER_CANON rows'},
 {'native_gate_pick_order_rows','PICK_ORDER rows'},
 {'native_gate_ui_lazy_rows','UI lazy rows'},
 {'native_gate_render_display_rows','render display rows'},
 {'native_gate_render_smooth_watch','RENDER_SMOOTH rows: which things on screen move in every drawn frame and which once a step (camera, zone, far, near, shots; read only)'},
 {'native_gate_render_foot_rows','the walk trace: a row per drawn frame (camera, figures, animations)'},
 {'native_gate_crowd_watch','CROWD_WATCH rows: what the crowd simulation of X4 does with the own stand-in figure while a script walks it (9.00 only; read only)'},
 {'native_gate_foot_predict_rows','FOOT_PREDICT_ROW rows: the own walk prediction per step (lag, lead, readiness, keys, error)'},
 {'native_gate_walk_smooth_rows','WALK_SMOOTH_ROW rows: the walking view per shown picture (both drawn times, the eye in its room, the mouse counters)'},
 {'native_gate_foot_look_now','with native_gate_foot_look_sum: the own walking view turned every frame by the look sent since the last record (client-local, off until proven)'},
 {'native_gate_foot_look_spread','with native_gate_foot_look_sum and foot prediction: spread each recorded turn over the local walking pictures for any slot (takes precedence over foot_look_now, off by default)'},
 {'native_gate_foot_look_script','a mouse look on foot per player: segments of look rates sent every frame through the path a person takes (test)'},
 {'native_gate_gravidar_watch','Gravidar contact watch'},
 {'native_gate_gravidar_digest','Gravidar digest rows (read only)'},
 {'native_gate_gravidar_digest_rows','Gravidar digest rows'},
 {'native_gate_gravidar_posts','Gravidar post rows (read only)'},
 {'native_gate_gravidar_posts_probe','Gravidar post probe rows of one unit and contact (read only)'},
 {'native_gate_motion_watch','motion watch'},
 {'native_gate_motion_watch_digest','motion watch digest'},
 {'native_gate_motion_watch_doors','motion watch doors'},
 {'native_gate_motion_watch_orders','motion watch orders'},
 {'native_gate_motion_watch_splines','motion watch splines'},
 {'native_gate_motion_watch_spline_every','motion watch: a spline row on every watched update'},
 {'native_gate_pilot_aim_script','gun aim per player: a scripted aim point and trigger for runs without people (test)'},
 {'native_gate_hud_marker_rows','HUD flight direction marker: a VELOCITY_MARK row (X4 log) for each of the first N frames it is placed in (drawn place, X4 step place, the lead error)'},
 {'native_gate_own_predict_hud_probe','own-ship prediction: a target projected with the simulated and the displayed camera (diagnostic rows)'},
 {'native_gate_own_solver','own ship flown ahead by X4s own solver on a private copy: measured (observe), drawn (present), both'},
 {'native_gate_pilot_cursor_script','a recorded mouse path per player, one entry a tick (test)'},
 {'native_gate_own_solver_near','own solver: up to N ships X4 flies, flown ahead on our own thread and measured (diagnostic)'},
 {'native_gate_own_solver_state','own solver: what X4 puts into its solver every step and the solver every N ticks, for offline replays (diagnostic)'},
 {'native_gate_own_throttle_rows','own throttle: an OWN_THROTTLE row every N ticks while the HUD shows what the simulation does not yet (diagnostic)'},
 {'native_gate_pilot_slots_registry','personal missions C1: the slot players in the component registry (diagnostic)'},
 {'native_gate_motion_watch_zones','motion watch zones'},
 {'native_gate_motion_watch_zones_xs','motion watch zones: the XS ships (real traffic) instead of S to XL'},
 {'native_gate_nav_cadence_watch','navigation cadence watch rows'},
 {'native_gate_physics_trace','physics trace'},
 {'native_gate_physics_trace_children','physics trace children'},
 {'native_gate_physics_trace_children_from','physics trace children start'},
 {'native_gate_physics_trace_from','physics trace start'},
 {'native_gate_physics_trace_saved','physics trace saved objects'},
 {'native_gate_step_trace','step trace'},
 {'native_gate_step_trace_ticks','step trace ticks'},
 {'native_gate_step_chain','step chain trace'},
 {'native_gate_trace_window','trace window'},
 {'native_gate_digest_parts','digest parts rows'},
 {'native_gate_coverage','code coverage'},
 {'native_gate_coverage_from','code coverage start'},
 {'native_gate_camera_probe','camera probe rows'},
 {'native_gate_view_points_mask','masks view points for measurement'},
 {'native_gate_phantom_players','phantom players: more view points on routes of ships, for measurement'},
 {'native_gate_fp_attack_capture','FP attack capture'},
 {'native_gate_fp_attack_watch','FP attack watch'},
 {'native_gate_fp_redirect_watch','FP redirect watch'},
 {'native_gate_fp_redirect_ticks','FP redirect rows'},
 {'native_gate_registry_md_trace','registry MD trace'},
 {'native_gate_creation_trace_schema','creation trace'},
 {'native_gate_pilot_capture','PILOT_STOCK_CAPTURE row per captured record (the record is captured without it)'},
 {'native_gate_flight_pose','FLIGHT_POSE row every N ticks: each slot ship heading, attitude, speed (own-controls checks)'},
 {'native_gate_pilot_observe_native','native channel observation rows'},
 {'native_gate_npc_diag','NPC rows'},
 {'native_gate_npc_lifecycle','NPC action rows'},
 {'native_gate_npc_pilot','NPC pilot watch'},
 {'native_gate_npc_trigger','NPC trigger rows'},
 {'native_gate_npc_finish','NPC finish rows'},
 {'native_gate_npc_provenance','NPC provenance rows'},
 {'native_gate_hybrid_back','test: the tick a native_gate_hybrid split ends at'},
 {'native_gate_hybrid','hybrid sectors: not yet correct (no handover; slice H1 under test)'},
}
-- Neither a feature default nor a diagnostic: fixtures, experiments, alternatives and cross-platform keys. {'key','why'}.
D.EXCLUDED={
 {'native_gate_far_rest','prototype, for its games: 1 a ship that idles in a sector no player is in stands still until its time is up, 2 a trader there that found no trade looks again half as often, 3 both, 0 takes a save setting back; not named: nothing is raised and X4 scripts act as before'},
 {'native_gate_far_rest_turns','native_gate_far_rest on and off in turns of N steps (600 or more; measurement)'},
 {'native_gate_frame_word','the step word keyed by (step, 7) when the UI move leaves, the camera refill held, + per-boundary digests (FRAME_WORD rows): off until proven live (18 Dec: the live splits of 0.27.2 suspected from per-PC draws of the UI on the simulation word); observe = the digests only; Windows only'},
 {'native_gate_move_samples','weapon Move scans only the occupied fixture slots (cut 5a): the Rust weapon module only; the release builds determinism/physics/weapon as C (modules.txt), whose gate.weapon has no move_samples command: off until that module is Rust'},
 {'native_gate_transfer_more','crew to another players ship: off until proven live (its MD does not find the chosen person); native_gate_transfer gives credits and ships, native_gate_transfer_stations stations'},
 {'native_gate_transfer_last','the gift of the ship a player started in or flew last: refused with its reason until its guns and its loss no longer hang on the giver; every other ship can be given'},
 {'native_gate_teleport_arrival_scene','eager scene creation at teleport for comparisons, off by default'},
 {'native_gate_friendly_passenger_teleport','own-companies passenger teleport onto another non-hostile player ship (walkable M/L/XL) without +27 Allied standing (off by default; refuses S-size ships and keeps pilot-seat control locked)'},
 {'native_gate_step_driver','UI Move step driver experiment (shadow or drive), off by default'},
 {'native_gate_ui_cap','cap full UI Moves with the step driver (1..120 Hz, at most one adjacent skip), off by default'},
 {'native_gate_cutscene_keep','load speed-up (cutscene video lengths kept for the process, ~1.4 s per load): off until the combined batch run proves it'},
 {'native_gate_probe_strings','probe row and pilot receipt assembly experiment (verify or fast), off by default'},
 {'native_gate_again','a second session in the same X4 from the gate DLL copy n (x4lan_gate_64_<n>.dll; test only, experiment E1a/E1b of norestart-1): off'},
 {'native_gate_again_foreign','with native_gate_again: this X4 made the universe of the host capture (X4MP_HOST_SAME_X4_KEEP=1): the runtime-ID arm restarts at the base when nothing up there is used (host-norestart-3): off, a launcher line only on that path'},
 {'native_gate_again_evict','with native_gate_again: objects of the first session still alive in the ID table taken out of it instead of refusing (test only, experiment E1a of norestart-3; not a fix): off'},
 {'native_gate_again_release','with native_gate_again: false keeps the session buffers of a finished copy at the start menu (gate.release frees them unless false; norestart-14): an opt-out, not a session line'},
 {'native_gate_again_release_players','with native_gate_again: the extra players of the first session released to X4 at the start menu after its teardown (test only, norestart-3): off'},
 {'native_gate_inplace_left','the continued games that can still load in these X4s (the launcher writes it in a resync-in-place game; the pages then say X4 stays open): words only, not a session default'},
 {'native_gate_cpu_core','a core of its own for the simulation thread (lockstep_cpu_home.h; wall-clock only): a candidate, off until measured in a session'},
 {'native_gate_gravidar_players','every player has its sector scanned in every radar pass, as X4 does for player 1 (lockstep_gravidar_players.h; every client alike): proven in sync, off until the other sectors cost less (6 Dec, a busy save: +1.3 ms a step)'},
 {'native_gate_test_privacy_ok','test of the privacy notice: the probe presses the OK of the start-menu notice (docs/X4-BUILDS.md)'},
 {'native_gate_cross_build','X4 builds play together (no X4_BUILD entry in the boot digest): only once a mixed-build census has shown them equal (docs/X4-BUILDS.md)'},
 {'native_gate_foot_avatar_landing','after a lift ride, check that the visible figure remains in the room its player entered'},
 {'native_gate_ui_exports','generic UI write guard (lockstep_ui_exports.h): opt-in beside native_gate_ui_guard (tools/build_soak_overlay.py --ui-guard)'},
 {'native_gate_ui_exports_block','generic UI write guard: the exports it refuses'},
 {'native_gate_ui_relay','generic UI write guard: exports relayed through the ffi section (--ui-relay)'},
 {'native_gate_ui_lua','generic UI write guard, Lua layer: opt-in beside native_gate_ui_guard'},
 {'native_gate_ui_lua_names','generic UI write guard, Lua layer: the globals it wraps'},
 {'native_gate_ui_lua_relay','generic UI write guard, Lua layer: globals relayed through the ffi section (--ui-relay)'},
 {'native_gate_missions','census scenario fixture (MD events at fixed ticks)'},
 {'native_gate_highway','census scenario fixture'},
 {'native_gate_highway_super','census scenario fixture'},
 {'native_gate_highway_target','census scenario fixture'},
 {'native_gate_player_tour','census fixture: warps the player every 60 ticks'},
 {'native_gate_big_war','stress fixture'},
 {'native_gate_big_spawn','stress fixture'},
 {'native_gate_bigbattle','stress fixture'},
 {'native_gate_battle_engage','false keeps the fixture battle calm (sandbox runs)'},
 {'native_gate_command_test','two-player fixture (protocol 2)'},
 {'native_gate_management_test','two-player fixture (protocol 2)'},
 {'native_gate_construction_test','two-player fixture (protocol 2)'},
 {'native_gate_docking_state','two-player fixture (protocol 2)'},
 {'native_gate_docking_shape_rng','two-player fixture (protocol 2)'},
 {'native_gate_docking_shape_refresh','two-player fixture (protocol 2)'},
 {'native_gate_creation_rng_schema','two-player fixture (protocol 2)'},
 {'native_gate_registry_creation_schema','two-player fixture (protocol 2)'},
 {'native_gate_pilot_stock_script','scripted controls for runs without people'},
 {'native_gate_settings_poke','control settings turned over on one client (test of the held settings)'},
 {'native_gate_pilot_local_script','scripted local keys for runs without people'},
 {'native_gate_ctl_flip_script','X4 own controller-active setter on one client at a tick, as a pad or mouse touch would (lockstep_ctl_setpoint.h; journal replays too)'},
 {'native_gate_ui_replay_script','scripted UI plan for runs without people'},
 {'native_gate_snapshot_no_fixture','a player session without a capture fixture (x4ls new-session): the battle sample has no fixture actors'},
 {'native_gate_ui_replay_console','test console: a Lua file of each client (a path with %d for the slot) run as a click while the session goes'},
 {'native_gate_ui_ffi_once','false: the build core asks for ffi again at every plot check, as until 0.29.6 (X4 then checks every engine call of the menus once more): an opt-out, not a session line'},
 {'native_gate_ui_build_script','scripted build plan for runs without people'},
 {'native_gate_ui_replay_fleet','test fleet handed to the player at the setup tick'},
 {'native_gate_ui_replay_min_hull','test protection of the slot ships'},
 {'native_gate_ui_trade_fund','test credits for the slot factions'},
 {'native_gate_ui_build_fund','test credits for the build families'},
 {'native_gate_player_settings_spawn','player settings spawn check (test)'},
 {'native_gate_hit_claims_script','Lua test carrier of hit claims'},
 {'native_gate_pilot_fire_slots','scripted fire schedule (test)'},
 {'native_gate_pilot_fire_stock','slots whose guns keep X4 own controllers: a stock reference in a --solo run (test)'},
 {'native_gate_path_deal','the pathing pass as dealt, every N steps, into a file beside the census records (diagnostic, 6 Dec)'},
 {'native_gate_border_census','what crosses a sector border between scripts, counted (diagnostic, 6 Dec)'},
 {'native_gate_test_desync','forced desync on one client (test: the automatic desync report)'},
 {'native_gate_pilot_predict','record prediction of wire/script runs: stock capture excludes it, own_predict replaces it'},
 {'native_gate_virtual_players','virtual players spikes (observe/construct)'},
 {'native_gate_player_orders','scripted player orders (wire runs; the UI replay orders family carries orders)'},
 {'native_gate_fork_save','non-blocking save (Linux gate only)'},
 {'native_gate_plot_debug','signals the debug cue of a plot at a tick, in the stock script or in the copy of a slot (plot copies tests)'},
 {'native_gate_save_every','every client saves the world every N ticks and plays on (Windows gate; set by build_play_overlay.py --save-every)'},
 {'native_gate_sector_saves','false: with owned sectors no save waits until they are handed over (test games; the save then has old orders in them); "home": an autosave has them handed over first, as a resync has (default: they stay, and their owners tell what the save lacks); "round": they stay for a resync, too'},
 {'native_gate_sector_open_saves','test games: every client saves 3 steps behind the opening of a sector, for the 1st step that opens one, the N+1st and so on, 12 at most; the saves (RUN/saves/openings) are for comparing alone, nobody can go on from them'},
 {'native_gate_sector_points','OFF until the owner says yes: players can use coordination points while sectors have owners, and the ships of one go on by a record, on every PC in the same step, about a second after the last has come (engine/perf/sector_owner/released.rs); without it their clicks are refused. The same for every PC. "x4" (test games): the clicks work and X4 releases by itself, each PC alone, to show the fault'},
 {'native_gate_sector_saves_quick','test games: so many steps after its press the first resync of a session is called off when no sector was handed over by then, else saved as it is (default 1200)'},
 {'native_gate_save_p1_foot','false: no save while player 1 is on foot (the rule before 7 Dec); default: such a save starts its session with player 1 walking'},
 {'native_gate_save_keep','periodic save: how many saves a client keeps in its profile (probe: 3)'},
 {'native_gate_save_gzip','opt-in: saves written by X4 without its compression and gzipped by the gate on several threads off the step into the same .xml.gz, only on a volume without a seek penalty with 8 GB free; on the second test PC (two clients on one disk) the hold grew from 3.07 to 3.46 s and a 4.3 s stall followed, so level 1 stays the default'},
 {'native_gate_save_raw','opt-in: saves written without X4 compression, gzipped by x4ls at low priority; the biggest worlds write ~1.6 GB per client and save, so level 1 (native_gate_save_level) is the default'},
 {'native_gate_join','hot join (lockstep_join.h): not live-tested yet (J1-J3, reports/LOCKSTEP-HOTJOIN-20261101.txt); set by the join tooling'},
 {'native_gate_play_mode','perf mode without observer rows and world pages: the census rows the live comparison reads go too'},
 {'native_gate_command_order','command order census key, not in the people stack'},
 {'native_gate_fp_redirect','Option B (mixed Windows/Linux): moves Windows to Linux order; the people stack does not run on the Linux gate yet'},
 {'native_gate_fp_redirect_solver','Option B (mixed Windows/Linux), needs native_gate_fp_redirect'},
 {'native_gate_fp_redirect_drones','Option B (mixed Windows/Linux), needs native_gate_fp_redirect'},
 {'native_gate_npc_rng','NPC RNG experiment (excluded by the keyed script RNG)'},
 {'native_gate_npc_deadline','NPC deadline experiment'},
 {'native_gate_ai_rng','excluded by the keyed script RNG'},
 {'native_gate_interrupt_rng','excluded by the keyed script RNG'},
 {'native_gate_travel_snapshot','parallel pathing jobs with a per-pass travel snapshot: the alternative to the default native_gate_travel_determinism (mutually exclusive)'},
 {'native_gate_nav_key','Linux gate only'},
 {'native_gate_warp_exit','Linux gate only: the gate exit sum in the Windows order (Windows is that order); a Linux default after a 0 W vs L census'},
 {'native_gate_flight_limits','Linux gate only: the engine parameters limit words with the hoisted reciprocal (Windows is that order)'},
 {'native_gate_ik_wrap','Linux gate only: a joint wrapped target as (t2 + value) - pi, the Windows order'},
 {'native_gate_ik_step','Linux gate only: the joints fixed-step divisions by 0.02 as Windows multiplications by 50'},
 {'native_gate_steer_roll','Linux gate only: the steering roll alignment divisions by the yaw limit as Windows multiplications by its reciprocal'},
 {'native_gate_weave_phase','Linux gate only: the weaving behaviours phase (t * pi) / n as Windows t * (pi / n)'},
 {'native_gate_contact_mass','Linux gate only: contact constraints effective masses summed in the order of the Windows build'},
 {'native_gate_pursuit_speed','Linux gate only: the pursuit speed factor ((c+1) * -0.8) / 1.5 + 1 as Windows 1 - (c+1) * 0.53333336'},
 {'native_gate_avoid_angle','Linux gate only: the obstacle avoidance angle divisions by pi and pi/2 as Windows multiplications by 1/pi and 2/pi'},
 {'native_gate_body_step_diag','Linux gate only: the fixture bodies before and after the Jolt step (diagnostic)'},
 {'native_gate_body1_mass','Linux gate only: a ship second body gets the empty-compound mass properties at creation (Windows value)'},
 {'native_gate_timer_resolution','timer experiment'},
 {'native_gate_tick_pace','unset = paced (false unpaces)'},
 {'native_gate_world_timing_fields','no reader in the probe (obsolete key)'},
 {'native_gate_creation_rng_manifest','two-player construction fixture'},
 {'native_gate_registry_origin_schema','registry origin trace (diagnostic fixture)'},
 {'native_gate_registry_origin_identity_schema','registry origin trace (diagnostic fixture)'},
 {'native_gate_npc_pilot_origin','NPC pilot rows (diagnostic)'},
 {'native_gate_npc_provenance_origin','NPC provenance rows (diagnostic)'},
 {'native_gate_shape_lifetimes','shape lifetime rows (diagnostic)'},
 {'native_gate_player_orders_capture','orders UI capture: excluded by the order block of piloting (one owner of the order menus)'},
 {'native_gate_parked','the own choice of one client, not a session key: a PC that only hosts draws no step (0) or one of every N (true: 30); x4ls play --parked-host'},
 {'native_gate_safe_pos_order','experiment: the GetSafePos solver boxes sorted at its entry (hot join long soak A/B pending)'},
 {'native_gate_tempzone_live','candidate default (Windows; with tempzone_order order): tempzone grants by the live zones, not the drawn view (mission sweep 23 Nov rid split); live run pending, no Linux twin'},
}
-- Settings of a feature with the probe's own value when absent (no session default needed). {'key','why'}.
D.TUNING={
 {'native_gate_stall_notice','tests only, off unless true: show who is busy during a long wait for a step permit'},
 {'native_gate_stall_echo','tests only, off unless true: show feedback for local clicks and menu keys during a wait (a window message hook)'},
 {'native_gate_path_parallel_order','the parallel pathing batches schedule: size (probe: largest first), forward or reverse (order tests)'},
 {'native_gate_nav_search_rate','nav search budget: steps a second of a search limit (gate: the built-in rate)'},
 {'native_gate_own_predict_horizon','own-ship prediction cap in ticks (probe: 10)'},
 {'native_gate_world_hash_spread_alternate','a second spread K in ticks: the census cycles published at odd multiples of the stride read over native_gate_world_hash_spread (the control, first), the even ones over this K; every client alike (a one-game measurement of the spread; probe: off)'},
 {'native_gate_row_detail','log detail (probe: release in play mode, full in test runs): release writes the rows of a frame in few calls and counts the PRESENT_RNG rows without shared IDs (the last 256 written before a stop); full writes every row at once'},
 {'native_gate_probe_lazy_parts','lazy DIGEST_PARTS hashing in the desync ring (probe: off; fast defers per-part SHA-256 until a desync record or explicit emit; verify compares lazy against eager and counts mismatches)'},
 {'native_gate_hud_marker','the HUD flight direction marker between two steps (probe: lead, carried on along its last step motion; glide: towards the step place, a step behind; step: as 0.26.5; false: X4 place once a step)'},
 {'native_gate_own_predict_tau','own-ship correction time constant (probe: 150 ms)'},
 {'native_gate_own_predict_stop','own-ship prediction: a ship that stops dead is drawn standing, no shaking view (probe: on; false: as before 6 Dec)'},
 {'native_gate_own_predict_turns','own-ship prediction: how a turn is drawn is chosen on turning steps, so straight flight does not change it (probe: on; false: as before 6 Dec)'},
 {'native_gate_pilot_fresh','the steering mouse is read again right before its report is sent (on; false: as before 6 Dec)'},
 {'native_gate_render_shots_bend','bullets: a shot at the own ship meets it where it is drawn, not behind it (probe: on; false: as before 6 Dec)'},
 {'native_gate_own_predict_zones','own-ship prediction: the lead kept over a zone border, no lurch back (probe: on; false: as before 6 Dec)'},
 {'native_gate_own_predict_smooth','own-ship prediction: the drawn speed does not jump when the prediction moves (probe: on; false: as before 6 Dec)'},
 {'native_gate_own_predict_ramp','own-ship prediction: the small correction of a step eased in over the pictures of the step, not shown at once at the step (probe: on; false: as before 9 Dec)'},
 {'native_gate_own_predict_suit','own-ship prediction in a space suit: lead (probe: drawn ahead like a ship, as before 10 Dec), off (no lead in a suit) or refit (the suit fitted on its own steps, the ship models kept for its return)'},
 {'native_gate_own_predict_others','own-ship prediction of the other stock slots (probe: on)'},
 {'native_gate_pilot_early','flight inputs applied in the step they arrive in, one step less input delay (the launcher sets it in adaptive sessions; X4LS_PILOT_EARLY=0 turns it off)'},
 {'native_gate_render_pacing','how the extra frames are capped and placed (gate: even; classic: as before 4 Dec, the A/B; frames: the midstep also on the PC that holds the session back, a measurement; front: even plus the midstep of the window in front on that PC while it is cheap, an option: it costs steps)'},
 {'native_gate_render_background_fps','the frame cap while the game window is not the foreground window (gate: 60)'},
 {'native_gate_render_wide','stage 3 beyond the camera zone (gate: far, the ships and bullets of the other zones of the sector within 30 km drawn moving between the steps, since 9 Dec; true: also the people of the own room and the own turrets; false: the camera zone only, as from 5 Dec)'},
 {'native_gate_render_clock','the display clock of every frame (gate: best, gap or a steady clock on the estimated presents with their measured lateness, whichever draws the more even motion on the real presents, scored all along; gap: anchored at each step, as before 9 Dec; smooth: one clock at the steps measured rate; auto: gap on time, smooth behind; steady: one clock at the tick rate); RENDER_PACE measures the drawn time per shown frame (best= the pick and both scores)'},
 {'native_gate_pilot_pad','device sampler pad (wire runs)'},
 {'native_gate_pilot_invert','device sampler axes (wire runs)'},
 {'native_gate_pilot_native_requests','native capture channels (capture source native)'},
 {'native_gate_pilot_predict_horizon','record prediction horizon (pilot_predict)'},
 {'native_gate_pilot_predict_tau','record prediction smoothing (pilot_predict)'},
 {'native_gate_pilot_predict_raw','record prediction raw rows (pilot_predict)'},
 {'native_gate_nav_octree_delay','nav octree deadline mode delay (probe: 30); with sector loading on it chooses that mode'},
 {'native_gate_nav_mesh_model','nav mesh async release model base:geom:tile:safety:kmin:kmax:sync:coalesce[:pair] (gate: built in)'},
 {'native_gate_player_orders_delay','player orders delay (probe: 3)'},
 {'native_gate_virtual_players_construct_tick','virtual players construct tick (probe: 20)'},
 {'native_gate_start_time','fixed-tick boot start (not the snapshot boot)'},
 {'native_gate_chat_name','this client name in the chat (probe: Player K, or the name /name kept in this profile)'},
 {'native_gate_chat_keys','this client chat keys: a list of X4 keycode names, characters or virtual keys (launcher chatkeys.py: the player choice, else / and \\, keys the player own controls bind swapped; probe: / and \\, or the keys /chatkey kept in this profile)'},
 {'native_gate_chat_color','the colour this PC player chose on the settings page (launcher chatlook.py; a name of K.PLAYER_PALETTE): asked for at the start as with /color; presentation only'},
 {'native_gate_chat_switched','the chat keys the launcher swapped for this player (a list of {key=<X4 keycode name>, action=<X4 action id>}: one start line says so)'},
 {'native_gate_chat_told','one line of the launcher for the own player of this PC in the chat, once for an id: {id=<any>, text=<English>} (framegen.py: the frame generation of X4 on a Linux PC; presentation only)'},
 {'native_gate_resync_by_itself','false on the PC of a host who switched the resync by itself off (X4MP_RESYNC_BY_ITSELF=0): this X4 words of a game out of sync leave it out; presentation only'},
 {'native_gate_not_here','the places nobody sits in as this session begins, a list of slots (launcher nothere.py): the chat says nothing of them; presentation only'},
 {'native_gate_chat_again','this round goes on with a game this PC was in (a Resync, a restart, a friend who came: launcher netlobby.again_line): the colour its player had goes before a new player wish for it (/color)'},
 {'native_gate_nametags','floating Minecraft-style player nametags above remote ships and walking avatars, and in the lists of the map (default on; false disables, /nametags toggles live; presentation only)'},
 {'native_gate_join_capture_threads','a join saver: worker threads of the world side table capture (gate: half the processors, at most 8; 0: all on the main thread)'},
 {'native_gate_join_save_level','a join saver: X4 compresses the join save at this deflate level (1..9); unset/0, the default: X4 writes it raw and the writer thread gzips it (run d8, 5 Dec: 2.07 s against 2.81 s at level 1, a third smaller)'},
}
-- The keys a session config supplies itself (no default).
D.SESSION={'native_gate_test','native_gate_clients','native_gate_player_identity_plan','native_gate_relay_host','native_gate_arm_timeout_ms','native_gate_first_wait_ms',
 'native_gate_arm_at','native_gate_story','native_gate_plot_first','native_gate_plot_ready','native_gate_milestones','native_gate_continue','native_gate_plot_owned',
 'native_gate_left_out','native_gate_input_priority','native_gate_defaults','native_gate_seta_skip','native_gate_server_slot','native_gate_late_slots',
 'native_gate_play_resync','native_gate_play_restart','native_gate_webmap_log','native_gate_start_catalog','native_gate_sector_owner'}
-- Stop reasons the probe names in its info line (docs/LOCKSTEP-REGISTRY.txt, section 4; tests check them).
D.STOP_REASONS={[1]='the relay stopped the session',[2]='not the main thread or loading at start',[3]='load or state mismatch',
 [4]='dt or report tick error',[5]='clock drift',[6]='window closed',[7]='relay timeout',[8]='socket error',[10]='start refused',
 [11]='image verify',[26]='boot timeout',[56]='local proposal differs',[100]='mass traffic',[101]='pilot prediction',[102]='lookahead ahead',
 [103]='lookahead conflict',[104]='peer mismatch',[105]='Linux gate: unported option',[106]='wire crypto: invalid datagram',
 [107]='wire crypto: handshake',[108]='peer equivocation',[110]='spawn RNG',[111]='hit claims',[112]='pilot fire',[113]='pilot native',[114]='adaptive forward',[115]='adaptive forward twice',
 [120]='speech time',[121]='Gravidar deadlines',[130]='runtime IDs',[131]='command order',[132]='weapon fire',[133]='physics trace',
 [134]='body order (removed)',[135]='shape order',[136]='engine RNG',[137]='nav octree',[138]='camera anchor (removed)',[139]='speak timer',[140]='ship sound',
 [141]='draw watch (removed)',[142]='player timer',[143]='warp RNG',[144]='tempzone order',[145]='transition rows (removed)',[146]='warp exit',[147]='userdata view',[150]='Gravidar wide',
 [151]='event RNG',[152]='build RNG',[153]='UI cargo (removed)',[154]='supply rows',[155]='pilot stock',[156]='portable math',[157]='exact reciprocal',
 [158]='fp environment',[159]='decimal reader',[160]='virtual players',[161]='pilot slots',[162]='pilot present',[163]='pilot death',
 [164]='UI replay',[165]='region camera',[166]='region camera (mining)',[167]='region camera (xs)',[168]='region camera (probe)',
 [169]='region camera (highway rows)',[170]='UI lazy',[171]='supply wants',[172]='loadout order',[173]='order canon',[174]='pick order',
 [175]='macro arena',[176]='path budget',[177]='economy load',[128]='load keys',[127]='load steer',[178]='cutscene ready',[179]='fp redirect',[180]='path transforms',
 [181]='body pose',[182]='render frames',[183]='render display',[184]='own-ship prediction',[185]='on foot',[186]='nav mesh',
 [187]='hybrid sectors',[188]='character play',[189]='flight limits',[190]='adaptive plan',[191]='adaptive source',[192]='adaptive quiet',[193]='adaptive dropped',[194]='adaptive pilot',[195]='UI write guard',[196]='speech clock',[197]='safe pos order',[198]='nav refresh watch',[199]='spline calc watch',[247]='fpc base',[264]='fpc seat',[265]='talk look',[266]='slot walk',[277]='UI half',[243]='SETA',[252]='nav search',[253]='hazard check',[254]='solver init',[255]='map specs',[204]='body1 mass',[205]='body step',[206]='impulse',[207]='impulse',[208]='ik step',[209]='ik wrap',[210]='steer roll',[212]='avoid angle',[213]='pursuit speed',[216]='weave phase',[211]='shape refresh',[219]='contact orient',[221]='player sound',[223]='player sound context',[224]='worker layout',[222]='pilot teleport',[225]='pilot helm',[226]='pilot chair',[230]='render radar',[231]='render shots',[234]='render foot',[240]='player attack',[241]='render midstep',[242]='path parallel',[244]='ui frames',[245]='parked host',[232]='tick rate',[269]='cache prefetch',[270]='holo step frames',[271]='local pose'}

local function on(v) return v~=nil and v~=false end
-- Keys outside D.ON that only mean something with the extra frames: off on a parked host as well (D.apply).
D.PARKED_OFF={'native_gate_render_clock','native_gate_render_clock_test','native_gate_render_display_rows','native_gate_render_foot_rows'}
-- Client-local / presentation / diagnostic / OS-perf keys in D.ON: never affect simulation state or world hash on any OS,
-- so they are omitted from R.stack (DEFAULTS_STACK) and never cause tick-0 mismatches between Native Linux and Windows/Proton.
D.CLIENT_LOCAL={
 'native_gate_crash_note','native_gate_step_watch','native_gate_world_record','native_gate_damage_ring','native_gate_desync_rings','native_gate_script_draws','native_gate_desync_record','native_gate_split_sides',
 'native_gate_cpu_home','native_gate_full_speed','native_gate_path_det_fast','native_gate_path_parallel','native_gate_path_lean','native_gate_path_stamp',
 'native_gate_path_pass','native_gate_gravidar_scanned','native_gate_field_scan','native_gate_quiet_cells','native_gate_scope_flags','native_gate_physics_calls',
 'native_gate_traffic_signal','native_gate_radar_walk','native_gate_radar_warm','native_gate_texture_find','native_gate_cache_prefetch','native_gate_holo_steponly',
 'native_gate_pose_local','native_gate_picture_limit','native_gate_framegen_left','native_gate_held_sound','native_gate_call_open',
 'native_gate_render_radar','native_gate_render_radar_bars','native_gate_own_predict','native_gate_own_predict_rows','native_gate_own_predict_hud',
 'native_gate_own_throttle','native_gate_render_ahead','native_gate_pilot_aim_present','native_gate_hud_weapons','native_gate_head_own',
 'native_gate_head_own_teleport','native_gate_pilot_present_walk_hud','native_gate_pilot_present_walk_camera','native_gate_pilot_present_seat_camera',
 'native_gate_pilot_present_hud_zone','native_gate_pilot_present_transit',
 'native_gate_local_audio','native_gate_attack_alert','native_gate_scene_bar',
}
-- Platform-equivalent keys in D.ON: provided via gate DLL hooks on Windows/Proton and via LD_PRELOAD=libx4mp_portable_math.so,
-- SysV ABI MXCSR=0x1f80, and gate_script_rng.h own entries on Native Linux. Omitted from R.stack in mixed-platform sessions
-- (when native_gate_fp_redirect is armed); kept in R.stack for same-platform Windows-to-Windows sessions.
D.PLATFORM_EQUIV={
 'native_gate_portable_math','native_gate_exact_reciprocal','native_gate_decimal','native_gate_fp_env','native_gate_nested_actions',
}
local CLIENT_LOCAL_SET={}
for _,k in ipairs(D.CLIENT_LOCAL) do CLIENT_LOCAL_SET[k]=true end
local PLATFORM_EQUIV_SET={}
for _,k in ipairs(D.PLATFORM_EQUIV) do PLATFORM_EQUIV_SET[k]=true end
local function copy(v)
 if type(v)~='table' then return v end
 local out={}
 for k,x in pairs(v) do out[k]=copy(x) end
 return out
end
-- The plan's slot ships, or nil and why.
local function plan_ships(cfg)
 local plan=cfg.native_gate_player_identity_plan
 if type(plan)~='table' or type(plan.slots)~='table' or #plan.slots<1 then return nil,'needs native_gate_player_identity_plan with slots' end
 local ships={}
 for k,slot in ipairs(plan.slots) do
  local ship=type(slot)=='table' and slot.ship
  if type(ship)~='string' or not ship:match('^[0-9a-f]+$') or #ship~=16 then return nil,'plan slot '..k..' has no saved ship (created ships cannot be piloted yet)' end
  ships[k]=ship
 end
 return ships
end
D.DERIVE={}
D.DERIVE['@plan_ships']=function(cfg) return plan_ships(cfg) end
D.DERIVE['@plan_stock']=function(cfg)
 local ships,why=plan_ships(cfg);if not ships then return nil,why end
 local out={};for k=1,#ships do out[k]='stock' end;return out
end
D.DERIVE['@plan_nodevice']=function(cfg)
 local ships,why=plan_ships(cfg);if not ships then return nil,why end
 local out={};for k=1,#ships do out[k]=false end;return out
end
-- The window opens after the identity is folded in (setup tick + K.FOLD_LAG 10 + 5, players.py) and not before 40.
D.DERIVE['@plan_window']=function(cfg)
 local plan=cfg.native_gate_player_identity_plan
 local tick=type(plan)=='table' and type(plan.tick)=='number' and plan.tick or 20
 return {math.max(40,tick+16),72000}
end
-- Every family whose prerequisites hold; a dropped family is reported (R.skipped) by the caller through `drop`.
D.DERIVE['@families']=function(cfg,R,drop)
 local guard=cfg.native_gate_ui_guard
 local guard_off=R.off.native_gate_ui_guard
 local groups={}
 if type(guard)=='table' then for _,g in ipairs(guard) do groups[g]=true end end
 local out={}
 for _,name in ipairs(D.FAMILIES) do
  local need,why=D.FAMILY_NEEDS[name]
  if need=='native_gate_pilot_fire' and not on(cfg.native_gate_pilot_fire) then why='needs native_gate_pilot_fire (off)'
  elseif need and need:sub(1,5)=='guard' then
   if guard_off then why='needs native_gate_ui_guard (off)'
   elseif type(guard)=='table' and need~='guard' and not groups[need:sub(7)] then why='needs native_gate_ui_guard with the '..need:sub(7)..' group'
   end
  end
  if why then drop('native_gate_ui_replay:'..name,why) else out[#out+1]=name end
 end
 return out
end

-- A session: native_gate_test with a slot pN, a port and a token.
function D.session(cfg)
 return type(cfg)=='table' and on(cfg.native_gate_test) and type(cfg.slot)=='string' and cfg.slot:match('^p%d+$')~=nil and
  cfg.port~=nil and cfg.port~='' and type(cfg.token)=='string' and cfg.token~=''
end
local CONDITIONS={
 ['@wire3']={function(cfg) return type(cfg.native_gate_clients)=='number' end,'needs the protocol 3 input wire (native_gate_clients)'},
 ['@plan']={function(cfg) return type(cfg.native_gate_player_identity_plan)=='table' end,'needs native_gate_player_identity_plan'},
 ['@fixed']={function(cfg) return cfg.native_gate_lookahead~='adaptive' end,'protocol 5 (native_gate_lookahead=adaptive) excludes it'},
}
-- nil when every token of needs holds, else the first reason.
function D.unmet(cfg,needs)
 for token in needs:gmatch('%S+') do
  local c=CONDITIONS[token]
  if c then
   if not c[1](cfg) then return c[2] end
  elseif token:sub(1,1)=='!' then
   local key=token:sub(2)
   if on(cfg[key]) then return 'excluded by '..key..' (on)'..(D.CONFLICTS[key] and ': '..D.CONFLICTS[key] or '') end
  else
   local key,op,want=token:match('^([%w_]+)([=~]?)(.*)$')
   local v=cfg[key]
   if not on(v) then return 'needs '..key..' (off)' end
   if op=='=' and tostring(v)~=want then return 'needs '..key..'='..want..' (is '..tostring(v)..')' end
   if op=='~' then
    local found=false
    if type(v)=='table' then for _,x in ipairs(v) do found=found or x==want end end
    if not found then return 'needs '..key..' with '..want end
   end
  end
 end
 return nil
end
-- Canonical text of a value (the stack digest): tables in index then key order.
local function canon(v)
 if type(v)~='table' then return type(v)=='string' and string.format('%q',v) or tostring(v) end
 local parts,keys={},{}
 for i=1,#v do parts[#parts+1]=canon(v[i]) end
 for k in pairs(v) do if type(k)~='number' or k<1 or k>#v or k%1~=0 then keys[#keys+1]=tostring(k) end end
 table.sort(keys)
 for _,k in ipairs(keys) do parts[#parts+1]=k..'='..canon(v[k]) end
 return '{'..table.concat(parts,',')..'}'
end
D.canon=canon
-- Applies the defaults to cfg once. Returns the report (nil without native_gate_test):
--   R.bare (native_gate_defaults=false), R.applied/R.explicit/R.offlist/R.skipped ({key,why}), R.errors (refusals), R.stack.
function D.apply(cfg)
 if type(cfg)~='table' or not on(cfg.native_gate_test) then return nil end
 if type(cfg._native_gate_defaults)=='table' then return cfg._native_gate_defaults end
 local R={version=D.VERSION,applied={},explicit={},offlist={},off={},skipped={},errors={}}
 cfg._native_gate_defaults=R
 -- native_gate_parked = {slot=K,every=N}: the launcher's line (X4LS_PARKED) or an overlay's, the same on every client;
 -- only client K is parked (every: the steps per drawn frame, 0 none; absent: 30).
 if type(cfg.native_gate_parked)=='table' then
  local p=cfg.native_gate_parked
  if type(p.slot)~='number' or (p.every~=nil and type(p.every)~='number') then
   R.errors[#R.errors+1]='native_gate_parked must be true, the steps per drawn frame or {slot=K,every=N}'
   return R
  end
  cfg._seta_parked_slot=p.slot   -- every client: that slot never votes SETA (session/seta.h, native_gate_probe.lua)
  if cfg.slot=='p'..tostring(p.slot) then cfg.native_gate_parked=p.every or true else cfg.native_gate_parked=nil end
 end
 if cfg.native_gate_defaults==false then R.bare=true;return R end
 if cfg.native_gate_defaults~=nil and cfg.native_gate_defaults~=true and cfg.native_gate_defaults~=D.VERSION then
  R.errors[#R.errors+1]='native_gate_defaults must be false (the bare gate), true or '..D.VERSION
  return R
 end
 if not D.session(cfg) then
  R.errors[#R.errors+1]='native_gate_test without a lockstep session: slot pN, port and token are required'
  return R
 end
 -- Explicit off: false or 'off' leaves the key absent (absent = off for every gate key).
 for _,e in ipairs(D.ON) do
  local v=cfg[e[1]]
  if v==false or v=='off' then cfg[e[1]]=nil;R.off[e[1]]=true;R.offlist[#R.offlist+1]=e[1] end
 end
 local function drop(key,why,feature) R.skipped[#R.skipped+1]={key,why,feature} end
 for _,e in ipairs(D.ON) do
  local key,value,needs=e[1],e[2],e[3]
  if R.off[key] then
   -- the session turned it off
  elseif cfg[key]~=nil then
   R.explicit[#R.explicit+1]=key
  else
   local why=D.unmet(cfg,needs)
   if not why and type(value)=='string' and value:sub(1,1)=='@' then
    if value=='@credential' then why='no credential in the session config (native_gate_wire_crypto = x4c1:...; relay --wire-crypto): the relay path is plain UDP with the shared token'
    elseif value=='@configured' then why='not configured (an opt-in of every PC and the relay)'
    else
     local derive=assert(D.DERIVE[value],'unknown derived default '..value)
     value,why=derive(cfg,R,drop)
    end
   end
   if why then drop(key,why,e[4])
   elseif value~=nil then cfg[key]=copy(value);R.applied[#R.applied+1]=key end
  end
 end
 -- Explicit combinations the relay or the gate refuses: stop before the boot.
 if on(cfg.native_gate_wire_crypto) and cfg.native_gate_lookahead=='adaptive' then
  R.errors[#R.errors+1]='native_gate_wire_crypto covers protocols 3 and 4; native_gate_lookahead=adaptive is protocol 5 (the relay refuses both)'
 end
 if on(cfg.native_gate_wire_crypto) and on(cfg.native_gate_peer_window) then
  R.errors[#R.errors+1]='native_gate_peer_window with native_gate_wire_crypto: '..D.CONFLICTS.native_gate_wire_crypto
 end
 -- The stack every client must run alike: its digest joins the boot data (a client with another stack stops at tick 0).
 -- Client-local presentation/perf/diagnostic keys (D.CLIENT_LOCAL) and, in mixed-platform sessions (native_gate_fp_redirect),
 -- platform-equivalent hooks (D.PLATFORM_EQUIV) are excluded so Native Linux hosts and Windows/Proton clients agree at tick 0.
 local mixed=on(cfg.native_gate_fp_redirect)
 local parts={'DEFAULTS_STACK_'..D.VERSION}
 for _,e in ipairs(D.ON) do
  local key=e[1]
  if not CLIENT_LOCAL_SET[key] and not (mixed and PLATFORM_EQUIV_SET[key]) then
   local v=cfg[key]
   if key=='native_gate_wire_crypto' then v=on(v) and 'set' or nil end   -- a per-slot secret: only whether it is on
   parts[#parts+1]=key..'='..(v==nil and 'off' or canon(v))
  end
 end
 R.stack=table.concat(parts,';')
 -- A parked host (native_gate_parked, this client's own choice; presentation/render/parked.h) draws no extra frames: the render-only
 -- frames and every key that needs them leave this client's configuration here, after the stack's digest, so the session's
 -- stack is the same with or without a parked host (they are display only; the simulation keys all stay).
 if on(cfg.native_gate_parked) then
  local gone={native_gate_render_fps=true}
  repeat
   local more=false
   for _,e in ipairs(D.ON) do
    if not gone[e[1]] then
     for token in e[3]:gmatch('%S+') do
      local key=token:match('^([%w_]+)')
      if key and gone[key] then gone[e[1]]=true;more=true;break end
     end
    end
   end
  until not more
  R.parked={}
  for _,e in ipairs(D.ON) do if gone[e[1]] and cfg[e[1]]~=nil then cfg[e[1]]=nil;R.parked[#R.parked+1]=e[1] end end
  for _,key in ipairs(D.PARKED_OFF) do if cfg[key]~=nil then cfg[key]=nil;R.parked[#R.parked+1]=key end end
 end
 return R
end

-- Loud output. D.log(text): one NATIVE_GATE row; D.notice(text): the same, as a NOTICE_LOG row (no screen: below).
D.pending={}
function D.log(text) DebugError('[X4LAN] NATIVE_GATE '..text) end
-- NO BANNERS (owner 19 Dec 2026 12:10: 'no banners none at all going forward regardless of game status we have a log
-- for a reason'): THE single choke point of the mod's screen notices is LOG-ONLY. D.notice writes the text as a
-- NOTICE_LOG row and puts nothing on the screen; nothing is pending. A player hears of something only when it is
-- ABSOLUTELY URGENT, by ONE chat line: X4LAN_CHAT.urgent(kind,text) (native_gate_chat.lua, one line per kind per 60 s).
-- tests/test_no_banners.py fails on any screen-notice call of ours outside this file's log-only path.
function D.notice(text)
 D.log('NOTICE_LOG text='..tostring(text))
 return false
end
function D.flush_notices() D.pending={} end
-- ABSOLUTELY URGENT only (the session ending or not starting, a save the player asked for that failed): the NOTICE_LOG row
-- and ONE chat line per kind per 60 s when the chat runs (X4LAN_CHAT.urgent); else the row alone.
function D.urgent(kind,text)
 D.notice(text)
 local chat=X4LAN_CHAT
 if type(chat)=='table' and type(chat.urgent)=='function' then pcall(chat.urgent,kind,text) end
end
-- An ERROR row and an info line: the shared form of every refusal, skipped default and degraded path.
function D.loud(kind,text,notice)
 D.log('ERROR '..kind..' '..text)
 if notice~=false then D.notice(notice or (kind:lower():gsub('_',' ')..': '..text)) end
end
-- The report as rows: what is on, what the session set or turned off, every skip (loud), refusals (raised).
function D.announce(R)
 if not R then return end
 if R.bare then
  D.log('DEFAULTS_OFF native_gate_defaults=false: the bare gate, every feature key as configured (absent = off)')
  return
 end
 if #R.errors>0 then
  for _,why in ipairs(R.errors) do D.loud('DEFAULTS_REFUSED',why,false) end
  D.notice('the session did not start - '..R.errors[1])
  error('defaults refused: '..table.concat(R.errors,'; '),0)
 end
 D.log('DEFAULTS version='..R.version..' applied='..#R.applied..' explicit='..#R.explicit..' off='..#R.offlist..' skipped='..#R.skipped)
 if R.parked then D.log('DEFAULTS_PARKED off='..#R.parked..' keys='..table.concat(R.parked,',')) end
 local function rows(head,list)
  local line={}
  for _,key in ipairs(list) do
   line[#line+1]=(key:gsub('^native_gate_',''))
   if #table.concat(line,',')>1500 then D.log(head..' keys='..table.concat(line,','));line={} end
  end
  if #line>0 then D.log(head..' keys='..table.concat(line,',')) end
 end
 rows('DEFAULTS_APPLIED',R.applied)
 if #R.explicit>0 then rows('DEFAULTS_EXPLICIT',R.explicit) end
 if #R.offlist>0 then rows('DEFAULTS_EXPLICIT_OFF',R.offlist) end
 -- Which skipped defaults are normal in every game (marked quiet=1 in their log row). An opt-in nobody
 -- configured (the peer window of a one-PC or relay session) and the keys that only follow it are normal: log rows only.
 local quiet={}
 for _,s in ipairs(R.skipped) do
  -- also what every player's game leaves off by design (29 Nov: the hosted games of the rk22 kit all showed "2 default
  -- features are off"): wire crypto without a credential (an opt-in of the relay; NETPLAY.md: the launcher never starts
  -- the relay with --wire-crypto) and the adaptive window's bound while the session keeps the fixed window (the
  -- default: render frames, own-ship prediction and wire crypto need it)
  if s[2]:find('^not configured') or s[2]:find('^no credential') or s[2]:find('needs native_gate_lookahead=adaptive ',1,true)==1 then
   quiet[s[1]]=true
  end
 end
 -- No in-game line for skipped defaults any more (the owner, 9 Dec: no default-features banner at a game's start, asked
 -- several times): a player cannot act on it. Every skipped default keeps its DEFAULT_SKIPPED row in the log; the quiet
 -- table above only marks which of them are normal in every game.
 for _,s in ipairs(R.skipped) do
  D.loud('DEFAULT_SKIPPED','key='..s[1]..' why='..s[2]..(s[3] and ' feature='..s[3] or '')..(quiet[s[1]] and ' quiet=1' or ''),false)
 end
end

-- Degraded paths in module statuses: a counter of WATCH that grows is an ERROR row (every growth), in the log only. The in-game
-- info line it also showed is gone (user, 3 Nov): the counters seen in every session (build rng fallback, find order unmapped,
-- created identities macro_unknown) are deterministic paths the census confirms equal, and a player cannot act on them.
-- load_skipped (CREATED_IDENTITIES): the load made more objects than the gate notes, so none of the load-created ones has an
-- identity and their random draws are not keyed (16 Nov: the clients parted from tick 23).
-- table_full (SCRIPT_RNG and the other per-tick key tables): a scope that found its table full draws from the shared word.
-- pending_evicted (TEMPZONE_ORDER): a region cell zone left the table of zones not active yet, so a second generation of that
-- cell makes it again on the client whose region thread asks early (take mine1, 27 Nov: 24 zones twice on one client).
-- started_outside (REGION_PASS, native_gate_region_pass_start): a region pass began while the gate held the task's ready
-- byte, so not from the gate's join: a pass the other clients do not run at that moment.
D.WATCH={failures=true,unmapped=true,fallback=true,unknown=true,unsupported=true,refused=true,swap_refused=true,lost=true,torn=true,load_skipped=true,
 table_full=true,pending_evicted=true,started_outside=true}
D.WATCH_SUFFIX={'_failures','_unmapped','_refused','_unknown'}
-- Not degraded, whatever the name: GRAVIDAR_WIDE's 'unmapped' of gates before 4 Dec is the zones without a portable identity in
-- the radar's zone lists (the region thread's cell zones around a player in a field), added again at every step. In the user's
-- 60 Hz game it made an ERROR row a second (+6,600) from the moment the player flew into a field. Newer gates call it 'unnamed'
-- (the sum) and 'unnamed_now' (the level); the status row keeps both for a comparison between the clients.
-- PERF_ENGINE's octs_refused (PERF_MODULES' in a game whose sectors have owners, PERF_REST's until 0556): shapes our octree store did not take (2 of 291 in a 28-minute game, on both PCs alike); X4 builds
-- those itself at the agreed step, as it always did. octs_apart, a wrong one, is no such count.
D.WATCH_NOT={['GRAVIDAR_WIDE unmapped']=true,['PERF_ENGINE octs_refused']=true,['PERF_REST octs_refused']=true,['PERF_MODULES octs_refused']=true}
-- 'lua=a/b/c/d' composites of the UI families (native_gate_ui_replay_core.lua): the names of their parts.
D.WATCH_LUA={UI_TRADE_STATUS={'captured','applied','skipped','refused'},UI_FACTION_STATUS={'applied','skipped','parts','dropped','refused'}}
D.WATCH_LUA_ON={skipped=true,dropped=true,refused=true}
-- Asked for every key=number field of every status row (~3,000 a status tick): the answer per field name is kept, so each name's
-- suffix tests (a new string each) run once a session instead of at every status tick of the MoveWorker's step.
local watched_names={}
local function watched(name)
 local known=watched_names[name]
 if known~=nil then return known end
 known=D.WATCH[name]==true
 if not known then for _,suffix in ipairs(D.WATCH_SUFFIX) do if name:sub(-#suffix)==suffix then known=true;break end end end
 watched_names[name]=known
 return known
end
function D.watcher()
 local W={last={}}
 -- status: the row's name (e.g. 'RUNTIME_IDS'), tick, text (key=value pairs); returns the loud events.
 function W.line(status,tick,text)
  local events={}
  local function counter(name,value)
   local id=status..' '..name
   if D.WATCH_NOT[id] then return end
   local before=W.last[id]
   W.last[id]=value
   if value>(before or 0) then
    local row='status='..status..' '..name..'='..value..' (+'..(value-(before or 0))..') tick='..tostring(tick)
    D.loud('DEGRADED',row,false)
    events[#events+1]=row
   end
  end
  for name,value in tostring(text):gmatch('([%a_][%w_]*)=(%d+)') do
   if watched(name) then counter(name,tonumber(value)) end
  end
  local parts=D.WATCH_LUA[status]
  local lua=parts and tostring(text):match(' lua=([%d/]+)')
  if lua then
   local i=0
   for value in lua:gmatch('%d+') do
    i=i+1
    if parts[i] and D.WATCH_LUA_ON[parts[i]] then counter('lua_'..parts[i],tonumber(value)) end
   end
  end
  return events
 end
 return W
end
-- The info line of a stop: the reason by name (D.STOP_REASONS) and the module's why when it has one. rows_only: the rows
-- alone (the probe's in-session page says it in plain words: native_gate_probe.lua, mp_menu's session end).
function D.stop_notice(reason,why,rows_only)
 reason=tonumber(reason) or 0
 local name=D.STOP_REASONS[reason] or 'reason '..reason
 if reason<=1 then
  D.log('STOP_NOTICE reason=1 the relay ended the session (its tick limit or a mismatch: see the relay report)')
  if not rows_only then D.urgent('session_end','the session ended (the relay stopped it)') end
 else
  D.loud('SESSION_STOPPED','reason='..reason..' ('..name..')'..(why and ' why='..why or ''),false)
  if not rows_only then D.urgent('session_end','the session stopped - '..name..(why and ' ('..why..')' or '')..' - see the log') end
 end
end

X4LAN_NATIVE_GATE_DEFAULTS=D
-- Applied while loading (before the adapters that read X4LAN_CONFIG); the probe announces the report.
if X4LAN_CONFIG and on(X4LAN_CONFIG.native_gate_test) then D.apply(X4LAN_CONFIG) end
