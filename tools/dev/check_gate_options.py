"""Check a native gate config's boot option bits against lua_boot's dependency rules.

The gate refuses a start with code 10 when an option bit lacks a prerequisite
bit. This recomputes the bit mask exactly as native_gate_probe.lua does and
evaluates every rule in core/gate.c's lua_boot offline, so an overlay can
be checked before two X4 instances are launched. Options the probe arms after
the boot (not boot bits) are checked against the probe's own prerequisites.

A session config (native_gate_test with slot, port and token) is checked with its session defaults applied
(tools/dev/native_gate_defaults.lua through native_gate_defaults.py): an empty session config is the full default
stack; native_gate_defaults = false checks the bare config.
"""
import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_defaults as defaults   # noqa: E402
import native_format   # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
NAMED = {'REQUEST_OPTION': 1 << 52, 'SOLVER_OPTION': 1 << 50, 'REGISTRY_MD_BIT': 1 << 51}


_OPTION_BITS_CACHE = None
_RULES_CACHE = None


def option_bits():
    global _OPTION_BITS_CACHE
    if _OPTION_BITS_CACHE is not None:
        return _OPTION_BITS_CACHE
    probe = (ROOT/'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
    block = probe[probe.index('local options=(cfg.native_gate_serial_pathing'):probe.index('-- Before start/boot; a reloaded UI repeats the identical configuration.')]
    _OPTION_BITS_CACHE = [(k, int(v)) for k, v in re.findall(r'cfg\.(native_gate_\w+) and (\d+)', block)]
    return _OPTION_BITS_CACHE


def c_text(tokens):
    """C tokens joined with a blank only where two words or numbers meet (the same text however they are laid out)."""
    out = ''
    for value in tokens:
        if out and (out[-1].isalnum() or out[-1] == '_') and (value[0].isalnum() or value[0] == '_'):
            out += ' '
        out += value
    return out


# Fallback copy of core/gate/boot.h lua_boot's refusal terms for pruned release kits (tools/make_release_kit.py omits
# src/native). Dev checkouts parse live core/gate.c + core/gate/*.h; tests/test_release_kit.py asserts exact parity.
_SHIPPED_BOOT_RULES = (
    '(((uint64_t)options&REQUEST_OPTION)&&(!((uint64_t)options&SOLVER_OPTION)||!((uint64_t)options&896)))',
    '(((uint64_t)options&SOLVER_OPTION)&&(!((uint64_t)options&70368744177664ULL)||!((uint64_t)options&28)||!((uint64_t)options&1)))',
    '(((uint64_t)options&562949953421312ULL)&&!((uint64_t)options&281474976710656ULL))',
    '(((uint64_t)options&140737488355328ULL)&&!((uint64_t)options&281474976710656ULL))',
    '(((uint64_t)options&281474976710656ULL)&&(((uint64_t)options&72567767433216ULL)!=72567767433216ULL))',
    '(((uint64_t)options&REGISTRY_MD_BIT)&&(!((uint64_t)options&70368744177664ULL)||!((uint64_t)options&96)||!((uint64_t)options&1)||!((uint64_t)options&2199023255552ULL)))',
    '(((uint64_t)options&35184372088832ULL)&&!((uint64_t)options&17592186044416ULL))',
    '(((uint64_t)options&17592186044416ULL)&&(((uint64_t)options&6291456)!=6291456))',
    '(((uint64_t)options&4398046511104ULL)&&!((uint64_t)options&2199023255552ULL))',
    '(((uint64_t)options&549755813888ULL)&&!((uint64_t)options&274877906944ULL))',
    '(((uint64_t)options&274877906944ULL)&&!((uint64_t)options&137438953472ULL))',
    '(((uint64_t)options&137438953472ULL)&&(!((uint64_t)options&68719476736ULL)||!((uint64_t)options&1)))',
    '(((uint64_t)options&68719476736ULL)&&!((uint64_t)options&96))',
    '(((uint64_t)options&34359738368ULL)&&(!((uint64_t)options&8589934592ULL)||!((uint64_t)options&512)||!((uint64_t)options&1)))',
    '(((uint64_t)options&17179869184ULL)&&(!((uint64_t)options&8589934592ULL)||!((uint64_t)options&512)))',
    '(((uint64_t)options&0x80000000ULL)&&!((uint64_t)options&16))',
    '(((uint64_t)options&0x100000000ULL)&&!((uint64_t)options&8))',
)


def _compile_rule(line):
    expr = line.replace('(uint64_t)options', 'o').replace('ULL', '')
    expr = expr.replace('&&', ' and ').replace('||', ' or ').replace('!(', 'not (')
    for name, value in NAMED.items():
        expr = expr.replace(name, str(value))
    return (line, expr)


def rules():
    """(rule, Python expression) of each term of lua_boot's refusal in core/gate.c, the condition
    if(!boot_option_mask_valid(options) || RULE || RULE ...), read from its tokens (its line layout does not matter).
    Falls back to _SHIPPED_BOOT_RULES when src/native is pruned from a release kit."""
    global _RULES_CACHE
    if _RULES_CACHE is not None:
        return _RULES_CACHE
    engine = ROOT/'src/native/engine'
    gate_c = engine/'core/gate.c'
    if gate_c.is_file():
        source = re.sub(r'^#include "(core/gate/\w+\.h)"$', lambda m: (engine/m.group(1)).read_text(encoding='utf-8'),
                        gate_c.read_text(encoding='utf-8'), flags=re.M)   # the unit with its parts (core/gate/)
        tokens = [value for kind, value, _ in native_format.tokens(source) if kind not in ('comment', 'eod')]
        head = ['if', '(', '!', 'boot_option_mask_valid', '(', 'options', ')', '||']
        at = next(i for i in range(len(tokens)) if tokens[i:i + len(head)] == head)
        terms, term, depth = [], [], 0
        for value in tokens[at + 1:]:
            if value == '(':
                depth += 1
            elif value == ')':
                depth -= 1
                if depth == 0:
                    terms.append(term)
                    break
            if depth == 1 and value == '||':
                terms.append(term)
                term = []
            elif depth >= 1 and not (depth == 1 and value == '('):
                term.append(value)
        lines = [c_text(t) for t in terms[1:]]
    else:
        lines = _SHIPPED_BOOT_RULES
    _RULES_CACHE = [_compile_rule(line) for line in lines]
    return _RULES_CACHE


# Options armed by native_gate_probe.lua after the boot: accepted values and the
# boot bits whose Move wrapper they count in (any one of them).
PROBE_OPTIONS = {
    'native_gate_foot_avatar_follow': (('true', 'off') + tuple(str(i) for i in range(46)), (), None),   # MD AvatarFollow: lead steps 0..45
    'native_gate_bullet_cadence': (('true', 'every', 'observe'), ('native_gate_bullet_rng', 'native_gate_bullet_diag'), 'bullet'),
    'native_gate_nav_cadence': (('true', 'far', 'every', 'observe'),
                                ('native_gate_nav_rng', 'native_gate_nav_diag', 'native_gate_nav_initial_refresh'), 'nav'),
    'native_gate_view_points': (('true', 'players', 'observe'), (), None),
    'native_gate_seta': (('true', 'all', 'majority', 'host'), (), None),   # session/seta.h: the host's rule (false: off)
    'native_gate_contact_orient': (('true', 'observe', 'reverse'), (), None),
    'native_gate_unwind_compare': (('true',), (), None),
    'native_gate_unwind_audit': (('true',), (), None),
    'native_gate_mass_traffic': (('true', 'sync', 'observe'), (), None),
    'native_gate_spawn_rng': (('key', 'observe'), (), None),
    'native_gate_region_pass': (('true', 'sync', 'observe'), (), None),
    'native_gate_region_pass_start': (('true',), (), None),   # determinism/physics/mass_traffic.h; the probe asks for region_pass sync
    'native_gate_view_rows': (('true',), (), None),
    'native_gate_view_triggers': (('block', 'observe'), (), None),
    'native_gate_view_points_source': (('player', 'ship'), (), None),
    'native_gate_view_points_mask': (tuple(str(i) for i in range(256)), (), None),   # bit k-1 = slot k, eight slots
    'native_gate_view_present': (('true', 'all', 'left'), (), None),
    'native_gate_region_camera': (('view', 'sim'), (), None),
    'native_gate_region_fields': (('view',), (), None),
    'native_gate_mass_traffic_camera': (('view',), (), None),
    'native_gate_effect_camera': (('view',), (), None),
    'native_gate_highway_camera': (('view',), (), None),
    'native_gate_physics_scenes': (('viewpoints',), (), None),
    'native_gate_camera_context': (('view',), (), None),
    'native_gate_shape_refresh': (('view',), (), None),
    'native_gate_mining_camera': (('view',), (), None),
    'native_gate_xs_camera': (('view',), (), None),
    'native_gate_camera_probe': (('true',), (), None),
    'native_gate_highway_speed': (('key',), (), None),
    'native_gate_highway_players': (('true',), (), None),
    'native_gate_dock_store': (('true', 'observe'), (), None),   # determinism/flight/dock_store.h, stop reason 233
    'native_gate_pilot_travel': (('true',), (), None),
    'native_gate_autopilot_handover': (('true',), (), None),
    'native_gate_faction_discover': (('true',), (), None),
    'native_gate_faction_ui_owner': (('true',), (), None),
    'native_gate_company_vision': (('true',), (), None),
    'native_gate_company_known': (('true',), (), None),   # company_vision's second argument
    'native_gate_company_attacked': (('true',), (), None),   # faction_notices' second argument
    'native_gate_ship_bodies': (('true',), (), None),
    'native_gate_gate_sweep': (('true',), (), None),
    'native_gate_turret_assist': (('true',), (), None),
    'native_gate_turret_boot': (('true',), (), None),   # determinism/random/turret_boot.h, stop reason 257
    'native_gate_hud_weapons': (('true',), (), None),
    'native_gate_pilot_bomb': (('true',), (), None),
    'native_gate_load_steer': (('true', 'observe'), ('native_gate_world_identities',), None),   # determinism/random/load_steer.h, stop reason 127
    'native_gate_load_keys': (('true', 'observe'), ('native_gate_world_identities',), None),   # determinism/random/load_keys.h, stop reason 128
    'native_gate_talk_look': (('true', 'observe'), (), None),   # players/camera/talk_look.h, stop reason 265
    'native_gate_foot_avatar_landing': (('true',), ('native_gate_foot_avatar_lift',), None),
    'native_gate_anim_clock': (('true', 'ends', 'next', 'events'), (), None),
    'native_gate_anim_load': (('observe', 'sync'), (), None),   # presentation/render/anim_load.h, stop reason 250
    'native_gate_present_rng': (('true', 'effect', 'combat', 'hooks'), (), None),   # determinism/random/present_rng.h, stop reason 251
    'native_gate_cover_slots': (('true',), (), None),
    'native_gate_sound_rng': (('split',), (), None),
    'native_gate_view_scenes': (('true',), (), None),
    'native_gate_view_scenes_anchor': (('latch', 'native'), ('native_gate_view_scenes',), None),
    'native_gate_teleport_arrival_scene': (('true',), ('native_gate_view_scenes',), None),
    'native_gate_friendly_passenger_teleport': (('true',), (), None),
    'native_gate_field_fill': (('view', 'views', 'block'), (), None),
    'native_gate_field_stores': (('true',), (), None),
    'native_gate_region_reader': (('true',), ('native_gate_field_stores',), None),
    'native_gate_effect_views': (('true',), (), None),
    'native_gate_field_scan': (('true', 'check'), (), None),   # determinism/attention/field_scan.h
    'native_gate_quiet_cells': (('true', 'check'), ('native_gate_region_reader',), None),   # determinism/attention/quiet_cells.h
    'native_gate_path_lean': (('true', 'check'), (), None),   # determinism/creation/registry.h (read where native_gate_path_parallel arms)
    'native_gate_gravidar_first': (('true',), (), None),   # determinism/scripts/radar/gravidar.h
    'native_gate_path_pass': (('true', 'check'), (), None),   # determinism/navigation/path_pass.h
    'native_gate_path_stamp': (('true', 'check'), (), None),   # determinism/navigation/path_stamp.h
    'native_gate_gravidar_turn': (('20', '40'), (), None),   # determinism/scripts/radar/gravidar_turn.h
    'native_gate_gravidar_scanned': (('true',), (), None),   # determinism/scripts/radar/gravidar_players.h
    'native_gate_gravidar_players': (('true',), (), None),   # determinism/scripts/radar/gravidar_players.h
    'native_gate_traffic_views': (('block', 'observe', 'view'), (), None),
    'native_gate_traffic_rows': (('true',), (), None),
    'native_gate_motion_digest': (('true',), (), None),
    'native_gate_traffic_keep': (('true', 'observe'), (), None),
    'native_gate_speak_timer': (('true',), (), None),
    'native_gate_speech_clock': (('true',), (), None),
    'native_gate_cutscene_ready': (('true',), (), None),
    'native_gate_viewpoint_policy': (('sector',), (), None),
    'native_gate_effect_rows': (('true',), (), None),
    'native_gate_swarm_seed': (('true',), (), None),
    'native_gate_fpc_seat': (('true', 'observe'), (), None),   # players/camera/fpc_seat.h, stop 264
    'native_gate_slot_walk': (('true',), ('native_gate_world_identities',), None),   # determinism/random/slot_walk.h, stop reason 266
    'native_gate_slot_walk_rows': (('true',), ('native_gate_slot_walk',), None),
    'native_gate_frame_word': (('true', 'observe'), ('native_gate_seed_rng',), None),   # determinism/random/frame_word.h
    'native_gate_ui_codes': (('true',), (), None),   # presentation/ui/replay/ui_codes.h
    'native_gate_zone_pending': (('true',), (), None),
    'native_gate_shield_settle': (('true',), (), None),   # x4/physics/shield_settle.h
    'native_gate_write_back_order': (('true',), ('native_gate_world_identities',), None),   # x4/physics/write_back.h
    'native_gate_anark_watch': (('true',), (), None),
    'native_gate_anim_listeners': (('true', 'scopes'), (), None),
    'native_gate_undock_screen': (('true',), (), None),
    'native_gate_tempzone_local': (('true',), ('native_gate_runtime_ids_local',), None),
    'native_gate_cutscene_keep': (('true',), (), None),   # session/cutscene_keep.h
    'native_gate_id_maps': (('true',), (), None),   # determinism/creation/id_maps.h
    'native_gate_pilot_chair': (('true',), (), None),
    'native_gate_pilot_helm': (('true',), (), None),
    'native_gate_pfslot_seed': (('true',), (), None),
    'native_gate_pfslot_settle': (('true',), (), None),
    'native_gate_pfslot_owner': (('true',), (), None),
    'native_gate_pilot_teleport': (('true',), (), None),
    'native_gate_teleport_room_entry': (('true',), ('native_gate_pilot_teleport',), None),
    'native_gate_pilot_present_sound': (('true',), (), None),
    'native_gate_pilot_present_walk_camera': (('true',), (), None),
    'native_gate_pilot_present_seat_camera': (('true',), (), None),
    'native_gate_pilot_present_hud_zone': (('true',), (), None),
    'native_gate_pilot_present_transit': (('true',), (), None),
    'native_gate_sound_source': (('true',), (), None),
    'native_gate_sound_play_scope': (('true',), (), None),
    'native_gate_ship_sound_context': (('true',), (), None),
    'native_gate_ship_sound_open': (('true',), (), None),
    'native_gate_view_cameras_animated': (('true',), (), None),
    'native_gate_md_fullscreen': (('true',), (), None),
    'native_gate_scene_bar': (('true',), (), None),
    'native_gate_speech_line_picture': (('true',), (), None),
    'native_gate_computer_forward': (('true',), (), None),
    'native_gate_spline_phase': (('true',), (), None),
    'native_gate_nav_search': (('steps', 'observe'), (), None),
    'native_gate_faction_present': (('true',), (), None),
    'native_gate_escort_present': (('true',), (), None),
    'native_gate_nav_local_hold': (('true',), (), None),
    'native_gate_player_colours': (('true',), (), None),
    'native_gate_hud_boxes': (('true',), (), None),
    'native_gate_motion_watch_orders': (('true',), (), None),
    'native_gate_motion_watch_digest': (('true',), (), None),
    'native_gate_rng_rows': (('true',), (), None),
    'native_gate_motion_watch_doors': (('true',), (), None),
    'native_gate_motion_watch_splines': (('true',), ('native_gate_spline_diag', 'native_gate_spline_refresh', 'native_gate_spline_join'), 'spline'),
    'native_gate_gravidar_digest': (('true',), (), None),
    'native_gate_nav_probe_init': (('true',), ('native_gate_nav_rng', 'native_gate_nav_diag', 'native_gate_nav_initial_refresh'), 'nav'),
    'native_gate_ship_sound_rng': (('true', 'split', 'observe'), (), None),
    'native_gate_player_timer': (('true',), (), None),
    'native_gate_warp_exit': (('true',), (), None),
    'native_gate_nav_params_init': (('true',), ('native_gate_nav_rng', 'native_gate_nav_diag', 'native_gate_nav_initial_refresh'), 'nav'),
    'native_gate_nav_player': (('true',), ('native_gate_nav_rng', 'native_gate_nav_diag', 'native_gate_nav_initial_refresh'), 'nav'),
    'native_gate_attention_all': (('true',), ('native_gate_attention_rng', 'native_gate_attention_initial_refresh'), 'attention'),
}


# Probe options that need every one of the listed options (boot bits or keys).
PROBE_REQUIRES_ALL = {
    'native_gate_ui_build_long': (('true',), ('native_gate_ui_replay',)),
    'native_gate_cutscene_ready': (('true',), ('native_gate_serial_pathing',)),
    'native_gate_anim_clock_rest': (('true',), ('native_gate_anim_clock',)),      # presentation/render/anim_clock.h: a sequence at rest answered at once
    'native_gate_desync_record': (('true',), ('native_gate_body_clock',)),   # the first desync's record (probe ticklog.desync_record)
    'native_gate_anim_clock_present': (('true',), ('native_gate_anim_clock',)),   # presentation/render/anim_clock.h: the render pass in a presentation scope is drawn
    'native_gate_actor_rng_all': (('true',), ('native_gate_world_identities', 'native_gate_agent_rng', 'native_gate_ship_rng')),
    'native_gate_actor_rng_ml': (('true',), ('native_gate_actor_rng_all',)),   # determinism/random/ship.h ship_ml_*
    'native_gate_hazard_check': (('true',), ('native_gate_player_timer',)),   # determinism/scripts/hazard_check.h: the timer's Move wrapper
    'native_gate_mission_waypoint': (('true',), ('native_gate_missions_per_player',)),   # players/missions/mission_waypoint.h: armed after it
    'native_gate_offer_discovery': (('true',), ('native_gate_missions_per_player',)),   # players/missions/offer_discovery.h: armed after it
    'native_gate_offer_monitor': (('true',), ('native_gate_md_media',)),   # players/missions/ui_missions/capture.h: the offer's interaction
    'native_gate_shared_chains': (('true',), ('native_gate_shared_listeners', 'native_gate_missions_per_player')),   # players/slots/pilot_death.h chains
    'native_gate_shared_groups': (('true',), ('native_gate_missions_per_player',)),   # players/missions/mission_owners.h groups
    'native_gate_mod_events': (('true',), ('native_gate_missions_per_player',)),   # x4/mission_owners/mods.h
    'native_gate_company_ai_frames': (('true',), ('native_gate_missions_per_player_ai_frames',)),   # players/missions/mission_owners/ai.h
    'native_gate_conversation_ends': (('true',), ('native_gate_conversation_slots',)),   # presentation/ui/replay/conversation_owner.h ends
    'native_gate_shared_kinds': (('true',), ('native_gate_shared_listeners',)),   # players/slots/pilot_death.h pvehk_now
    'native_gate_faction_notices': (('true',), ('native_gate_shared_listeners',)),   # players/factions/faction_notices.h
    'native_gate_ui_plan_events': (('true',), ('native_gate_ui_replay',)),   # presentation/ui/replay/ui_plan_events.h: armed after the replay
    'native_gate_ui_bulk_orders': (('true',), ('native_gate_ui_replay',)),   # presentation/ui/menus/ui_bulk.h: a selection's order as one batch
    'native_gate_ui_build_long': (('true',), ('native_gate_ui_replay',)),   # presentation/ui/menus/ui_build.h: long transfers, before ui_build
    'native_gate_solver_init': (('true', 'measure', 'cross', 'verify'), ()),   # determinism/flight/solver_init.h: the 2,299 pinned allocations
    'native_gate_created_load': (('true',), ('native_gate_world_identities', 'native_gate_created_identities')),
    'native_gate_gravidar_deadlines': (('true',), ('native_gate_world_identities', 'native_gate_gravidar_time_sync')),
    'native_gate_weapon_fire_rng': (('true',), ('native_gate_world_identities',)),
    'native_gate_warp_rng': (('true', 'split', 'observe'), ('native_gate_world_identities',)),
    'native_gate_tempzone_order': (('true', 'order', 'observe'), ('native_gate_world_identities', 'native_gate_serial_pathing')),
    'native_gate_tempzone_live': (('true',), ('native_gate_tempzone_order',)),
    'native_gate_tempzone_near': (('true',), ('native_gate_tempzone_order',)),
    'native_gate_tempzone_record': (('true',), ('native_gate_tempzone_order', 'native_gate_region_pass')),
    'native_gate_path_transforms': (('sim', 'observe', 'all', 'all+outside'), ('native_gate_serial_pathing',)),
    'native_gate_path_transforms_dock_rows': (('true',), ('native_gate_path_transforms',)),
    'native_gate_path_transforms_rows_all': (('true',), ('native_gate_path_transforms', 'native_gate_path_transforms_rows')),
    'native_gate_body_pose': (('sim', 'observe'), ()),
    'native_gate_gravidar_posts': (('true',), ('native_gate_gravidar_key_all',)),
    'native_gate_gravidar_wide': (('true', 'wide', 'sort'), ()),
    'native_gate_shape_order': (('true', 'wait', 'sync'), ()),
    'native_gate_engine_refresh_rng': (('true',), ('native_gate_world_identities',)),
    'native_gate_engine_event': (('true',), ('native_gate_engine_refresh_rng',)),
    'native_gate_portable_math': (('true',), ()),
    'native_gate_safe_pos_order': (('true',), ()),
    'native_gate_exact_reciprocal': (('true',), ()),
    'native_gate_fp_redirect_solver': (('shadow', 'redirect'), ()),  # and native_gate_fp_redirect (a mode, below)
    'native_gate_fp_redirect_drones': (('shadow', 'redirect'), ()),  # FR30; and native_gate_fp_redirect (below)
    'native_gate_fp_env': (('default', 'observe'), ()),
    'native_gate_decimal': (('true',), ()),
    'native_gate_tick_hz': (tuple(str(hz) for hz in range(20, 121)), ()),   # any whole rate 20..120 (core/tick.h)
    'native_gate_tick_pace': (('true',), ('native_gate_tick_hz',)),
    'native_gate_fast_reads': (('true',), ()),
    'native_gate_play_mode': (('true',), ()),
    'native_gate_build_rows': (('true',), ('native_gate_world_identities',)),
    'native_gate_economy_load_rng': (('true',), ('native_gate_world_identities',)),
    'native_gate_path_budget': (('25', '50', '100', '150', '200', '300', '500'), ('native_gate_serial_pathing',)),
    'native_gate_worker_layout': (tuple(str(w) for w in range(4, 33)), ('native_gate_serial_pathing',)),
    'native_gate_pass_stride': (('1', '2', '3', '4'), ()),
    'native_gate_event_rng': (('observe', 'key'), ('native_gate_world_identities', 'native_gate_event_order')),
    'native_gate_build_rng': (('true',), ('native_gate_world_identities',)),
    'native_gate_economy_load_rng': (('true',), ('native_gate_world_identities',)),
    'native_gate_supply_rows': (('true',), ('native_gate_world_identities',)),
    'native_gate_ui_lazy': (('block', 'observe', 'key'), ('native_gate_world_identities',)),
    'native_gate_ui_exports': (('observe', 'block'), ()),
    'native_gate_loadout_order': (('observe', 'canonical'), ()),
    'native_gate_order_canon': (('observe', 'canonical'), ()),
    'native_gate_pick_order': (('observe', 'canonical'), ()),
    'native_gate_macro_arena': (('true',), ()),
    'native_gate_nav_octree': (('observe', 'sync', 'deadline', 'agreed'), ('native_gate_world_identities',)),
    'native_gate_nav_octree_snapshot': (('true',), ('native_gate_world_identities',)),
    'native_gate_nav_mesh': (('observe', 'sync', 'async'), ('native_gate_world_identities',)),   # determinism/navigation/nav_mesh.h, stop reason 186
    'native_gate_nav_mesh_pose': (('sim', 'stock'), ('native_gate_nav_mesh',)),   # the gather's simulation poses (determinism/navigation/nav_mesh.h)
    'native_gate_nav_mesh_release': (('agreed', 'model'), ('native_gate_nav_mesh',)),   # 'async' builds released by agreement
    'native_gate_nav_mesh_watch': (('true',), ('native_gate_nav_mesh',)),   # NAV_MESH_REQ_ROW / NAV_MESH_GEOM_ROW (diagnostic)
    'native_gate_character_play': (('observe', 'sync'), ()),   # presentation/render/character_play.h, stop reason 188
    'native_gate_virtual_players': (('observe', 'construct'), ('native_gate_serial_pathing',)),
    'native_gate_spline_join_all': (('true',), ('native_gate_spline_join',)),
}


PREDICT_MODES = ('true', "'observe'", '"observe"', "'present'", '"present"', 'false')


def predict_rules(config_text, enabled):
    """native_gate_pilot_predict: a mode or a per-client list of modes; needs the
    piloting prototype, and 'present' needs the render RNG split's slot-10 wrapper."""
    failures = []
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_pilot_predict\s*=\s*([^\n;]+)', config_text):
        value = value.split('--')[0].strip()
        modes = [m.strip() for m in value[1:-1].split(',')] if value.startswith('{') and value.endswith('}') else [value]
        if value in ('false', 'nil'): continue
        if not modes or any(m not in PREDICT_MODES + ('nil',) for m in modes):
            failures.append(dict(rule="native_gate_pilot_predict must be true, 'observe', 'present' or a per-client list of them",
                                 bits=[value]))
            continue
        if 'native_gate_pilot_inputs' not in enabled:
            failures.append(dict(rule='native_gate_pilot_predict needs native_gate_pilot_inputs', bits=['native_gate_pilot_inputs']))
        if any('present' in m for m in modes) and 'native_gate_render_rng_split' not in enabled:
            failures.append(dict(rule="native_gate_pilot_predict 'present' needs native_gate_render_rng_split = true",
                                 bits=['native_gate_render_rng_split']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_pilot_predict needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    return failures


HIT_POLICIES = ('true', "'shooter'", '"shooter"', "'victim'", '"victim"', "'first'", '"first"')


def hit_claim_rules(config_text, enabled):
    """native_gate_hit_claims: a player-versus-player policy (true = shooter); needs the
    piloting prototype on the wire, camera-independent bullet tests and world identities."""
    failures = []
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_hit_claims\s*=\s*([^\n;]+)', config_text):
        value = value.split('--')[0].strip()
        if value in ('false', 'nil'): continue
        if value not in HIT_POLICIES:
            failures.append(dict(rule="native_gate_hit_claims must be true, 'shooter', 'victim' or 'first'", bits=[value]))
            continue
        for name in ('native_gate_pilot_inputs', 'native_gate_world_identities'):
            if name not in enabled:
                failures.append(dict(rule=f'native_gate_hit_claims needs {name}', bits=[name]))
        if not re.search(r"X4LAN_CONFIG\.native_gate_pilot_source\s*=\s*['\"]wire['\"]", config_text):
            failures.append(dict(rule="native_gate_hit_claims needs native_gate_pilot_source = 'wire'", bits=['native_gate_pilot_source']))
        if not re.search(r"X4LAN_CONFIG\.native_gate_bullet_cadence\s*=\s*(true|['\"]every['\"])", config_text):
            failures.append(dict(rule="native_gate_hit_claims needs native_gate_bullet_cadence = 'every'", bits=['native_gate_bullet_cadence']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_hit_claims needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    return failures


FIRE_MODES = ('true', "'record'", '"record"', "'script'", '"script"')


def pilot_fire_rules(config_text, enabled):
    """native_gate_pilot_fire: 'record' (true) or 'script'; needs the piloting prototype,
    the all-ship RNG keys (launch draws) and the 'every' bullet cadence (creation-frame test)."""
    failures = []
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_pilot_fire\s*=\s*([^\n;]+)', config_text):
        value = value.split('--')[0].strip()
        if value in ('false', 'nil'): continue
        if value not in FIRE_MODES:
            failures.append(dict(rule="native_gate_pilot_fire must be true, 'record' or 'script'", bits=[value]))
            continue
        for name in ('native_gate_pilot_inputs', 'native_gate_actor_rng_all', 'native_gate_world_identities'):
            if name not in enabled:
                failures.append(dict(rule=f'native_gate_pilot_fire needs {name}', bits=[name]))
        slots = lua_value(config_text, 'native_gate_pilot_fire_slots')
        if slots is not None and slots != 'nil' and value not in ("'script'", '"script"'):
            failures.append(dict(rule="native_gate_pilot_fire_slots needs native_gate_pilot_fire = 'script'", bits=[value]))
        if not re.search(r"X4LAN_CONFIG\.native_gate_bullet_cadence\s*=\s*(true|['\"]every['\"])", config_text):
            failures.append(dict(rule="native_gate_pilot_fire needs native_gate_bullet_cadence = 'every'", bits=['native_gate_bullet_cadence']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_pilot_fire needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    return failures


CAPTURE_SOURCES = ("'native'", '"native"', "'device'", '"device"', "'stock'", '"stock"', 'false', 'nil')


def capture_source_rules(config_text, enabled):
    """native_gate_pilot_capture_source: 'native' (X4's own controls, stop reason 113)
    or 'device', or a per-client list; 'native' needs the piloting prototype with
    local suppression and the capture (or the wire source)."""
    failures = []
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_pilot_capture_source\s*=\s*([^\n;]+)', config_text):
        value = value.split('--')[0].strip()
        modes = [m.strip() for m in value[1:-1].split(',')] if value.startswith('{') and value.endswith('}') else [value]
        if value in ('false', 'nil'): continue
        if not modes or any(m not in CAPTURE_SOURCES for m in modes):
            failures.append(dict(rule="native_gate_pilot_capture_source must be 'native', 'device', 'stock' or a per-client list of them",
                                 bits=[value]))
            continue
        if any('stock' in m for m in modes) and 'native_gate_pilot_stock' not in enabled:
            failures.append(dict(rule="native_gate_pilot_capture_source 'stock' needs native_gate_pilot_stock = true",
                                 bits=['native_gate_pilot_stock']))
        if not any('native' in m for m in modes): continue
        for name in ('native_gate_pilot_inputs', 'native_gate_pilot_suppress_local'):
            if name not in enabled:
                failures.append(dict(rule=f"native_gate_pilot_capture_source 'native' needs {name}", bits=[name]))
        wire = re.search(r"X4LAN_CONFIG\.native_gate_pilot_source\s*=\s*['\"]wire['\"]", config_text)
        if not wire and 'native_gate_pilot_capture' not in enabled:
            failures.append(dict(rule="native_gate_pilot_capture_source 'native' needs native_gate_pilot_capture or the wire source",
                                 bits=['native_gate_pilot_capture']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_pilot_capture_source needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    return failures


def lua_value(config_text, option):
    m = re.search(r'X4LAN_CONFIG\.' + option + r'\s*=\s*([^\n;]+)', config_text)
    return m[1].split('--')[0].strip() if m else None


def lua_modes(value):
    if value is None:
        return []
    return [m.strip().strip('\'"') for m in value[1:-1].split(',')] if value.startswith('{') and value.endswith('}') else [value.strip('\'"')]


def stock_slots(config_text):
    """The stock slots (1-based) of native_gate_pilot_stock_slots: slot 1 alone when absent,
    every pilot slot for 'all', else the listed slots; None when the value is invalid."""
    value = lua_value(config_text, 'native_gate_pilot_stock_slots')
    count = len(lua_modes(lua_value(config_text, 'native_gate_pilot_slots')))
    if value is None or value == 'nil':
        return [1]
    if value.strip('\'"') == 'all':
        return list(range(1, count+1))
    items = lua_modes(value)
    if not value.startswith('{') or not items or not all(i.isdigit() for i in items):
        return None
    slots = [int(i) for i in items]
    if 1 not in slots or len(set(slots)) != len(slots) or any(not 1 <= s <= count for s in slots):
        return None
    return sorted(slots)


def pilot_stock_rules(config_text, enabled):
    """native_gate_pilot_stock (players/input/pilot_stock.h, stop reason 155): the stock slots fly
    through X4's own player control path on every client: slot 1 always,
    native_gate_pilot_stock_slots = 'all' or a list adds slots 2..N (players/slots/pilot_slots.h,
    stop reason 161). Needs the wire piloting prototype with local suppression and the
    snapshot; a stock slot's client captures (capture source 'stock', no device), every other
    client samples its own slot ('device' with a device); a stock slot has no pilot record, so
    its client's prediction stays off, pilot fire reads the stock record's trigger (hit claims
    are keyed by the slot ships, not by records, and may run with it)."""
    value = lua_value(config_text, 'native_gate_pilot_stock')
    if value is None or value in ('false', 'nil'):
        return []
    if value != 'true':
        return [dict(rule='native_gate_pilot_stock must be true', bits=[value])]
    failures = []
    for name in ('native_gate_pilot_inputs', 'native_gate_pilot_suppress_local'):
        if name not in enabled:
            failures.append(dict(rule=f'native_gate_pilot_stock needs {name}', bits=[name]))
    if not re.search(r"X4LAN_CONFIG\.native_gate_pilot_source\s*=\s*['\"]wire['\"]", config_text):
        failures.append(dict(rule="native_gate_pilot_stock needs native_gate_pilot_source = 'wire'", bits=['native_gate_pilot_source']))
    if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
        failures.append(dict(rule='native_gate_pilot_stock needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    slots = stock_slots(config_text)
    if slots is None:
        failures.append(dict(rule="native_gate_pilot_stock_slots must be 'all' or a list of pilot slots holding 1",
                             bits=['native_gate_pilot_stock_slots']))
        slots = [1]
    sources = lua_modes(lua_value(config_text, 'native_gate_pilot_capture_source'))
    devices = lua_modes(lua_value(config_text, 'native_gate_pilot_device'))
    wanted = ['stock' if i+1 in slots else 'device' for i in range(len(sources))]
    if len(sources) < 2 or len(sources) < max(slots) or sources != wanted:
        failures.append(dict(rule="native_gate_pilot_stock needs native_gate_pilot_capture_source 'stock' exactly on the stock slots' "
                                  "clients and 'device' on the others (e.g. {'stock','device'})", bits=['native_gate_pilot_capture_source']))
    elif len(devices) < len(sources) or any((d in ('false', 'nil')) != (m == 'stock') for d, m in zip(devices, sources)):
        failures.append(dict(rule='native_gate_pilot_stock needs native_gate_pilot_device = false on the stock slots\' clients and a device '
                                  'on the others (e.g. {false,<device>})', bits=['native_gate_pilot_device']))
    predict = lua_modes(lua_value(config_text, 'native_gate_pilot_predict'))
    if any(i+1 in slots and p not in ('false', 'nil') for i, p in enumerate(predict)):
        failures.append(dict(rule='native_gate_pilot_stock excludes prediction on the stock slots\' clients', bits=['native_gate_pilot_predict']))
    script = lua_value(config_text, 'native_gate_pilot_stock_script')
    names = tuple(q + name + q for q in '\'"' for name in ('demo', 'demo2', 'demo3', 'demo4', 'aim'))
    if script is not None and script != 'nil':
        if script.startswith('{{{') or (script.startswith('{') and '{' in script[1:] and not script.startswith('{{')):
            pass   # one event list per client ({{{tick,kind,id,value},...},false}): the probe checks each event
        elif script.startswith('{') and not script.startswith('{{'):
            if any(entry not in names+('false', 'nil') for entry in [e.strip() for e in script.strip('{}').split(',') if e.strip()]):
                failures.append(dict(rule="native_gate_pilot_stock_script per client must be {'demo'|'demo2'|'demo3'|'demo4'|'aim'|false,...}", bits=[script]))
        elif script not in names and not script.startswith('{{'):
            failures.append(dict(rule="native_gate_pilot_stock_script must be 'demo', 'demo2'..'demo4', 'aim', a list of {tick,kind,id,value} or one per client",
                                 bits=[script]))
    return failures


def pilot_present_rules(config_text, enabled):
    """native_gate_pilot_present (players/slots/pilot_present.h, stop reason 162): needs stock slots and
    the render split (slot 10 runs in the presentation scope); the camera is X4's own on the
    client's slot, so the camera follow and anchor stay off."""
    value = lua_value(config_text, 'native_gate_pilot_present')
    if value is None or value in ('false', 'nil'):
        return []
    if value not in ('true', "'camera'", '"camera"'):
        return [dict(rule='native_gate_pilot_present must be true or camera', bits=[value])]
    failures = []
    if 'native_gate_pilot_stock' not in enabled or lua_value(config_text, 'native_gate_pilot_stock_slots') in (None, 'nil'):
        failures.append(dict(rule='native_gate_pilot_present needs native_gate_pilot_stock_slots', bits=['native_gate_pilot_stock_slots']))
    if 'native_gate_render_rng_split' not in enabled:
        failures.append(dict(rule='native_gate_pilot_present needs native_gate_render_rng_split', bits=['native_gate_render_rng_split']))
    return failures


OWN_PREDICT_MODES = ('true', 'observe', 'present', 'swap', 'false', 'nil')


def own_predict_rules(config_text, enabled):
    """native_gate_own_predict (presentation/render/own_predict.h, stop reason 184): a mode or a per-client list of
    modes on the stock slots' clients (each predicts from its own captured stock records); 'present' draws
    in slot 10 through the render split ('swap' too: the same swap with the simulated pose). The tuning keys need
    it and stay in range."""
    failures = []
    value = lua_value(config_text, 'native_gate_own_predict')
    keys = {'native_gate_own_predict_others': None, 'native_gate_own_predict_stop': None, 'native_gate_own_predict_turns': None,
            'native_gate_own_predict_zones': None, 'native_gate_own_predict_smooth': None, 'native_gate_own_predict_ramp': None,
            'native_gate_own_predict_tau': (0, 2000),
            'native_gate_own_predict_horizon': (1, 30), 'native_gate_own_predict_rows': (0, 3600),
            'native_gate_own_predict_suit': ('lead', 'off', 'refit')}
    if value is None or value == 'nil':
        for name in keys:
            if lua_value(config_text, name) not in (None, 'nil'):
                failures.append(dict(rule=f'{name} needs native_gate_own_predict', bits=['native_gate_own_predict']))
        return failures
    modes = lua_modes(value)
    if not modes or any(m not in OWN_PREDICT_MODES for m in modes):
        return [dict(rule="native_gate_own_predict must be true, 'observe', 'present', 'swap' or a per-client list of them", bits=[value])]
    active = [i+1 for i, m in enumerate(modes) if m not in ('false', 'nil')]
    if not active:
        return failures
    if 'native_gate_pilot_stock' not in enabled:
        failures.append(dict(rule='native_gate_own_predict needs native_gate_pilot_stock', bits=['native_gate_pilot_stock']))
    else:
        slots = stock_slots(config_text) or [1]
        sources = lua_modes(lua_value(config_text, 'native_gate_pilot_capture_source'))
        single = not value.startswith('{')
        clients = range(1, len(sources)+1) if single else active
        if any(c not in slots or (c <= len(sources) and sources[c-1] != 'stock') for c in clients):
            failures.append(dict(rule="native_gate_own_predict needs capture source 'stock' on every predicting client (a stock slot)",
                                 bits=['native_gate_pilot_capture_source', 'native_gate_pilot_stock_slots']))
    if ('present' in modes or 'swap' in modes) and 'native_gate_render_rng_split' not in enabled:
        failures.append(dict(rule="native_gate_own_predict 'present' needs native_gate_render_rng_split = true",
                             bits=['native_gate_render_rng_split']))
    for name, bounds in keys.items():
        option = lua_value(config_text, name)
        if option in (None, 'nil'):
            continue
        if bounds is None:
            if option not in ('true', 'false'):
                failures.append(dict(rule=f'{name} must be true or false', bits=[option]))
            continue
        if isinstance(bounds[0], str):   # a word (native_gate_own_predict_suit)
            if option[:1] not in ('"', "'") or option.strip('\'"') not in bounds:
                failures.append(dict(rule=f"{name} must be " + ', '.join(f"'{b}'" for b in bounds[:-1]) + f" or '{bounds[-1]}'", bits=[option]))
            continue
        try:
            number = float(option)
        except ValueError:
            number = None
        if number is None or number != int(number) or not bounds[0] <= number <= bounds[1]:
            failures.append(dict(rule=f'{name} must be a whole number {bounds[0]}..{bounds[1]}', bits=[option]))
    return failures


def own_throttle_rules(config_text, enabled):
    """native_gate_own_throttle (presentation/render/own_throttle.h): true or false, on the clients that draw with
    native_gate_own_predict 'present'; native_gate_own_throttle_rows a whole number 0..3600."""
    failures = []
    value = lua_value(config_text, 'native_gate_own_throttle')
    rows = lua_value(config_text, 'native_gate_own_throttle_rows')
    if value in (None, 'nil', 'false'):
        if rows not in (None, 'nil'):
            failures.append(dict(rule='native_gate_own_throttle_rows needs native_gate_own_throttle', bits=['native_gate_own_throttle']))
        return failures
    modes = lua_modes(value)
    if not modes or any(m not in ('true', 'false', 'nil') for m in modes):
        return [dict(rule='native_gate_own_throttle must be true, false or a per-client list of them', bits=[value])]
    predict = lua_modes(lua_value(config_text, 'native_gate_own_predict') or 'nil')
    if 'present' not in predict:
        failures.append(dict(rule="native_gate_own_throttle needs native_gate_own_predict = 'present'", bits=['native_gate_own_predict']))
    if rows not in (None, 'nil'):
        try:
            number = float(rows)
        except ValueError:
            number = None
        if number is None or number != int(number) or not 0 <= number <= 3600:
            failures.append(dict(rule='native_gate_own_throttle_rows must be a whole number 0..3600', bits=[rows]))
    return failures


def own_solver_rules(config_text, enabled):
    """native_gate_own_solver (determinism/flight/own_solver.h): 'observe', 'present' or 'both' on clients with native_gate_own_predict;
    native_gate_own_solver_state a whole number 0..36000, native_gate_own_solver_near 0..16 (with 'observe' or 'both')."""
    failures = []
    value = lua_value(config_text, 'native_gate_own_solver')
    state = lua_value(config_text, 'native_gate_own_solver_state')
    if value in (None, 'nil', 'false'):
        if state not in (None, 'nil'):
            failures.append(dict(rule='native_gate_own_solver_state needs native_gate_own_solver', bits=['native_gate_own_solver']))
        return failures
    modes = lua_modes(value)
    if not modes or any(m not in ('observe', 'present', 'both', 'false', 'nil') for m in modes):
        return [dict(rule="native_gate_own_solver must be 'observe', 'present', 'both', false or a per-client list of them", bits=[value])]
    predict = lua_modes(lua_value(config_text, 'native_gate_own_predict') or 'nil')
    if not any(m in OWN_PREDICT_MODES and m not in ('false', 'nil') for m in predict):
        failures.append(dict(rule='native_gate_own_solver needs native_gate_own_predict', bits=['native_gate_own_predict']))
    if state not in (None, 'nil'):
        try:
            number = float(state)
        except ValueError:
            number = None
        if number is None or number != int(number) or not 0 <= number <= 36000:
            failures.append(dict(rule='native_gate_own_solver_state must be a whole number 0..36000', bits=[state]))
    near = lua_value(config_text, 'native_gate_own_solver_near')
    if near not in (None, 'nil'):
        if not re.fullmatch(r'\d{1,2}', near) or int(near) > 16 or not any(m in ('observe', 'both') for m in modes):
            failures.append(dict(rule="native_gate_own_solver_near must be a whole number 0..16, with native_gate_own_solver 'observe' or 'both'", bits=[near]))
    return failures


def pilot_death_rules(config_text, enabled):
    """native_gate_pilot_death (players/slots/pilot_death.h, stop reason 163): a stock session; the slot's ship
    comes back only with native_gate_pilot_respawn, a delay in whole ticks."""
    death = lua_value(config_text, 'native_gate_pilot_death')
    respawn = lua_value(config_text, 'native_gate_pilot_respawn')
    suit = lua_value(config_text, 'native_gate_pilot_death_suit')
    failures = []
    if suit is not None and suit not in ('false', 'nil'):
        if suit != 'true':
            failures.append(dict(rule='native_gate_pilot_death_suit must be true', bits=[suit]))
        if death != 'true':
            failures.append(dict(rule='native_gate_pilot_death_suit needs native_gate_pilot_death', bits=['native_gate_pilot_death']))
        if lua_value(config_text, 'native_gate_pilot_present') in (None, 'false', 'nil'):
            failures.append(dict(rule='native_gate_pilot_death_suit needs native_gate_pilot_present', bits=['native_gate_pilot_present']))
        if 'native_gate_pilot_ship_state' not in enabled:
            failures.append(dict(rule='native_gate_pilot_death_suit needs native_gate_pilot_ship_state', bits=['native_gate_pilot_ship_state']))
    hatch = lua_value(config_text, 'native_gate_pilot_death_suit_hatch')
    if hatch is not None and hatch != 'nil':
        if hatch not in ('true', 'false'):
            failures.append(dict(rule='native_gate_pilot_death_suit_hatch must be true or false', bits=[hatch]))
        elif suit != 'true':
            failures.append(dict(rule='native_gate_pilot_death_suit_hatch needs native_gate_pilot_death_suit', bits=['native_gate_pilot_death_suit']))
    stay = lua_value(config_text, 'native_gate_pilot_death_stay')
    if stay is not None and stay != 'nil':
        if stay not in ('true', 'false'):
            failures.append(dict(rule='native_gate_pilot_death_stay must be true or false', bits=[stay]))
        elif suit != 'true':
            failures.append(dict(rule='native_gate_pilot_death_stay needs native_gate_pilot_death_suit', bits=['native_gate_pilot_death_suit']))
    scan_view = lua_value(config_text, 'native_gate_pilot_scan_own_view')
    if scan_view is not None and scan_view != 'nil':
        if scan_view not in ('true', 'false'):
            failures.append(dict(rule='native_gate_pilot_scan_own_view must be true or false', bits=[scan_view]))
        elif scan_view == 'true' and death != 'true':
            failures.append(dict(rule='native_gate_pilot_scan_own_view needs native_gate_pilot_death', bits=['native_gate_pilot_death']))
    if death is not None and death not in ('false', 'nil', 'true'):
        failures.append(dict(rule='native_gate_pilot_death must be true', bits=[death]))
    if death == 'true' and 'native_gate_pilot_stock' not in enabled:
        failures.append(dict(rule='native_gate_pilot_death needs native_gate_pilot_stock', bits=['native_gate_pilot_stock']))
    if respawn is not None and respawn not in ('false', 'nil'):
        if death != 'true':
            failures.append(dict(rule='native_gate_pilot_respawn needs native_gate_pilot_death', bits=['native_gate_pilot_death']))
        if not respawn.isdigit() or not 1 <= int(respawn) <= 8388607:   # PILOT_TICK_MAX, players/input/pilot_inputs.h
            failures.append(dict(rule='native_gate_pilot_respawn must be a delay of 1..8388607 ticks', bits=[respawn]))
    return failures


def pilot_foot_rules(config_text, enabled):
    """native_gate_pilot_foot (players/on_foot/pilot_foot.h, stop reason 185): slot 1 gets up and walks through the stock
    record; a stock session with the UI replay and the UI guard (the docked menu's GetUp is claimed in the guard)."""
    foot = lua_value(config_text, 'native_gate_pilot_foot')
    failures = []
    if foot is None or foot in ('false', 'nil'):
        return failures
    if foot != 'true':
        failures.append(dict(rule='native_gate_pilot_foot must be true', bits=[foot]))
    if 'native_gate_pilot_stock' not in enabled:
        failures.append(dict(rule='native_gate_pilot_foot needs native_gate_pilot_stock', bits=['native_gate_pilot_stock']))
    for name in ('native_gate_ui_replay', 'native_gate_ui_guard'):
        if lua_value(config_text, name) in (None, 'false', 'nil'):
            failures.append(dict(rule=f'native_gate_pilot_foot needs {name}', bits=[name]))
    return failures


def pilot_foot_bodies_rules(config_text, enabled):
    """native_gate_pilot_foot_bodies (players/on_foot/pilot_foot_body.h, stop reason 185): slots 2..N's players in their seats'
    rooms; needs slot 1 on foot and the stock slots. With the death module its kill guard takes a body off before X4's
    kill reaches it (players/on_foot/pilot_foot_body.h)."""
    bodies = lua_value(config_text, 'native_gate_pilot_foot_bodies')
    failures = []
    if bodies is None or bodies in ('false', 'nil'):
        return failures
    if bodies != 'true':
        failures.append(dict(rule='native_gate_pilot_foot_bodies must be true', bits=[bodies]))
    if lua_value(config_text, 'native_gate_pilot_foot') != 'true':
        failures.append(dict(rule='native_gate_pilot_foot_bodies needs native_gate_pilot_foot', bits=['native_gate_pilot_foot']))
    if lua_value(config_text, 'native_gate_pilot_stock_slots') in (None, 'false', 'nil'):
        failures.append(dict(rule='native_gate_pilot_foot_bodies needs native_gate_pilot_stock_slots', bits=['native_gate_pilot_stock_slots']))
    return failures


def pilot_foot_slots_rules(config_text, enabled):
    """native_gate_pilot_foot_slots (players/on_foot/pilot_foot_slots.h, stop reason 185): slots 2..N get up and walk through
    their stock records in their scopes; needs slot 1 on foot and the stock slots. Bodies are optional (they leave the
    tree while anyone is off its seat); so is the death module (a walking slot's ship lost is no death)."""
    walk = lua_value(config_text, 'native_gate_pilot_foot_slots')
    failures = []
    if walk is None or walk in ('false', 'nil'):
        return failures
    if walk != 'true':
        failures.append(dict(rule='native_gate_pilot_foot_slots must be true', bits=[walk]))
    if lua_value(config_text, 'native_gate_pilot_foot') != 'true':
        failures.append(dict(rule='native_gate_pilot_foot_slots needs native_gate_pilot_foot', bits=['native_gate_pilot_foot']))
    if lua_value(config_text, 'native_gate_pilot_stock_slots') in (None, 'false', 'nil'):
        failures.append(dict(rule='native_gate_pilot_foot_slots needs native_gate_pilot_stock_slots', bits=['native_gate_pilot_stock_slots']))
    return failures


UI_REPLAY_FAMILIES = ('travel', 'target', 'orders', 'autopilot', 'dock', 'weapons', 'missiles', 'queue', 'events', 'flight', 'trade', 'missions', 'build',
                      'assets', 'conversation', 'faction', 'inventory')
UI_GUARD_GROUPS = ('flight', 'orders', 'fleet', 'trade', 'faction', 'assets', 'build', 'conflict', 'missions', 'events', 'conversation',
                   'session', 'cheat', 'editor', 'mods', 'reads')   # presentation/ui/replay/ui_guard.h, in its order


def ui_replay_rules(config_text, enabled):
    """native_gate_ui_replay (presentation/ui/replay/ui_replay.h, stop reason 164): true or a list of families (UI_REPLAY_FAMILIES). Every
    client captures its own slot, so every slot is a stock slot; client k's UI must be slot k's (the presentation);
    components travel as runtime IDs, so those must be the same on every client."""
    value = lua_value(config_text, 'native_gate_ui_replay')
    failures = []
    # The UI guard (presentation/ui/replay/ui_guard.h): 'all' or a list of its groups; it rides the replay's local phases and pass.
    guard = lua_value(config_text, 'native_gate_ui_guard')
    if guard not in (None, 'nil', 'false'):
        groups = lua_modes(guard) if guard.startswith('{') else None
        if guard.strip("'\"") != 'all' and (not groups or any(g not in UI_GUARD_GROUPS for g in groups) or len(set(groups)) != len(groups)):
            failures.append(dict(rule='native_gate_ui_guard must be all or a list of ' + ', '.join(UI_GUARD_GROUPS), bits=[guard]))
        if value in (None, 'false', 'nil'):
            failures.append(dict(rule='native_gate_ui_guard needs native_gate_ui_replay', bits=['native_gate_ui_replay']))
    wait = lua_value(config_text, 'native_gate_ui_guard_wait')
    if wait not in (None, 'nil', 'false'):
        groups = lua_modes(wait) if wait.startswith('{') else None
        if wait != 'true' and wait.strip("'\"") != 'count' and (not groups or any(g not in UI_GUARD_GROUPS for g in groups) or len(set(groups)) != len(groups)):
            failures.append(dict(rule="native_gate_ui_guard_wait must be true, 'count' or a list of " + ', '.join(UI_GUARD_GROUPS), bits=[wait]))
        if guard in (None, 'false', 'nil'):
            failures.append(dict(rule='native_gate_ui_guard_wait needs native_gate_ui_guard', bits=['native_gate_ui_guard']))
    for option in ('native_gate_ui_replay_script', 'native_gate_ui_replay_console', 'native_gate_ui_replay_fleet', 'native_gate_ui_replay_min_hull', 'native_gate_ui_trade_fund'):
        if lua_value(config_text, option) not in (None, 'nil', 'false') and value in (None, 'false', 'nil'):
            failures.append(dict(rule=f'{option} needs native_gate_ui_replay', bits=['native_gate_ui_replay']))
    # Test protection of the slot ships (native_gate_ui_replay.xml, MinHull): a whole hull percentage.
    hull = lua_value(config_text, 'native_gate_ui_replay_min_hull')
    if hull not in (None, 'nil') and not (hull.isdigit() and 1 <= int(hull) <= 100):
        failures.append(dict(rule='native_gate_ui_replay_min_hull must be a whole percentage 1..100', bits=[hull]))
    # Test options of the build families (native_gate_ui_build_core.lua): a plan per client, whole credits for the fund.
    names_now = lua_modes(value) if value and value.startswith('{') else []
    for option in ('native_gate_ui_build_script', 'native_gate_ui_build_fund'):
        if lua_value(config_text, option) not in (None, 'nil', 'false') and not ('build' in names_now or 'assets' in names_now):
            failures.append(dict(rule=f'{option} needs native_gate_ui_replay build or assets', bits=['native_gate_ui_replay']))
    fund = lua_value(config_text, 'native_gate_ui_build_fund')
    if fund not in (None, 'nil') and not (fund.isdigit() and 1 <= int(fund) <= 10**9):
        failures.append(dict(rule='native_gate_ui_build_fund must be whole credits 1..1e9', bits=[fund]))
    # The trade family's test fixture (presentation/ui/menus/ui_trade.h): credits for every slot faction that is not `player`, once.
    fund = lua_value(config_text, 'native_gate_ui_trade_fund')
    if fund not in (None, 'nil'):
        if not (fund.isdigit() and 1 <= int(fund) <= 1000000000):
            failures.append(dict(rule='native_gate_ui_trade_fund must be whole credits 1..1000000000', bits=[fund]))
        if value not in (None, 'false', 'nil') and (value == 'true' or 'trade' not in (lua_modes(value) or [])):
            failures.append(dict(rule='native_gate_ui_trade_fund needs the trade family', bits=[value]))
    if value is None or value in ('false', 'nil'):
        return failures
    if value != 'true':
        names = lua_modes(value)
        if not value.startswith('{') or not names or any(n not in UI_REPLAY_FAMILIES for n in names) or len(set(names)) != len(names):
            return failures + [dict(rule='native_gate_ui_replay must be true or a list of ' + ', '.join(UI_REPLAY_FAMILIES), bits=[value])]
        # Missiles fly at the slot's soft target (the target family) from the launchers pilot fire leases (stop 164 otherwise).
        if 'missiles' in names and 'target' not in names:
            failures.append(dict(rule='native_gate_ui_replay missiles needs the target family', bits=[value]))
        if 'missiles' in names and lua_value(config_text, 'native_gate_pilot_fire') in (None, 'false', 'nil'):
            failures.append(dict(rule='native_gate_ui_replay missiles needs native_gate_pilot_fire', bits=['native_gate_pilot_fire']))
        # The build and assets families (presentation/ui/menus/ui_build.h) claim the UI guard's hooks.
        if ('build' in names or 'assets' in names) and guard in (None, 'nil', 'false'):
            failures.append(dict(rule='native_gate_ui_replay build/assets need native_gate_ui_guard', bits=['native_gate_ui_guard']))
        # The faction family (players/factions/ui_faction.h) claims the UI guard's hooks too.
        if 'faction' in names and guard in (None, 'nil', 'false'):
            failures.append(dict(rule='native_gate_ui_replay faction needs native_gate_ui_guard', bits=['native_gate_ui_guard']))
        # Missions and conversations (players/missions/ui_missions.h): the guard's hook captures them, slots 2+ are its refusals.
        guard_text = (guard or '').strip('\'"')
        guard_groups = set(UI_GUARD_GROUPS) if guard_text == 'all' else set(lua_modes(guard) or ()) if guard and guard.startswith('{') else set()
        for family in ('missions', 'conversation'):
            if family in names and family not in guard_groups:
                failures.append(dict(rule=f'native_gate_ui_replay {family} needs native_gate_ui_guard with the {family} group', bits=['native_gate_ui_guard']))
    if lua_value(config_text, 'native_gate_pilot_stock') != 'true' or (lua_value(config_text, 'native_gate_pilot_stock_slots') or '').strip('\'"') != 'all':
        failures.append(dict(rule="native_gate_ui_replay needs native_gate_pilot_stock_slots = 'all'", bits=['native_gate_pilot_stock_slots']))
    if lua_value(config_text, 'native_gate_pilot_present') in (None, 'false', 'nil'):
        failures.append(dict(rule='native_gate_ui_replay needs native_gate_pilot_present', bits=['native_gate_pilot_present']))
    rid = lua_value(config_text, 'native_gate_runtime_ids')
    if rid is None or rid.strip('\'"') in ('false', 'nil', 'observe'):
        failures.append(dict(rule='native_gate_ui_replay needs native_gate_runtime_ids in set mode', bits=['native_gate_runtime_ids']))
    if 'native_gate_world_identities' not in enabled:
        failures.append(dict(rule='native_gate_ui_replay needs native_gate_world_identities', bits=['native_gate_world_identities']))
    return failures


def player_settings_rules(config_text, enabled):
    """native_gate_player_settings_per_slot (presentation/ui/menus/player_settings.h, stop reason 164): true or absent; it rides the UI
    replay's faction family. native_gate_player_settings_spawn = {tick, 'macro'}: the spawn check, with the key."""
    value = lua_value(config_text, 'native_gate_player_settings_per_slot')
    spawn = lua_value(config_text, 'native_gate_player_settings_spawn')
    failures = []
    on = value not in (None, 'false', 'nil')
    if on:
        if value != 'true':
            failures.append(dict(rule='native_gate_player_settings_per_slot must be true', bits=[value]))
        replay = lua_value(config_text, 'native_gate_ui_replay') or ''
        if 'faction' not in (lua_modes(replay) if replay.startswith('{') else []):
            failures.append(dict(rule='native_gate_player_settings_per_slot needs native_gate_ui_replay faction', bits=['native_gate_ui_replay']))
    if spawn not in (None, 'false', 'nil'):
        if not on:
            failures.append(dict(rule='native_gate_player_settings_spawn needs native_gate_player_settings_per_slot',
                                 bits=['native_gate_player_settings_per_slot']))
        m = re.fullmatch(r"\{\s*([0-9]{1,6})\s*,\s*(['\"])([A-Za-z0-9_]+)\2\s*\}", spawn)
        if not m or int(m[1]) < 1:
            failures.append(dict(rule="native_gate_player_settings_spawn must be {tick, 'macro'}", bits=[spawn]))
    return failures


def crash_note_rules(config_text, enabled):
    """native_gate_crash_note (diagnostics/crash_note.h): true or absent."""
    value = lua_value(config_text, 'native_gate_crash_note')
    if value is not None and value not in ('true', 'false', 'nil'):
        return [dict(rule='native_gate_crash_note must be true', bits=[value])]
    return []


def step_watch_rules(config_text, enabled):
    """native_gate_step_watch (diagnostics/watches/step_watch.h): a threshold in ms, 500..600000 (STEP_HANG lines in the crash note,
    so with native_gate_crash_note), or false."""
    value = lua_value(config_text, 'native_gate_step_watch')
    if value is None or value in ('false', 'nil'):
        return []
    if not re.fullmatch(r'[0-9]{3,6}', value) or not 500 <= int(value) <= 600000:
        return [dict(rule='native_gate_step_watch must be a threshold in ms, 500..600000', bits=[value])]
    if lua_value(config_text, 'native_gate_crash_note') != 'true':
        return [dict(rule='native_gate_step_watch writes into the crash note: it needs native_gate_crash_note', bits=['native_gate_crash_note'])]
    return []


def picture_wait_rules(config_text, enabled):
    """native_gate_picture_limit (presentation/render/picture_wait.h): a time in ms, 1..5000, or false; native_gate_picture_desk
    (test only): {kind 1..2, ms 1..5000, from, to}."""
    failures = []
    value = lua_value(config_text, 'native_gate_picture_limit')
    if value not in (None, 'false', 'nil') and not (re.fullmatch(r'[0-9]{1,4}', value) and 1 <= int(value) <= 5000):
        failures.append(dict(rule='native_gate_picture_limit must be a time in ms, 1..5000', bits=[value]))
    desk = lua_value(config_text, 'native_gate_picture_desk')
    if desk not in (None, 'false', 'nil'):
        found = re.fullmatch(r'\{\s*([12])\s*,\s*([0-9]{1,4})\s*,\s*([0-9]{1,7})\s*,\s*([0-9]{1,7})\s*\}', desk)
        if not found or not 1 <= int(found[2]) <= 5000 or int(found[3]) >= int(found[4]):
            failures.append(dict(rule='native_gate_picture_desk must be {kind 1..2, ms 1..5000, from, to}', bits=[desk]))
    return failures


def framegen_left_rules(config_text, enabled):
    """native_gate_framegen_left (presentation/render/framegen_left.h): true or false."""
    value = lua_value(config_text, 'native_gate_framegen_left')
    if value in (None, 'true', 'false', 'nil'):
        return []
    return [dict(rule='native_gate_framegen_left must be true or false', bits=[value])]


def held_sound_rules(config_text, enabled):
    """native_gate_held_sound (presentation/ui/held_sound.h): true or false."""
    value = lua_value(config_text, 'native_gate_held_sound')
    if value in (None, 'true', 'false', 'nil'):
        return []
    return [dict(rule='native_gate_held_sound must be true or false', bits=[value])]


def call_open_rules(config_text, enabled):
    """native_gate_call_open (presentation/ui/call_open.h): true or false."""
    value = lua_value(config_text, 'native_gate_call_open')
    if value in (None, 'true', 'false', 'nil'):
        return []
    return [dict(rule='native_gate_call_open must be true or false', bits=[value])]


def render_fps_rules(config_text, enabled):
    """native_gate_render_fps (presentation/render/render_frames.h): an integer above the tick rate (at most 360) and
    every module a render-only frame relies on; the gate also caps the rate at X4's own frame-rate target."""
    value = lua_value(config_text, 'native_gate_render_fps')
    if value is None or value in ('false', 'nil'):
        return []
    failures = []
    hz = lua_value(config_text, 'native_gate_tick_hz')
    if not re.fullmatch(r'[0-9]{1,3}', value) or not hz or not re.fullmatch(r'[0-9]{1,3}', hz) or not int(hz) < int(value) <= 360:
        failures.append(dict(rule='native_gate_render_fps must be an integer above native_gate_tick_hz, at most 360', bits=[value, hz]))
    missing = [name for name in ('native_gate_serial_pathing', 'native_gate_radar_serial', 'native_gate_render_rng_split') if name not in enabled]
    for name in ('native_gate_mass_traffic', 'native_gate_region_pass'):
        if (lua_value(config_text, name) or '').strip('\'"') not in ('true', 'sync'):
            missing.append(name + " = 'sync'")
    lookahead = lua_value(config_text, 'native_gate_lookahead')
    # Protocol 4 (a fixed window) or protocol 5 ('adaptive'): the render-only frames' gap runs over either permit ring.
    if not lookahead or not (re.fullmatch(r'[1-8]', lookahead) or lookahead.strip('\'"') == 'adaptive'):
        missing.append('native_gate_lookahead')
    if 'native_gate_runtime_ids' in enabled and 'native_gate_runtime_ids_local' not in enabled:
        missing.append('native_gate_runtime_ids_local')
    if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
        missing.append('native_gate_snapshot_sha')
    if missing:
        failures.append(dict(rule='native_gate_render_fps needs serial pathing, radar serial, the render RNG split, '
                                  'mass traffic and region pass sync, the lookahead wire, the snapshot boot '
                                  'and, with runtime IDs, their local lists', bits=missing))
    return failures


def render_display_rules(config_text, enabled):
    """native_gate_render_camera / native_gate_render_motion (presentation/render/render_display.h): true, 'extrapolate' or
    'interpolate', each on top of native_gate_render_fps; native_gate_render_display_rows needs one of them."""
    failures = []
    fps = lua_value(config_text, 'native_gate_render_fps')
    armed = []
    for name in ('native_gate_render_camera', 'native_gate_render_motion'):
        value = lua_value(config_text, name)
        if value is None or value in ('false', 'nil'):
            continue
        armed.append(name)
        if value not in ('true', "'extrapolate'", '"extrapolate"', "'interpolate'", '"interpolate"'):
            failures.append(dict(rule=f"{name} must be true, 'extrapolate' or 'interpolate'", bits=[value]))
        if fps is None or fps in ('false', 'nil'):
            failures.append(dict(rule=f'{name} needs native_gate_render_fps', bits=['native_gate_render_fps']))
    rows = lua_value(config_text, 'native_gate_render_display_rows')
    if rows is not None and rows not in ('false', 'nil'):
        if rows != 'true':
            failures.append(dict(rule='native_gate_render_display_rows must be true', bits=[rows]))
        if not armed:
            failures.append(dict(rule='native_gate_render_display_rows needs native_gate_render_camera or native_gate_render_motion',
                                 bits=['native_gate_render_camera', 'native_gate_render_motion']))
    # native_gate_render_clock (presentation/render/render_display.h): 'best' (absent), 'gap', 'auto', 'smooth' or 'steady', on top of native_gate_render_fps.
    clock = lua_value(config_text, 'native_gate_render_clock')
    if clock is not None and clock != 'nil':
        if clock not in ("'gap'", '"gap"', "'steady'", '"steady"', "'smooth'", '"smooth"', "'auto'", '"auto"', "'best'", '"best"'):
            failures.append(dict(rule="native_gate_render_clock must be 'auto', 'best', 'gap', 'smooth' or 'steady'", bits=[clock]))
        if fps is None or fps in ('false', 'nil'):
            failures.append(dict(rule='native_gate_render_clock needs native_gate_render_fps', bits=['native_gate_render_fps']))
    # native_gate_render_pacing (presentation/render/render_frames.h): 'even' (absent), 'classic' or 'frames'; native_gate_render_background_fps
    # an integer up to 360; native_gate_render_display_test (test only) an integer 50..1000; all on top of native_gate_render_fps.
    pacing, background = lua_value(config_text, 'native_gate_render_pacing'), lua_value(config_text, 'native_gate_render_background_fps')
    if pacing is not None and pacing != 'nil' and pacing.strip('\'"') not in ('even', 'classic', 'frames', 'front'):
        failures.append(dict(rule="native_gate_render_pacing must be 'even', 'classic', 'frames' or 'front'", bits=[pacing]))
    if background is not None and background != 'nil' and (not re.fullmatch(r'[0-9]{1,3}', background) or int(background) > 360):
        failures.append(dict(rule='native_gate_render_background_fps must be an integer up to 360', bits=[background]))
    display = lua_value(config_text, 'native_gate_render_display_test')
    if display is not None and display != 'nil' and (not re.fullmatch(r'[0-9]{1,4}', display) or not (int(display) == 0 or 50 <= int(display) <= 1000)):
        failures.append(dict(rule='native_gate_render_display_test must be an integer 50..1000', bits=[display]))
    for name, value in (('native_gate_render_pacing', pacing), ('native_gate_render_background_fps', background), ('native_gate_render_display_test', display)):
        if value is not None and value != 'nil' and (fps is None or fps in ('false', 'nil')):
            failures.append(dict(rule=name + ' needs native_gate_render_fps', bits=['native_gate_render_fps']))
    # native_gate_render_wide (presentation/render/render_display.h, stage 3 beyond the camera's zone): true, false or 'far' (the gate's own
    # when absent), on top of stage 3.
    far = lua_value(config_text, 'native_gate_render_wide')
    if far is not None and far != 'nil':
        if far not in ('true', 'false', "'far'", '"far"'):
            failures.append(dict(rule="native_gate_render_wide must be true, false or 'far'", bits=[far]))
        motion = lua_value(config_text, 'native_gate_render_motion')
        if motion is None or motion in ('false', 'nil'):
            failures.append(dict(rule='native_gate_render_wide needs native_gate_render_motion', bits=['native_gate_render_motion']))
    # native_gate_render_smooth_watch (presentation/render/render_smooth.h, a diagnostic): true, on the render RNG split's wrapper.
    watch = lua_value(config_text, 'native_gate_render_smooth_watch')
    if watch is not None and watch not in ('false', 'nil'):
        if watch != 'true':
            failures.append(dict(rule='native_gate_render_smooth_watch must be true', bits=[watch]))
        if 'native_gate_render_rng_split' not in enabled:
            failures.append(dict(rule='native_gate_render_smooth_watch needs native_gate_render_rng_split', bits=['native_gate_render_rng_split']))
    # native_gate_crowd_watch (diagnostics/watches/crowd_watch.h, a diagnostic): true.
    crowd = lua_value(config_text, 'native_gate_crowd_watch')
    if crowd is not None and crowd not in ('false', 'nil', 'true'):
        failures.append(dict(rule='native_gate_crowd_watch must be true', bits=[crowd]))
    # native_gate_render_radar (presentation/render/render_radar.h): true, 'rotate', 'rotate_sim' (0.25.1's model, an A/B) or 'observe',
    # on the render RNG split's wrapper.
    radar = lua_value(config_text, 'native_gate_render_radar')
    if radar is not None and radar not in ('false', 'nil'):
        if radar not in ('true', "'rotate'", '"rotate"', "'rotate_sim'", '"rotate_sim"', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_render_radar must be true, 'rotate', 'rotate_sim' or 'observe'", bits=[radar]))
        if 'native_gate_render_rng_split' not in enabled:
            failures.append(dict(rule='native_gate_render_radar needs native_gate_render_rng_split', bits=['native_gate_render_rng_split']))
    # native_gate_render_radar_bars (presentation/render/render_radar/bars.h): true, 'drawn', 'observe' or false, with native_gate_render_radar.
    bars = lua_value(config_text, 'native_gate_render_radar_bars')
    if bars is not None and bars not in ('false', 'nil'):
        if bars not in ('true', "'drawn'", '"drawn"', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_render_radar_bars must be true, 'drawn', 'observe' or false", bits=[bars]))
        if 'native_gate_render_radar' not in enabled:
            failures.append(dict(rule='native_gate_render_radar_bars needs native_gate_render_radar', bits=['native_gate_render_radar']))
    # native_gate_render_shots (presentation/render/render_shots.h): true, 'lead', 'motion' or 'probe', on top of stage 3 and the bullet Move wrapper.
    shots = lua_value(config_text, 'native_gate_render_shots')
    if shots is not None and shots not in ('false', 'nil'):
        if shots not in ('true', "'lead'", '"lead"', "'motion'", '"motion"', "'probe'", '"probe"'):
            failures.append(dict(rule="native_gate_render_shots must be true, 'lead', 'motion' or 'probe'", bits=[shots]))
        missing = [k for k in ('native_gate_render_motion',) if k not in armed]
        if 'native_gate_bullet_rng' not in enabled and 'native_gate_bullet_diag' not in enabled:
            missing.append('native_gate_bullet_rng')
        if missing:
            failures.append(dict(rule='native_gate_render_shots needs native_gate_render_motion and native_gate_bullet_rng', bits=missing))
    # native_gate_render_foot (presentation/render/render_foot.h): true, 'move', 'follow' or 'carry' on top of stages 2 and 3; 'observe' on the render RNG split.
    foot = lua_value(config_text, 'native_gate_render_foot')
    if foot is not None and foot not in ('false', 'nil'):
        if foot not in ('true', "'move'", '"move"', "'follow'", '"follow"', "'carry'", '"carry"', "'cycle'", '"cycle"', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_render_foot must be true, 'move', 'follow', 'carry', 'cycle' or 'observe'", bits=[foot]))
        elif foot in ("'observe'", '"observe"'):
            if 'native_gate_render_rng_split' not in enabled:
                failures.append(dict(rule='native_gate_render_foot observe needs native_gate_render_rng_split', bits=['native_gate_render_rng_split']))
        else:
            missing = [k for k in ('native_gate_render_motion', 'native_gate_render_camera') if k not in armed]
            if missing:
                failures.append(dict(rule='native_gate_render_foot needs native_gate_render_motion and native_gate_render_camera', bits=missing))
    foot_rows = lua_value(config_text, 'native_gate_render_foot_rows')
    if foot_rows is not None and foot_rows not in ('false', 'nil'):
        if foot_rows != 'true':
            failures.append(dict(rule='native_gate_render_foot_rows must be true', bits=[foot_rows]))
        if foot is None or foot in ('false', 'nil'):
            failures.append(dict(rule='native_gate_render_foot_rows needs native_gate_render_foot', bits=['native_gate_render_foot']))
    # native_gate_foot_figure_pivot (presentation/render/render_foot.h, "The pivot"): true, 'on', false or 'off', on top of
    # native_gate_render_foot 'follow', 'carry' or 'cycle' (the figures it draws are the followed ones).
    pivot = lua_value(config_text, 'native_gate_foot_figure_pivot')
    if pivot is not None and pivot not in ('false', 'nil', "'off'", '"off"'):
        if pivot not in ('true', "'on'", '"on"'):
            failures.append(dict(rule="native_gate_foot_figure_pivot must be true, 'on', false or 'off'", bits=[pivot]))
        if foot not in ("'follow'", '"follow"', "'carry'", '"carry"', "'cycle'", '"cycle"'):
            failures.append(dict(rule="native_gate_foot_figure_pivot needs native_gate_render_foot 'follow', 'carry' or 'cycle'",
                                 bits=['native_gate_render_foot']))
    # native_gate_foot_predict (players/on_foot/foot_predict.h): true, 'present' or 'observe', on top of stage 2 (the camera).
    fpred = lua_value(config_text, 'native_gate_foot_predict')
    if fpred is not None and fpred not in ('false', 'nil'):
        if fpred not in ('true', "'present'", '"present"', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_foot_predict must be true, 'present' or 'observe'", bits=[fpred]))
        if 'native_gate_render_camera' not in armed:
            failures.append(dict(rule='native_gate_foot_predict needs native_gate_render_camera', bits=['native_gate_render_camera']))
    fpred_rows = lua_value(config_text, 'native_gate_foot_predict_rows')
    if fpred_rows is not None and fpred_rows not in ('false', 'nil'):
        if fpred_rows != 'true':
            failures.append(dict(rule='native_gate_foot_predict_rows must be true', bits=[fpred_rows]))
        if fpred is None or fpred in ('false', 'nil'):
            failures.append(dict(rule='native_gate_foot_predict_rows needs native_gate_foot_predict', bits=['native_gate_foot_predict']))
    # native_gate_walk_smooth (presentation/render/walk_smooth.h): true, 'on', 'observe' or 'off', on top of native_gate_foot_predict.
    wsm = lua_value(config_text, 'native_gate_walk_smooth')
    if wsm is not None and wsm not in ('false', 'nil', "'off'", '"off"'):
        if wsm not in ('true', "'on'", '"on"', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_walk_smooth must be true, 'on', 'observe' or 'off'", bits=[wsm]))
        if fpred is None or fpred in ('false', 'nil'):
            failures.append(dict(rule='native_gate_walk_smooth needs native_gate_foot_predict', bits=['native_gate_foot_predict']))
    wsm_rows = lua_value(config_text, 'native_gate_walk_smooth_rows')
    if wsm_rows is not None and wsm_rows not in ('false', 'nil'):
        if wsm_rows != 'true':
            failures.append(dict(rule='native_gate_walk_smooth_rows must be true', bits=[wsm_rows]))
        if wsm is None or wsm in ('false', 'nil', "'off'", '"off"'):
            failures.append(dict(rule='native_gate_walk_smooth_rows needs native_gate_walk_smooth', bits=['native_gate_walk_smooth']))
    # native_gate_render_midstep (presentation/render/render_midstep.h): true, on top of native_gate_render_fps (its requirements and guards).
    tlook_rows = lua_value(config_text, 'native_gate_talk_look_rows')
    if tlook_rows is not None and tlook_rows not in ('false', 'nil'):
        if tlook_rows != 'true':
            failures.append(dict(rule='native_gate_talk_look_rows must be true', bits=[tlook_rows]))
        tlook = lua_value(config_text, 'native_gate_talk_look')
        if tlook in ('false', 'nil'):
            failures.append(dict(rule='native_gate_talk_look_rows needs native_gate_talk_look', bits=['native_gate_talk_look']))
    midstep = lua_value(config_text, 'native_gate_render_midstep')
    if midstep is not None and midstep not in ('false', 'nil'):
        if midstep != 'true':
            failures.append(dict(rule='native_gate_render_midstep must be true', bits=[midstep]))
        if fps is None or fps in ('false', 'nil'):
            failures.append(dict(rule='native_gate_render_midstep needs native_gate_render_fps', bits=['native_gate_render_fps']))
    # native_gate_ui_frames (presentation/ui/ui_frames.h): true or 'observe', on top of native_gate_render_fps (its extra frames).
    ui_frames = lua_value(config_text, 'native_gate_ui_frames')
    if ui_frames is not None and ui_frames not in ('false', 'nil'):
        if ui_frames not in ('true', "'observe'", '"observe"'):
            failures.append(dict(rule="native_gate_ui_frames must be true or 'observe'", bits=[ui_frames]))
        if fps is None or fps in ('false', 'nil'):
            failures.append(dict(rule='native_gate_ui_frames needs native_gate_render_fps', bits=['native_gate_render_fps']))
    return failures


HYBRID_KEYS = re.compile(r'(owners|tick|poses)\s*=\s*(\{[^{}]*\}|[^,{}]+)')


def hybrid_rules(config_text, enabled):
    """native_gate_hybrid = {owners={k,...}, tick=T, poses=P} (determinism/attention/hybrid.h, stop reason 187): owner slots 1..8
    among the pilot slots, each once, T >= 2, P 0..5 (default 4); view points 'players', pilot slots and the protocol 3
    input wire (the 'hybrid' input section). The census filter needs native_gate_world_hash_stride (not required)."""
    value = lua_value(config_text, 'native_gate_hybrid')
    if value is None or value in ('nil', 'false'):
        return []
    found = HYBRID_KEYS.findall(value) if value.startswith('{') and value.endswith('}') else []
    rest = HYBRID_KEYS.sub('', value[1:-1]).replace(',', '').strip() if found else value
    values = {k: v.strip() for k, v in found}
    owners = [o.strip() for o in values.get('owners', '{}')[1:-1].split(',') if o.strip()] if 'owners' in values else []
    tick, poses = values.get('tick', ''), values.get('poses', '4')
    if (not found or rest or len(values) != len(found) or not owners or not all(o.isdigit() for o in owners) or
            len(set(owners)) != len(owners) or any(not 1 <= int(o) <= 8 for o in owners) or
            not re.fullmatch(r'[0-9]{1,7}', tick) or int(tick) < 2 or not re.fullmatch(r'[0-5]', poses)):
        return [dict(rule='native_gate_hybrid must be {owners={k,...},tick=T,poses=P}: owner slots 1..8 once each, T >= 2, P 0..5',
                     bits=[value])]
    failures = []
    if (lua_value(config_text, 'native_gate_view_points') or '').strip('\'"') not in ('players', 'true'):
        failures.append(dict(rule="native_gate_hybrid needs native_gate_view_points = 'players'", bits=['native_gate_view_points']))
    pilots = len(lua_modes(lua_value(config_text, 'native_gate_pilot_slots')))
    if not pilots or any(int(o) > pilots for o in owners):
        failures.append(dict(rule='native_gate_hybrid owners must be pilot slots (native_gate_pilot_slots)', bits=['native_gate_pilot_slots']))
    if not re.search(r'X4LAN_CONFIG\.native_gate_clients\s*=\s*(?:[2-8]\b|@X4LANE_CLIENTS@)', config_text):
        failures.append(dict(rule='native_gate_hybrid needs the protocol 3 input wire (native_gate_clients)', bits=['native_gate_clients']))
    return failures


def pilot_slots_room_attention_rules(config_text, enabled):
    """native_gate_pilot_slots_room_attention (players/slots/pilot_room_attention.h): a seated slot 2..N's player's room is
    inroom, as X4 makes its own player's. Its hooks go in with the stock slots' hooks, so it needs native_gate_pilot_stock
    and native_gate_pilot_stock_slots."""
    value = lua_value(config_text, 'native_gate_pilot_slots_room_attention')
    failures = []
    first = lua_value(config_text, 'native_gate_room_attention_player1')
    if first is not None and first not in ('true', 'false', 'nil'):
        failures.append(dict(rule='native_gate_room_attention_player1 must be true or false', bits=[first]))
    if first == 'true' and value != 'true':
        failures.append(dict(rule='native_gate_room_attention_player1 needs native_gate_pilot_slots_room_attention',
                             bits=['native_gate_pilot_slots_room_attention']))
    if value is None or value in ('false', 'nil'):
        return failures
    if value != 'true':
        failures.append(dict(rule='native_gate_pilot_slots_room_attention must be true', bits=[value]))
    if 'native_gate_pilot_stock' not in enabled:
        failures.append(dict(rule='native_gate_pilot_slots_room_attention needs native_gate_pilot_stock', bits=['native_gate_pilot_stock']))
    if lua_value(config_text, 'native_gate_pilot_stock_slots') in (None, 'false', 'nil'):
        failures.append(dict(rule='native_gate_pilot_slots_room_attention needs native_gate_pilot_stock_slots',
                             bits=['native_gate_pilot_stock_slots']))
    return failures


def probe_rules(config_text, enabled):
    """Prerequisites of options native_gate_probe.lua arms after the boot."""
    failures = []
    if re.search(r'X4LAN_CONFIG\.native_gate_navmesh_post_observe\s*=', config_text):
        from navmesh_post_config import validate_window
        match = re.search(r'X4LAN_CONFIG\.native_gate_navmesh_post_observe\s*=\s*\{\s*(\d+)\s*,\s*(\d+)\s*\}', config_text)
        try:
            if not match:
                raise ValueError('navmesh post observer requires an inclusive FIRST LAST window')
            validate_window([int(value) for value in match.groups()])
        except ValueError as error:
            failures.append(dict(rule=str(error), bits=['native_gate_navmesh_post_observe']))
        if 'native_gate_world_identities' not in enabled or not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='navmesh post observer needs saved identities and a snapshot',
                                 bits=['native_gate_world_identities', 'native_gate_snapshot_sha']))
    if re.search(r'X4LAN_CONFIG\.native_gate_economy_watch(?:_window)?\s*=', config_text):
        from economy_watch_config import validate_configuration
        saved_match = re.search(r"X4LAN_CONFIG\.native_gate_economy_watch\s*=\s*['\"]([0-9a-f]+)['\"]", config_text)
        window_match = re.search(r'X4LAN_CONFIG\.native_gate_economy_watch_window\s*=\s*\{\s*(\d+)\s*,\s*(\d+)\s*\}', config_text)
        saved = saved_match.group(1) if saved_match else None
        window = [int(value) for value in window_match.groups()] if window_match else None
        try:
            validate_configuration(saved, window)
            if saved is None and window is None:
                raise ValueError('economy watch configuration is malformed')
        except ValueError as error:
            failures.append(dict(rule=str(error), bits=['native_gate_economy_watch', 'native_gate_economy_watch_window']))
        if 'native_gate_world_identities' not in enabled or not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='economy watch needs saved identities and a snapshot', bits=['native_gate_world_identities', 'native_gate_snapshot_sha']))
    if re.search(r'X4LAN_CONFIG\.native_gate_world_motion_(?:watch|window)\s*=', config_text):
        from world_motion_evidence import configured_watch
        try:
            configured_watch(config_text)
        except ValueError as error:
            failures.append(dict(rule=str(error), bits=['native_gate_world_motion_watch', 'native_gate_world_motion_window']))
        if 'native_gate_world_identities' not in enabled or not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='world motion watch needs saved identities and a snapshot', bits=['native_gate_world_identities', 'native_gate_snapshot_sha']))
    for rule in (predict_rules, hit_claim_rules, pilot_fire_rules, capture_source_rules, pilot_stock_rules, pilot_present_rules,
                 pilot_death_rules, pilot_foot_rules, pilot_foot_bodies_rules, pilot_foot_slots_rules, pilot_slots_room_attention_rules,
                 ui_replay_rules,
                 player_settings_rules, crash_note_rules, step_watch_rules, picture_wait_rules, framegen_left_rules, held_sound_rules, call_open_rules, render_fps_rules, render_display_rules, own_predict_rules, own_solver_rules, own_throttle_rules, hybrid_rules):
        failures += rule(config_text, enabled)
    if lua_value(config_text, 'native_gate_pilot_stock_script') is not None and 'native_gate_pilot_stock' not in enabled:
        failures.append(dict(rule='native_gate_pilot_stock_script needs native_gate_pilot_stock', bits=['native_gate_pilot_stock']))
    # Virtual players step 3 spike: the construction tick belongs to 'construct' and is an admitted tick 2..18000.
    due = lua_value(config_text, 'native_gate_virtual_players_construct_tick')
    if due is not None and due != 'nil':
        if (lua_value(config_text, 'native_gate_virtual_players') or '').strip('\'"') != 'construct':
            failures.append(dict(rule="native_gate_virtual_players_construct_tick needs native_gate_virtual_players = 'construct'",
                                 bits=['native_gate_virtual_players']))
        if not re.fullmatch(r'[0-9]{1,5}', due) or not 2 <= int(due) <= 18000:
            failures.append(dict(rule='native_gate_virtual_players_construct_tick must be an admitted tick 2..18000', bits=[due]))
    def on(name):
        """A required option is on when it is true or set to a mode (native_gate_path_transforms = 'sim'), not false or nil."""
        if name in enabled:
            return True
        return any(v.strip('\'"') not in ('false', 'nil') for v in re.findall(r'X4LAN_CONFIG\.' + name + r'\s*=\s*([^\s;]+)', config_text))
    for option, (values, required) in PROBE_REQUIRES_ALL.items():
        for value in re.findall(r'X4LAN_CONFIG\.' + option + r'\s*=\s*([^\s;]+)', config_text):
            value = value.strip('\'"')
            if value in ('false', 'nil'): continue
            if value not in values:
                failures.append(dict(rule=f'{option} must be {", ".join(values)}', bits=[value]))
            missing = [name for name in required if not on(name)]
            if missing:
                failures.append(dict(rule=f'{option} needs {", ".join(required)}', bits=missing))
            if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
                failures.append(dict(rule=f'{option} needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    for option, (values, modules, wrapper) in PROBE_OPTIONS.items():
        for value in re.findall(r'X4LAN_CONFIG\.' + option + r'\s*=\s*([^\s;]+)', config_text):
            value = value.strip('\'"')
            if value == 'false': continue
            if value not in values:
                failures.append(dict(rule=f'{option} must be {", ".join(values)}', bits=[value]))
            if modules and not enabled & set(modules):
                failures.append(dict(rule=f'{option} counts in the {wrapper} Move wrapper', bits=[' or '.join(modules)]))
            if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
                failures.append(dict(rule=f'{option} needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    if re.search(r'X4LAN_CONFIG\.native_gate_nav_probe_init\s*=\s*true\b', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_nav_cadence\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_nav_probe_init needs native_gate_nav_cadence', bits=['native_gate_nav_cadence']))
    if re.search(r'X4LAN_CONFIG\.native_gate_nav_params_init\s*=\s*true\b', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_nav_cadence\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_nav_params_init needs native_gate_nav_cadence', bits=['native_gate_nav_cadence']))
    if re.search(r'X4LAN_CONFIG\.native_gate_nav_mesh_release\s*=\s*[\'"]agreed[\'"]', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_clients\s*=\s*(?:[2-8]\b|@X4LANE_CLIENTS@)', config_text):
            failures.append(dict(rule="native_gate_nav_mesh_release = 'agreed' needs the protocol 3 input wire (native_gate_clients)",
                                 bits=['native_gate_clients']))
        if not re.search(r"X4LAN_CONFIG\.native_gate_nav_mesh\s*=\s*['\"]async['\"]", config_text):
            failures.append(dict(rule="native_gate_nav_mesh_release = 'agreed' needs native_gate_nav_mesh = 'async'",
                                 bits=['native_gate_nav_mesh']))
    if re.search(r'X4LAN_CONFIG\.native_gate_nav_octree\s*=\s*[\'"]agreed[\'"]', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_clients\s*=\s*(?:[2-8]\b|@X4LANE_CLIENTS@)', config_text):
        failures.append(dict(rule="native_gate_nav_octree = 'agreed' needs the protocol 3 input wire (native_gate_clients)",
                             bits=['native_gate_clients']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_nav_octree_delay\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 3600:
            failures.append(dict(rule='native_gate_nav_octree_delay must be a tick count 1..3600', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_nav_octree\s*=\s*[\'"]deadline[\'"]', config_text):
            failures.append(dict(rule="native_gate_nav_octree_delay needs native_gate_nav_octree = 'deadline'", bits=['native_gate_nav_octree']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_command_order\s*=\s*([^\s;]+)', config_text):
        value = value.strip('\'"')
        if value in ('false', 'nil'): continue
        if value not in ('observe', 'sort'):
            failures.append(dict(rule='native_gate_command_order must be observe or sort', bits=[value]))
        if 'native_gate_serial_pathing' not in enabled:
            failures.append(dict(rule='native_gate_command_order needs native_gate_serial_pathing', bits=['native_gate_serial_pathing']))
        if value == 'sort' and 'native_gate_travel_snapshot' not in enabled:
            failures.append(dict(rule='native_gate_command_order sort needs native_gate_travel_snapshot (the late-splice join)',
                                 bits=['native_gate_travel_snapshot']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_command_order needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_tempzone_order\s*=\s*([^\s;]+)', config_text):
        if value.strip('\'"') in ('true', 'order') and not ({'native_gate_travel_snapshot', 'native_gate_travel_determinism'} & set(enabled)):
            failures.append(dict(rule='native_gate_tempzone_order order needs native_gate_travel_snapshot or native_gate_travel_determinism '
                                      '(complete pathing command-list splices)',
                                 bits=['native_gate_travel_snapshot', 'native_gate_travel_determinism']))
    # Pathing agents in parallel (determinism/navigation/path_parallel.h): a helper count 0..31; it takes over the travel module's
    # recorded batches and replays the inline mode (with its count rule), so it needs both and refuses the travel snapshot.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_path_parallel\s*=\s*([^\s;]+)', config_text):
        value = value.strip('\'"')
        if value in ('false', 'nil'): continue
        if value != 'true' and (not re.fullmatch(r'\d+', value) or int(value) > 31):
            failures.append(dict(rule='native_gate_path_parallel must be a helper count 0..31 or true', bits=[value]))
        if 'native_gate_travel_determinism' not in enabled:
            failures.append(dict(rule='native_gate_path_parallel needs native_gate_travel_determinism (its RunPass queue hook)',
                                 bits=['native_gate_travel_determinism']))
        if 'native_gate_travel_snapshot' in enabled:
            failures.append(dict(rule='native_gate_path_parallel excludes native_gate_travel_snapshot (it replays the inline mode)',
                                 bits=['native_gate_travel_snapshot']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_path_budget\s*=\s*\d', config_text):
            failures.append(dict(rule='native_gate_path_parallel needs native_gate_path_budget (the count rule it replays)',
                                 bits=['native_gate_path_budget']))
    # Keyed turns (determinism/navigation/path_parallel.h): a step period 1..48, in the parallel pass (inline deals X4's turns).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_path_keyed\s*=\s*([^\s;]+)', config_text):
        if value in ('false', 'nil', '0'): continue
        if not re.fullmatch(r'\d+', value) or int(value) > 48:
            failures.append(dict(rule='native_gate_path_keyed must be a step period 1..48', bits=[value]))
        if re.search(r'X4LAN_CONFIG\.native_gate_path_parallel\s*=\s*(false|nil)', config_text):
            failures.append(dict(rule='native_gate_path_keyed needs native_gate_path_parallel', bits=['native_gate_path_parallel']))
    # Dock paths in one group (lockstep_path_parallel.h): true, 'observe' or false, in the parallel pass only.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_dock_path_group\s*=\s*([^\s;]+)', config_text):
        if value in ('false', 'nil'): continue
        if value.strip('\'"') not in ('true', 'observe'):
            failures.append(dict(rule='native_gate_dock_path_group must be true, observe or false', bits=[value]))
        if re.search(r'X4LAN_CONFIG\.native_gate_path_parallel\s*=\s*(false|nil)', config_text):
            failures.append(dict(rule='native_gate_dock_path_group needs native_gate_path_parallel', bits=['native_gate_path_parallel']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_path_parallel_order\s*=\s*([^\s;]+)', config_text):
        if value.strip('\'"') not in ('size', 'forward', 'reverse'):
            failures.append(dict(rule='native_gate_path_parallel_order must be size, forward or reverse', bits=[value]))
    # native_gate_tempzone_live changes how 'order' grants; 'observe' grants nothing (the probe refuses it there too).
    tempzone_modes = [value.strip('\'"') for value in re.findall(r'X4LAN_CONFIG\.native_gate_tempzone_order\s*=\s*([^\s;]+)', config_text)]
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_tempzone_live\s*=\s*([^\s;]+)', config_text):
        if value.strip('\'"') == 'true' and not any(mode in ('true', 'order') for mode in tempzone_modes):
            failures.append(dict(rule="native_gate_tempzone_live needs native_gate_tempzone_order 'order'",
                                 bits=['native_gate_tempzone_order']))
    # native_gate_tempzone_near changes where a ship asks in 'order' (the probe refuses it elsewhere).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_tempzone_near\s*=\s*([^\s;]+)', config_text):
        if value.strip('\'"') == 'true' and not any(mode in ('true', 'order') for mode in tempzone_modes):
            failures.append(dict(rule="native_gate_tempzone_near needs native_gate_tempzone_order 'order'",
                                 bits=['native_gate_tempzone_order']))
    # native_gate_tempzone_record answers the region pass's cell zones in 'order' (it needs the synced region pass too).
    region_modes = [value.strip('\'"') for value in re.findall(r'X4LAN_CONFIG\.native_gate_region_pass\s*=\s*([^\s;]+)', config_text)]
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_tempzone_record\s*=\s*([^\s;]+)', config_text):
        if value.strip('\'"') == 'true' and not any(mode in ('true', 'order') for mode in tempzone_modes):
            failures.append(dict(rule="native_gate_tempzone_record needs native_gate_tempzone_order 'order'",
                                 bits=['native_gate_tempzone_order']))
        if value.strip('\'"') == 'true' and not any(mode in ('true', 'sync') for mode in region_modes):
            failures.append(dict(rule="native_gate_tempzone_record needs native_gate_region_pass 'sync'",
                                 bits=['native_gate_region_pass']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_gravidar_wide\s*=\s*([^\s;]+)', config_text):
        missing = [name for name in ('native_gate_radar_serial', 'native_gate_world_identities') if name not in enabled]
        if value.strip('\'"') == 'sort' and missing:
            failures.append(dict(rule='native_gate_gravidar_wide sort needs native_gate_radar_serial, native_gate_world_identities '
                                      '(the gated Gravidar publish, zone keys)', bits=missing))
    if re.search(r'X4LAN_CONFIG\.native_gate_actor_rng_rows\s*=\s*true\b', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_actor_rng_all\s*=\s*true\b', config_text):
        failures.append(dict(rule='native_gate_actor_rng_rows needs native_gate_actor_rng_all', bits=['native_gate_actor_rng_all']))
    if re.search(r'X4LAN_CONFIG\.native_gate_command_order_rows\s*=\s*true\b', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_command_order\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_command_order_rows needs native_gate_command_order', bits=['native_gate_command_order']))
    if re.search(r'X4LAN_CONFIG\.native_gate_nav_player\s*=\s*true\b', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_nav_cadence\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_nav_player needs native_gate_nav_cadence', bits=['native_gate_nav_cadence']))
    if re.search(r'X4LAN_CONFIG\.native_gate_viewpoint_policy\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_(?:mass_traffic|highway)_camera\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_viewpoint_policy needs native_gate_mass_traffic_camera or native_gate_highway_camera',
                             bits=['native_gate_mass_traffic_camera', 'native_gate_highway_camera']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_rows\s*=\s*true\b', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_view_rows needs native_gate_view_points', bits=['native_gate_view_points']))
    for option in ('native_gate_region_fields', 'native_gate_mass_traffic_camera', 'native_gate_effect_camera', 'native_gate_effect_rows',
                   'native_gate_highway_camera', 'native_gate_physics_scenes', 'native_gate_camera_context',
                   'native_gate_viewpoint_policy', 'native_gate_shape_refresh', 'native_gate_mining_camera', 'native_gate_xs_camera',
                   'native_gate_camera_probe', 'native_gate_highway_speed', 'native_gate_sound_rng', 'native_gate_view_scenes', 'native_gate_field_fill',
                   'native_gate_traffic_views', 'native_gate_traffic_rows'):
        if re.search(r'X4LAN_CONFIG\.' + option + r'\s*=\s*(?!false\b|nil\b)\S', config_text) and \
           not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule=f'{option} needs native_gate_view_points', bits=['native_gate_view_points']))
    for option in ('native_gate_region_fields', 'native_gate_effect_camera', 'native_gate_effect_rows', 'native_gate_highway_camera',
                   'native_gate_physics_scenes', 'native_gate_camera_context', 'native_gate_shape_refresh', 'native_gate_mining_camera',
                   'native_gate_xs_camera', 'native_gate_camera_probe', 'native_gate_highway_speed', 'native_gate_sound_rng', 'native_gate_view_scenes',
                   'native_gate_field_fill', 'native_gate_traffic_views', 'native_gate_traffic_rows'):
        if re.search(r'X4LAN_CONFIG\.' + option + r'\s*=\s*(?!false\b|nil\b)\S', config_text) and \
           not re.search(r'X4LAN_CONFIG\.native_gate_(?:mass_traffic|region_pass)\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule=f'{option} needs native_gate_mass_traffic or native_gate_region_pass',
                                 bits=['native_gate_mass_traffic', 'native_gate_region_pass']))
    if re.search(r'X4LAN_CONFIG\.native_gate_mass_traffic_camera\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_mass_traffic\s*=\s*(?:true\b|[\'"]sync[\'"])', config_text):
        failures.append(dict(rule="native_gate_mass_traffic_camera needs native_gate_mass_traffic = 'sync'", bits=['native_gate_mass_traffic']))
    if re.search(r'X4LAN_CONFIG\.native_gate_pass_stride\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_(?:mass_traffic|region_pass)\s*=\s*(?:true\b|[\'"]sync[\'"])', config_text):
        failures.append(dict(rule="native_gate_pass_stride needs native_gate_mass_traffic or native_gate_region_pass = 'sync'",
                             bits=['native_gate_mass_traffic', 'native_gate_region_pass']))
    if re.search(r'X4LAN_CONFIG\.native_gate_region_camera\s*=\s*(?!false\b|nil\b)\S', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_region_camera needs native_gate_view_points', bits=['native_gate_view_points']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_region_pass\s*=\s*(?:true\b|[\'"]sync[\'"])', config_text):
            failures.append(dict(rule="native_gate_region_camera needs native_gate_region_pass = 'sync'", bits=['native_gate_region_pass']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_points_source\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_view_points_source needs native_gate_view_points', bits=['native_gate_view_points']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_points_mask\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?:true\b|[\'"]players[\'"])', config_text):
        failures.append(dict(rule="native_gate_view_points_mask needs native_gate_view_points = 'players'", bits=['native_gate_view_points']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_present\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?:true\b|[\'"]players[\'"])', config_text):
        failures.append(dict(rule="native_gate_view_present needs native_gate_view_points = 'players'", bits=['native_gate_view_points']))
    if re.search(r'X4LAN_CONFIG\.native_gate_phantom_players\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?:true\b|[\'"]players[\'"])', config_text):
        failures.append(dict(rule="native_gate_phantom_players needs native_gate_view_points = 'players'", bits=['native_gate_view_points']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_triggers\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_view_triggers needs native_gate_view_points', bits=['native_gate_view_points']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_sample_profile\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        if not re.fullmatch(r'[1-9][0-9]?', value) or int(value) > 50:
            failures.append(dict(rule='native_gate_sample_profile must be a sample period in ms, 1..50', bits=[value]))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_sample_profile_thread\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if value not in ("'region'", "'traffic'", '"region"', '"traffic"'):
            failures.append(dict(rule="native_gate_sample_profile_thread must be 'region' or 'traffic'", bits=[value]))
        elif not re.search(r'X4LAN_CONFIG\.native_gate_sample_profile\s*=\s*[1-9]', config_text):
            failures.append(dict(rule='native_gate_sample_profile_thread needs native_gate_sample_profile', bits=['native_gate_sample_profile']))
    for key in ('native_gate_attention_census', 'native_gate_sample_profile_rows'):
        for value in re.findall(r'X4LAN_CONFIG\.%s\s*=\s*([^\s;]+)' % key, config_text):
            if value in ('nil', 'false'): continue
            if not re.fullmatch(r'[1-9][0-9]{1,5}', value) or not 30 <= int(value) <= 100000:
                failures.append(dict(rule='%s must be a tick count 30..100000' % key, bits=[value]))
    if re.search(r'X4LAN_CONFIG\.native_gate_sample_profile_rows\s*=\s*(?!false\b|nil\b)\S', config_text) and \
            not re.search(r'X4LAN_CONFIG\.native_gate_sample_profile\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_sample_profile_rows needs native_gate_sample_profile', bits=['native_gate_sample_profile']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_physics_trace\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'0|[1-9][0-9]{0,6}', value) or int(value) > 1000000:
            failures.append(dict(rule='native_gate_physics_trace must be a tick count 0..1000000', bits=[value]))
        if 'native_gate_world_identities' not in enabled:
            failures.append(dict(rule='native_gate_physics_trace needs native_gate_world_identities', bits=['native_gate_world_identities']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_physics_trace needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_physics_trace_children\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 3600:
            failures.append(dict(rule='native_gate_physics_trace_children must be a tick count 1..3600', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_physics_trace\s*=\s*(?!nil\b)[0-9]', config_text):
            failures.append(dict(rule='native_gate_physics_trace_children needs native_gate_physics_trace', bits=['native_gate_physics_trace']))
    if re.search(r'X4LAN_CONFIG\.native_gate_view_scenes\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_physics_scenes\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_view_scenes needs native_gate_physics_scenes', bits=['native_gate_physics_scenes']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_world_hash_shields\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        if value not in ("'canonical'", '"canonical"'):
            failures.append(dict(rule="native_gate_world_hash_shields must be 'canonical'", bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_world_hash_stride\s*=\s*[0-9]', config_text):
            failures.append(dict(rule='native_gate_world_hash_shields needs native_gate_world_hash_stride', bits=['native_gate_world_hash_stride']))
    # Hot join census (reports/LOCKSTEP-HOTJOIN-20261101.txt 1.6): one more world capture at the join's T+1 on the session and
    # the joiner (native_gate_probe.lua join_client.capture_at).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_world_hash_join\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        if value != 'true':
            failures.append(dict(rule='native_gate_world_hash_join must be true', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_world_hash_stride\s*=\s*[0-9]', config_text):
            failures.append(dict(rule='native_gate_world_hash_join needs native_gate_world_hash_stride', bits=['native_gate_world_hash_stride']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_join\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_world_hash_join needs native_gate_join', bits=['native_gate_join']))
    # The nav-only hash between census captures (session/world_hash.h world_nav_hash).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_world_nav_stride\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        census = re.search(r'X4LAN_CONFIG\.native_gate_world_hash_stride\s*=\s*([0-9]+)', config_text)
        if not value.isdigit() or int(value) < 1:
            failures.append(dict(rule='native_gate_world_nav_stride must be a tick count', bits=[value]))
        elif not census or int(value) >= int(census[1]):
            failures.append(dict(rule='native_gate_world_nav_stride needs native_gate_world_hash_stride above it', bits=['native_gate_world_hash_stride']))
        if not re.search(r"X4LAN_CONFIG\.native_gate_world_hash_schema\s*=\s*['\"]WORLD_IMPORTED_2['\"]", config_text):
            failures.append(dict(rule='native_gate_world_nav_stride needs native_gate_world_hash_schema WORLD_IMPORTED_2', bits=['native_gate_world_hash_schema']))
    # FR28: per-tick WORLD_HEALTH rows of the world-hash watches, ticks first..last (read-only).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_world_health_ticks\s*=\s*([^\n;]+)', config_text):
        value = value.strip()
        if value in ('nil', 'false'): continue
        window = re.fullmatch(r'\{\s*([0-9]+)\s*,\s*([0-9]+)\s*\}', value)
        if not window or not 1 <= int(window[1]) <= int(window[2]):
            failures.append(dict(rule='native_gate_world_health_ticks must be {first,last} ticks, 1 <= first <= last', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_world_hash_stride\s*=\s*[0-9]', config_text):
            failures.append(dict(rule='native_gate_world_health_ticks needs native_gate_world_hash_stride', bits=['native_gate_world_hash_stride']))
        if not re.search(r"X4LAN_CONFIG\.native_gate_world_hash_watch\s*=\s*\{\s*['\"][0-9a-f]{16}['\"]", config_text):
            failures.append(dict(rule='native_gate_world_health_ticks needs native_gate_world_hash_watch', bits=['native_gate_world_hash_watch']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_viewpoint_standins\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        if value not in ('2', '3', '4', '5', '6', '7', '8'):
            failures.append(dict(rule='native_gate_viewpoint_standins must be 2..8 (VIEW_MAX)', bits=[value]))
        if not re.search(r"X4LAN_CONFIG\.native_gate_viewpoint_policy\s*=\s*['\"]sector['\"]", config_text):
            failures.append(dict(rule='native_gate_viewpoint_standins needs native_gate_viewpoint_policy', bits=['native_gate_viewpoint_policy']))
    if re.search(r'X4LAN_CONFIG\.native_gate_field_fill\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r'X4LAN_CONFIG\.native_gate_region_fields\s*=\s*(?!false\b|nil\b)\S', config_text):
        failures.append(dict(rule='native_gate_field_fill needs native_gate_region_fields', bits=['native_gate_region_fields']))
    if re.search(r'X4LAN_CONFIG\.native_gate_field_stores\s*=\s*(?!false\b|nil\b)\S', config_text):
        if not re.search(r"X4LAN_CONFIG\.native_gate_field_fill\s*=\s*['\"]views['\"]", config_text):
            failures.append(dict(rule="native_gate_field_stores needs native_gate_field_fill = 'views'", bits=['native_gate_field_fill']))
        if not re.search(r"X4LAN_CONFIG\.native_gate_region_camera\s*=\s*['\"]sim['\"]", config_text):
            failures.append(dict(rule="native_gate_field_stores needs native_gate_region_camera = 'sim'", bits=['native_gate_region_camera']))
    if re.search(r'X4LAN_CONFIG\.native_gate_effect_views\s*=\s*(?!false\b|nil\b)\S', config_text) and \
       not re.search(r"X4LAN_CONFIG\.native_gate_region_camera\s*=\s*['\"]sim['\"]", config_text):
        failures.append(dict(rule="native_gate_effect_views needs native_gate_region_camera = 'sim'", bits=['native_gate_region_camera']))
    if re.search(r'X4LAN_CONFIG\.native_gate_highway_speed\s*=\s*(?!false\b|nil\b)\S', config_text) and 'native_gate_world_identities' not in enabled:
        failures.append(dict(rule='native_gate_highway_speed needs native_gate_world_identities', bits=['native_gate_world_identities']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_runtime_ids\s*=\s*([^\s;]+)', config_text):
        if value in ('nil', 'false'): continue
        number = re.fullmatch(r'[1-9][0-9]{0,5}', value)
        if value != 'true' and value.strip('\'"') != 'observe' and not (number and int(value) <= 524288):
            failures.append(dict(rule="native_gate_runtime_ids must be a slot 1..524288, true or 'observe'", bits=[value]))
        if 'native_gate_world_identities' not in enabled:
            failures.append(dict(rule='native_gate_runtime_ids needs native_gate_world_identities', bits=['native_gate_world_identities']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_snapshot_sha\s*=', config_text):
            failures.append(dict(rule='native_gate_runtime_ids needs the snapshot boot', bits=['native_gate_snapshot_sha']))
    if re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids_barrier\s*=\s*(?!false\b|nil\b)\S', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids_barrier\s*=\s*true\b', config_text):
            failures.append(dict(rule='native_gate_runtime_ids_barrier must be true', bits=['native_gate_runtime_ids_barrier']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_runtime_ids_barrier needs native_gate_runtime_ids', bits=['native_gate_runtime_ids']))
    if re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids_local\s*=\s*(?!false\b|nil\b)\S', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids_local\s*=\s*true\b', config_text):
            failures.append(dict(rule='native_gate_runtime_ids_local must be true', bits=['native_gate_runtime_ids_local']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids\s*=\s*(?!false\b|nil\b|[\'"]observe[\'"])\S', config_text):
            failures.append(dict(rule='native_gate_runtime_ids_local needs native_gate_runtime_ids set to a slot', bits=['native_gate_runtime_ids']))
        if 'native_gate_created_identities' not in enabled:
            failures.append(dict(rule='native_gate_runtime_ids_local needs native_gate_created_identities', bits=['native_gate_created_identities']))
    # A client's guidance (determinism/creation/guidance_local.h): the local lists, the script RNG's MD frames (mask bit 2), the MD listener frames.
    if re.search(r'X4LAN_CONFIG\.native_gate_guidance_local\s*=\s*(?!false\b|nil\b)\S', config_text):
        if 'native_gate_guidance_local' not in enabled:
            failures.append(dict(rule='native_gate_guidance_local must be true', bits=['native_gate_guidance_local']))
        if 'native_gate_runtime_ids_local' not in enabled:
            failures.append(dict(rule='native_gate_guidance_local needs native_gate_runtime_ids_local', bits=['native_gate_runtime_ids_local']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_script_rng\s*=\s*[\'"](?:key|observe)[\'"]', config_text):
            failures.append(dict(rule='native_gate_guidance_local needs native_gate_script_rng', bits=['native_gate_script_rng']))
        masks = re.findall(r'X4LAN_CONFIG\.native_gate_script_rng_mask\s*=\s*([0-9]+)\b', config_text)
        if not (int(masks[-1]) if masks else 3) & 2:
            failures.append(dict(rule='native_gate_guidance_local needs the MD bit (2) of native_gate_script_rng_mask', bits=['native_gate_script_rng_mask']))
        if 'native_gate_md_timed_rng' not in enabled:
            failures.append(dict(rule='native_gate_guidance_local needs native_gate_md_timed_rng', bits=['native_gate_md_timed_rng']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_highway_rows\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 3600:
            failures.append(dict(rule='native_gate_highway_rows must be a tick count 1..3600', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_view_points\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_highway_rows needs native_gate_view_points', bits=['native_gate_view_points']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_(?:mass_traffic|region_pass)\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_highway_rows needs native_gate_mass_traffic or native_gate_region_pass',
                                 bits=['native_gate_mass_traffic', 'native_gate_region_pass']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_highway_rows_from\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,6}', value) or int(value) > 1000000:
            failures.append(dict(rule='native_gate_highway_rows_from must be a tick 1..1000000', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_highway_rows\s*=\s*(?!nil\b)[0-9]', config_text):
            failures.append(dict(rule='native_gate_highway_rows_from needs native_gate_highway_rows', bits=['native_gate_highway_rows']))
    if re.search(r'X4LAN_CONFIG\.native_gate_physics_trace_saved\s*=\s*(?!false\b|nil\b)\S', config_text):
        if not re.search(r'X4LAN_CONFIG\.native_gate_physics_trace_saved\s*=\s*true\b', config_text):
            failures.append(dict(rule='native_gate_physics_trace_saved must be true', bits=['native_gate_physics_trace_saved']))
        if not re.search(r'X4LAN_CONFIG\.native_gate_physics_trace\s*=\s*[1-9]', config_text):
            failures.append(dict(rule='native_gate_physics_trace_saved needs native_gate_physics_trace >= 1', bits=['native_gate_physics_trace']))
    # Diagnostic rows only: body and contact rows of the physics trace from a tick on.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_physics_trace_from\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        rows = re.search(r'X4LAN_CONFIG\.native_gate_physics_trace\s*=\s*([0-9]+)\b', config_text)
        if not re.fullmatch(r'[1-9][0-9]{0,6}', value):
            failures.append(dict(rule='native_gate_physics_trace_from must be a tick 1..1000000', bits=[value]))
        elif not rows or int(rows.group(1)) < int(value):
            failures.append(dict(rule='native_gate_physics_trace_from needs native_gate_physics_trace >= from', bits=['native_gate_physics_trace']))
    # Diagnostic rows only: script RNG rows of a tick window.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_script_rng_rows_window\s*=\s*([^\n;]+)', config_text):
        value = value.strip()
        if value == 'nil': continue
        match = re.fullmatch(r'\{\s*([1-9][0-9]*)\s*,\s*([1-9][0-9]*)\s*\}', value)
        if not match or int(match.group(2)) < int(match.group(1)) or int(match.group(2)) - int(match.group(1)) > 600:
            failures.append(dict(rule='native_gate_script_rng_rows_window must be {first, last} ticks at most 600 apart', bits=[value]))
        elif not re.search(r'X4LAN_CONFIG\.native_gate_script_rng_rows\s*=\s*true\b', config_text):
            failures.append(dict(rule='native_gate_script_rng_rows_window needs native_gate_script_rng_rows = true', bits=['native_gate_script_rng_rows']))
    # Diagnostic rows only: who allocates runtime IDs, every N ticks.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_runtime_ids_caller_stride\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 3600:
            failures.append(dict(rule='native_gate_runtime_ids_caller_stride must be a tick count 1..3600', bits=[value]))
        elif not re.search(r'X4LAN_CONFIG\.native_gate_runtime_ids\s*=\s*(?!false\b|nil\b)\S', config_text):
            failures.append(dict(rule='native_gate_runtime_ids_caller_stride needs native_gate_runtime_ids', bits=['native_gate_runtime_ids']))
    # Log thinning only (held ticks are written before a stop or failure); no prerequisite.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_status_stride\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 3600:
            failures.append(dict(rule='native_gate_status_stride must be a tick count 1..3600', bits=[value]))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_log_rows\s*=\s*([^\s;]+)', config_text):
        if value.replace('"', "'") not in ("'full'", "'hosted'", 'nil'):
            failures.append(dict(rule="native_gate_log_rows must be 'full' or 'hosted'", bits=[value]))
    # Diagnostic timing only (one PROBE_PROFILE line per 60 ticks); no prerequisite.
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_probe_profile\s*=\s*([^\s;]+)', config_text):
        if value not in ('true', 'false', 'nil'):
            failures.append(dict(rule='native_gate_probe_profile accepts only true', bits=[value]))
    # determinism/navigation/nav_mesh.h 'async': the release model, eight decimal fields (every client the same; its hash is in the receipt).
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_nav_mesh_model\s*=\s*([^\n;]+)', config_text):
        value = value.split('--')[0].strip()
        if value == 'nil': continue
        m = re.fullmatch(r"(['\"])([0-9]{1,9}(?::[0-9]{1,9}){7,8})\1", value)
        f = [int(x) for x in m[2].split(':')] if m else []
        if not m or not 100 <= f[3] <= 1000 or f[4] > f[5] or f[5] > 100000 or f[7] > 1:
            failures.append(dict(rule="native_gate_nav_mesh_model must be 'base:geom:tile:safety:kmin:kmax:sync:coalesce[:pair]' "
                                      '(safety 100..1000, kmin <= kmax <= 100000, coalesce 0/1)', bits=[value]))
        if not re.search(r"X4LAN_CONFIG\.native_gate_nav_mesh\s*=\s*['\"]async['\"]", config_text):
            failures.append(dict(rule="native_gate_nav_mesh_model needs native_gate_nav_mesh = 'async'", bits=['native_gate_nav_mesh']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_gravidar_digest_rows\s*=\s*([^\s;]+)', config_text):
        if value == 'nil': continue
        if not re.fullmatch(r'[1-9][0-9]{0,6}', value) or int(value) > 1000000:
            failures.append(dict(rule='native_gate_gravidar_digest_rows must be a tick count 1..1000000', bits=[value]))
        if 'native_gate_gravidar_digest' not in enabled:
            failures.append(dict(rule='native_gate_gravidar_digest_rows needs native_gate_gravidar_digest', bits=['native_gate_gravidar_digest']))
    return failures


# A value that is a bare Lua name (native_gate_fire_hold = observe) reads the global of that name: nil, the option off
# without a word (29 Nov: an A/B run lost its setting so). Only true, false and nil are names a value may be.
BARE_NAME = re.compile(r'^[ \t]*X4LAN_CONFIG\.(\w+)[ \t]*=[ \t]*([A-Za-z_][A-Za-z0-9_.]*)[ \t]*(?:--[^\n]*)?$', re.M)
LUA_VALUE_NAMES = {'true', 'false', 'nil'}


def bare_name_failures(config_text):
    """A failure per config line whose value is a Lua name (not a string, number, boolean or table)."""
    return [dict(rule="%s=%s is a Lua name, not a string: quote it (%s='%s')" % (key, value, key, value), bits=[key])
            for key, value in BARE_NAME.findall(config_text) if value not in LUA_VALUE_NAMES]


def check(config_text):
    """(boot option bits, failures) of a config; a session config with its defaults applied."""
    options, failures, _ = check_report(config_text)
    return options, failures


def check_report(config_text):
    """(boot option bits, failures, defaults report or None): the rules run on the effective config
    (native_gate_defaults.effective); a refused combination of the defaults is a failure too."""
    bare = bare_name_failures(config_text)
    config_text, report = defaults.effective(config_text)
    options, failures = check_effective(config_text)
    failures[:0] = bare
    for why in (report or {}).get('errors', []):
        failures.append(dict(rule='defaults: ' + why, bits=['native_gate_defaults']))
    return options, failures, report


def check_effective(config_text):
    bits = option_bits()
    enabled = set(re.findall(r'X4LAN_CONFIG\.(native_gate_\w+)\s*=\s*true\b', config_text))
    options = sum(value for name, value in bits if name in enabled)
    names = {value: name for name, value in bits}
    failures = []
    for line, expr in rules():
        if eval(expr, {'o': options}):
            mentioned = [names.get(int(v), v) for v in re.findall(r'&(\d+)', line.replace('ULL', ''))]
            failures.append(dict(rule=line, bits=mentioned))
    failures.extend(probe_rules(config_text, enabled))
    # FR27 / FR30: the solver and the drone factors arm inside the fp redirect (a mode string, not a true flag)
    for key in ('native_gate_fp_redirect_solver', 'native_gate_fp_redirect_drones'):
        armed = re.search(r"X4LAN_CONFIG\." + key + r"\s*=\s*['\"]", config_text)
        if armed and not re.search(r"X4LAN_CONFIG\.native_gate_fp_redirect\s*=\s*['\"]", config_text):
            failures.append(dict(rule=key + ' needs native_gate_fp_redirect', bits=['native_gate_fp_redirect']))
    # FR29b: the attack capture, ticks first..last (read-only), armed after the fp redirect, keyed by world identities
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_fp_attack_capture\s*=\s*([^\n;]+)', config_text):
        value = value.strip()
        if value in ('nil', 'false'): continue
        window = re.fullmatch(r'\{\s*([0-9]+)\s*,\s*([0-9]+)\s*\}', value)
        if not window or not 1 <= int(window[1]) <= int(window[2]):
            failures.append(dict(rule='native_gate_fp_attack_capture must be {first,last} ticks, 1 <= first <= last', bits=[value]))
        if not re.search(r"X4LAN_CONFIG\.native_gate_fp_redirect\s*=\s*['\"]", config_text):
            failures.append(dict(rule='native_gate_fp_attack_capture needs native_gate_fp_redirect', bits=['native_gate_fp_redirect']))
        if 'native_gate_world_identities' not in enabled:
            failures.append(dict(rule='native_gate_fp_attack_capture needs native_gate_world_identities', bits=['native_gate_world_identities']))
    for value in re.findall(r'X4LAN_CONFIG\.native_gate_fp_attack_watch\s*=\s*([^\n;]+)', config_text):
        value = value.strip()
        if value in ('nil', 'false'): continue
        ids = re.findall(r"['\"]([^'\"]*)['\"]", value)
        if not re.fullmatch(r"\{[^{}]*\}", value) or len(ids) > 32 or len(set(ids)) != len(ids) or \
           any(not re.fullmatch('[0-9a-f]{16}', i) or int(i, 16) == 0 for i in ids):
            failures.append(dict(rule='native_gate_fp_attack_watch must be up to 32 unique saved IDs (16 lowercase hex digits)', bits=[value]))
        if not re.search(r'X4LAN_CONFIG\.native_gate_fp_attack_capture\s*=\s*\{', config_text):
            failures.append(dict(rule='native_gate_fp_attack_watch needs native_gate_fp_attack_capture', bits=['native_gate_fp_attack_capture']))
    return options, failures


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('config', type=Path, help='config.lua or config.lua.append')
    args = p.parse_args(argv)
    options, failures, report = check_report(args.config.read_text(encoding='utf-8'))
    print(f'options={options}')
    if report and report.get('bare'):
        print('DEFAULTS_OFF native_gate_defaults = false: the bare config is checked')
    elif report and report.get('session'):
        print(f"DEFAULTS applied={len(report['applied'])} explicit={len(report['explicit'])} off={len(report['off'])} skipped={len(report['skipped'])}")
        for key, why, _ in report['skipped']:
            print('DEFAULT_SKIPPED', key, '->', why)
    for f in failures: print('REFUSED by rule:', f['rule'], '->', ', '.join(map(str, f['bits'])))
    return 1 if failures else 0


if __name__ == '__main__': sys.exit(main())
