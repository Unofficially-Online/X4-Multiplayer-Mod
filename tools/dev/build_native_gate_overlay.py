"""Build a separate, opt-in disposable-lane native-gate overlay (no installation)."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import gzip
import re
import xml.etree.ElementTree as ET
import sys
sys.path.insert(0,str(Path(__file__).resolve().parent))
import native_gate_player_orders as player_orders
import native_gate_defaults as session_defaults


def _snapshot_starts(path):
    """Stream exact XML ancestry without retaining the large universe tree."""
    stack=[]
    with gzip.open(path,'rb') as source:
        for event,element in ET.iterparse(source,events=('start','end')):
            if event=='start':
                stack.append(element)
                yield stack
            else:
                stack.pop()
                if stack:stack[-1].remove(element)
                element.clear()


# An early joiner's ready file (--join-early): written by the launcher into the installed extension's native folder once
# the join save and the package are staged; the probe reads it in the start menu (return {save = SHA, package = SHA}).
JOIN_READY = 'join-ready.lua'


def snapshot_fixture(path):
    """Resolve only the saved MD fixture's ordered Spawn.$ships list."""
    references=[]
    for nodes in _snapshot_starts(path):
        if [n.tag for n in nodes]==['savegame','md','script','cue','vars','value'] and nodes[2].get('name')=='X4LAN_NativeGate' and nodes[3].get('name')=='Spawn' and nodes[-1].get('name')=='$ships':
            value=nodes[-1]
            if nodes[3].get('state')!='complete' or value.get('type')!='list' or not re.fullmatch(r'[1-9][0-9]*',value.get('value','')):
                raise ValueError('snapshot fixture Spawn.$ships is not a completed saved list')
            references.append(value.get('value'))
    if len(references)!=1:raise ValueError('snapshot requires exactly one X4LAN_NativeGate Spawn.$ships')
    ids=[];lists=0
    for nodes in _snapshot_starts(path):
        if len(nodes)<4 or [n.tag for n in nodes[:4]]!=['savegame','script','refs','ref'] or nodes[2].get('type')!='list' or nodes[3].get('id')!=references[0]:continue
        if len(nodes)==4:lists+=1;continue
        value=nodes[-1]
        if len(nodes)!=5 or value.tag!='value' or value.get('type')!='component' or not re.fullmatch(r'\[0x[0-9a-f]{1,16}\]',value.get('value','')):
            raise ValueError('snapshot fixture list must contain direct component references')
        ids.append(int(value.get('value')[3:-1],16))
        if len(ids)>12:raise ValueError('snapshot fixture has more than twelve ships')
    if lists!=1 or len(ids)!=12 or len(set(ids))!=12 or 0 in ids:
        raise ValueError('snapshot fixture requires twelve unique nonzero saved component IDs')
    positions={saved:i for i,saved in enumerate(ids)};found=[0]*12;movement=[0]*12
    def selected(element):
        value=element.get('id','')
        return positions.get(int(value[3:-1],16)) if element.tag=='component' and re.fullmatch(r'\[0x[0-9a-f]{1,16}\]',value) else None
    for nodes in _snapshot_starts(path):
        element=nodes[-1];i=selected(element)
        if i is not None:
            faction='argon' if i<6 else 'xenon';macro='ship_arg_s_fighter_01_a_macro' if i<6 else 'ship_xen_s_fighter_01_a_macro'
            if element.get('class')!='ship_s' or element.get('macro')!=macro or element.get('owner')!=faction:
                raise ValueError('snapshot fixture component class, macro or owner mismatch')
            found[i]+=1
        if len(nodes)>1 and element.tag=='movement':
            i=selected(nodes[-2])
            if i is not None:
                if element.get('class')!='navigation':raise ValueError('snapshot fixture requires navigation controllers')
                movement[i]+=1
    if found!=[1]*12 or movement!=[1]*12:raise ValueError('snapshot fixture component identities or navigation records are incomplete/duplicated')
    return [f'{saved:016x}' for saved in ids]


def replay_plan(path):
    report=json.loads(path.read_text(encoding='utf-8'))
    if report.get('protocol_version') != 2:
        raise ValueError('replay needs a native protocol 2 report')
    plans={1:{},2:{}}
    for text,rows in report['states'].items():
        tick=int(text)
        if str(tick)!=text or not 0<=tick<=18000:
            raise ValueError('invalid replay tick')
        for slot in (1,2):
            command=rows[str(slot)]['command']
            if len(command)!=8 or any(c not in '0123456789abcdef' for c in command):
                raise ValueError('invalid replay command')
            if command!='00000000':
                if tick==0: raise ValueError('bootstrap cannot propose gameplay commands')
                plans[slot][tick]=command
    if not all(plans.values()): raise ValueError('replay must include inputs from both clients')
    return '{'+','.join('['+str(slot)+']={'+','.join('['+str(tick)+']="'+command+'"' for tick,command in sorted(plans[slot].items()))+'}' for slot in (1,2))+'}'


def _link_or_copy(source, target):
    """Hardlink read-only large binaries (e.g. gate DLL) when possible, falling back to shutil.copy2."""
    try:
        os.link(source, target)
    except OSError:
        shutil.copy2(source, target)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    gate = p.add_mutually_exclusive_group(required=True)
    gate.add_argument('--gate-dll', type=Path, help='Gate library: Windows x4lan_gate_64.dll or unified native Linux libx4lan_gate_64.so')
    gate.add_argument('--gate-so', type=Path, help='Linux gate core x4lan_gate.so or libx4lan_gate_64.so (src/native/engine/linux): snapshot clock runs, '
                      'optionally --session-clients and --seed-rng; every other option needs a module not ported yet')
    p.add_argument('--stage-gate-so', type=Path, help='optional native Linux libx4lan_gate_64.so to also stage in native/')
    p.add_argument('--fixedtick-dll', type=Path)
    p.add_argument('--snapshot-prebind', action='store_true', help='validate and prebind the saved twelve-ship fixture before the first admitted native frame')
    p.add_argument('--snapshot', type=Path, help='same owned native save staged by the lane wrapper')
    p.add_argument('--snapshot-sha', help='canonical session snapshot SHA-256 (when repacked locally with another zlib)')
    p.add_argument('--no-manifest', action='store_true', help='internal: skip x4lane-manifest.json on ephemeral base overlays')
    p.add_argument('--mode', choices=('clock', 'battle'), required=True)
    p.add_argument('--command-test', choices=('pvp', 'coop'), help='scripted commands from both clients, applied through native MD orders')
    p.add_argument('--command-plan', choices=('combat', 'maneuvers', 'travel', 'withdraw', 'docking', 'fleet', 'live', 'replay'), default='combat', help='scripted combat/maneuvers/travel/withdraw/docking/fleet, local live input, or recorded command timing')
    p.add_argument('--docking-state', action='store_true', help='create two disposable dock anchors and hash native docking/occupancy state')
    p.add_argument('--docking-exit', choices=('diagonal','above'), default='diagonal', help='docking fixture departure destination; above tests clearance one kilometre above the anchor')
    p.add_argument('--boost-diag', action='store_true', help='sample native boost activity, charge and speed; automatic for withdraw plan')
    p.add_argument('--travel-diag', action='store_true', help='sample native travel/charge/speed state; automatically enabled for travel plan')
    p.add_argument('--command-replay', type=Path, help='native-barrier.json to reproduce command proposals with --command-plan replay')
    p.add_argument('--player-orders', type=Path, metavar='PLAN', help='default-off lockstep player orders from a JSON plan (owners, script, delay); needs the variable-length gate input wire')
    p.add_argument('--order-state', action='store_true', help='also compare native order queue/default state through exported UI queries')
    p.add_argument('--fleet-state', action='store_true', help='also compare native commander identity, assignment and subordinate group')
    p.add_argument('--serial-pathing', action='store_true')
    p.add_argument('--runtime-ids', action='store_true', help='the Linux gate: native_gate_runtime_ids, the same runtime IDs on every client (set mode at the default base; needs --world-identities)')
    p.add_argument('--script-rng', choices=('observe', 'key'), help='the Linux gate: native_gate_script_rng, AI scripts and MD cues on per-script streams (needs --world-identities)')
    p.add_argument('--script-rng-mask', type=int, choices=range(1, 8), metavar='1..7', help='with --script-rng: 1 AI scripts, 2 MD cues, 4 also boot phase 2 (default 3)')
    p.add_argument('--script-rng-rows', type=int, metavar='TICKS', help='with --script-rng: SCRIPT_RNG_ROW lines for the first TICKS ticks')
    p.add_argument('--script-rng-trace', action='store_true', help='with script RNG rows: rows of nested scopes of the same script too, '
                   'with the PCs and range bounds (native_gate_script_rng_trace)')
    p.add_argument('--script-rng-rows-window', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='with --script-rng: SCRIPT_RNG_ROW '
                   'lines of ticks FIRST..LAST only (at most 600 apart; native_gate_script_rng_rows_window)')
    p.add_argument('--script-rng-natural', action='store_true', help='with --script-rng-rows: rows of outermost unkeyed scopes too')
    p.add_argument('--script-rng-unmapped', action='store_true', help='with --script-rng: AI owners without a portable ID are keyed by their rank')
    p.add_argument('--md-timed-rng', action='store_true', help='the Linux gate: direct MD cue checks on the per-cue streams (needs --script-rng with the MD bit)')
    p.add_argument('--path-transform-observe', type=int, nargs=2, metavar=('FIRST', 'LAST'),
                   help='Linux ordered path diagnostic: compare native and live transforms in a tick window')
    p.add_argument('--nav-cadence', choices=('far', 'observe'), help='the Linux gate: nav refresh intervals no longer depend on the camera distance')
    p.add_argument('--nav-params-init', action='store_true', help='the Linux gate: parameter deadlines reset at the first call (needs --nav-cadence)')
    p.add_argument('--nav-key', action='store_true', help="the Linux gate: the nav refresh's draws keyed per ship (needs --nav-cadence and --world-identities)")
    p.add_argument('--nav-probe-init', action='store_true', help='the Linux gate: obstacle-probe deadlines reset at the first call (needs --nav-cadence)')
    p.add_argument('--created-identities', action='store_true', help='the Linux gate: portable IDs and census rows for components made after the load (needs --world-identities)')
    p.add_argument('--created-load', action='store_true', help='the Linux gate: also for those the load makes after the import (needs --created-identities)')
    p.add_argument('--portable-created', action='store_true', help='the Linux gate: ordering and keying modules use created IDs (needs --created-identities)')
    p.add_argument('--gravidar-wide', choices=('sort',), help='the Linux gate: the Gravidar\'s zone groups in portable order for the pass (needs --gravidar)')
    p.add_argument('--spawn-rng', choices=('observe', 'key'), help='the Linux gate: ship loadouts on the generator\'s explicit state')
    p.add_argument('--weapon-fire-rng', action='store_true', help="the Linux gate: every weapon shot draws from its own keyed stream "
                   "(native_gate_weapon_fire_rng, on by default on Windows; needs --world-identities)")
    p.add_argument('--actor-rng-all', action='store_true', help="the Linux gate: every portable ship's Move and pathing Agent update "
                   'on keyed streams (native_gate_agent_rng + native_gate_ship_rng + native_gate_actor_rng_all, on by default on Windows; '
                   'needs --world-identities)')
    p.add_argument('--player-timer', action='store_true', help="the Linux gate: the player's fleet rebuild timer starts at the first "
                   'admitted frame on every client (native_gate_player_timer, on by default on Windows)')
    p.add_argument('--warp-rng', choices=('split', 'observe'), help="the Linux gate: warps on a keyed word ('split', on by default "
                   "on Windows) or natively counted ('observe'); with --step-trace the listed ships' warps log watch rows "
                   "(native_gate_warp_rng; needs --world-identities)")
    p.add_argument('--tempzone-order', action='store_true', help="the Linux gate: the pathing pass's tempzone requests granted "
                   "in a portable order (native_gate_tempzone_order = 'order', on by default on Windows; needs --travel-snapshot)")
    p.add_argument('--probes-diag', action='store_true', help='PROBES rows: the fixture ships obstacle probe ranges and vectors (native_gate_probes_diag)')
    p.add_argument('--weave-phase', action='store_true', help="the Linux gate: the weaving behaviours' phase with Windows' folded pi/n constants (native_gate_weave_phase)")
    p.add_argument('--sound-rng', choices=('split',), help="sound starts draw from private words (native_gate_sound_rng, a Windows "
                   "default; the Linux gate's twin linux/gate_sound_rng.h)")
    p.add_argument('--bullet-cadence', choices=('every', 'observe'), help="the Linux gate: bullet hit tests every frame (every: Windows' default native_gate_bullet_cadence)")
    p.add_argument('--ui-lazy', choices=('key', 'block', 'observe'), help="the Linux gate: the UI's lazy container updates (key: Windows' default native_gate_ui_lazy; block, observe: diagnostics)")
    p.add_argument('--contact-orient', choices=('on', 'observe', 'reverse'), help="the Linux gate: contact pairs in the portable order (on: Windows' default native_gate_contact_orient; observe, reverse: diagnostics)")
    p.add_argument('--path-transforms', choices=('sim',), help="the Linux gate: pathing reads simulation transforms at the pass time where a wreck is in the chain (Windows' default native_gate_path_transforms)")
    p.add_argument('--wreck-clock-rows', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='WRECK_CLOCK rows in these ticks (diagnostic)')
    p.add_argument('--death-all-rows', action='store_true', help='DEATH_ALL_ROW rows: each keyed death, its time argument and thread clock (diagnostic, with --death-all)')
    p.add_argument('--death-all', action='store_true', help="native_gate_death_rng = 'all': every ship's death draws keyed by tick and portable key (both gates; determinism/random/death_all.h)")
    p.add_argument('--session-md', action='store_true', help="the default stack's MD scripts and stock MD/AI script patches without "
                   "its Lua (a mixed session's Linux bundle: every client runs the same scripts)")
    p.add_argument('--path-budget', type=int, metavar='N', help="the pathing round robin by count: N full agent updates per batch "
                   "and pass (native_gate_path_budget, a Windows default: 100; both gates; needs --serial-pathing)")
    p.add_argument('--area-jobs', action='store_true', help="the Linux gate: the area, construction and probe jobs at the tick of "
                   "their request (native_gate_area_jobs, Windows' session default)")
    p.add_argument('--contact-mass', action='store_true', help="the Linux gate: contact constraints' effective masses summed in the "
                   "Windows build's order (native_gate_contact_mass)")
    p.add_argument('--island-order', action='store_true', help="island contacts solved in an order keyed alike on every client "
                   "(native_gate_island_order, a Windows default; the Linux gate's twin; needs the world identities)")
    p.add_argument('--constraint-diag', action='store_true', help="CONSTRAINT rows: the fixture ships' contact constraints at the "
                   "velocity solve and the lambdas the solve stored (native_gate_constraint_diag, both gates)")
    p.add_argument('--pursuit-speed', action='store_true', help="the Linux gate: the pursuit behaviour's speed factor with Windows' folded constant (native_gate_pursuit_speed)")
    p.add_argument('--avoid-angle', action='store_true', help="the Linux gate: the obstacle avoidance's angle divisions by pi and pi/2 as "
                   "Windows' multiplications by 1/pi and 2/pi (native_gate_avoid_angle)")
    p.add_argument('--steer-roll', action='store_true', help="the Linux gate: the steering roll alignment's divisions by the yaw limit as "
                   "Windows' multiplications by its reciprocal (native_gate_steer_roll)")
    p.add_argument('--shape-refresh', choices=('view',), help="the Linux gate: shape refresh intervals from the player's ship on a keyed "
                   "draw, due times aligned at the first call per object (native_gate_shape_refresh = 'view'; needs --mass-traffic or --region-pass)")
    p.add_argument('--mining-camera', action='store_true', help="the Linux gate: the region object search's camera test "
                   "from the player's ship (native_gate_mining_camera = 'view'; needs --mass-traffic or --region-pass)")
    p.add_argument('--warp-exit', action='store_true', help='the Linux gate: the gate exit sum in the Windows order '
                   '(native_gate_warp_exit; Windows is that order)')
    p.add_argument('--flight-limits', action='store_true', help="the Linux gate: the engine parameters' limit words with the "
                   "hoisted reciprocal (native_gate_flight_limits; Windows is that order)")
    p.add_argument('--body1-mass', choices=('fallback',), help="the Linux gate: a ship's second body gets the empty compound's "
                   "mass properties at creation, Windows' value (native_gate_body1_mass)")
    p.add_argument('--ik-wrap', action='store_true', help="the Linux gate: a skeleton joint's wrapped target as (t2 + value) - pi, "
                   "the Windows order (native_gate_ik_wrap)")
    p.add_argument('--ik-step', action='store_true', help="the Linux gate: the skeleton joints' fixed-step divisions by 0.02 as "
                   "Windows' multiplications by 50 (native_gate_ik_step)")
    p.add_argument('--ik-diag', action='store_true', help='the Linux gate: IKJOINT rows, the fixture ships\' and weapons\' skeleton '
                   'joints (native_gate_ik_diag, diagnostic)')
    p.add_argument('--impulse-diag', action='store_true', help='the Linux gate: IMPULSE rows, the impulses on fixture bodies '
                   '(native_gate_impulse_diag, diagnostic)')
    p.add_argument('--body-step-diag', action='store_true', help='the Linux gate: BODY_STEP rows, the fixture bodies before and '
                   'after the Jolt step (native_gate_body_step_diag, diagnostic)')
    p.add_argument('--actor-rng-rows', action='store_true', help='the Linux gate: one ACTOR_RNG_ROW per keyed scope that drew '
                   '(native_gate_actor_rng_rows, diagnostic; needs --actor-rng-all)')
    p.add_argument('--mass-traffic', choices=('sync', 'observe'), help='the Linux gate: the mass traffic pass joined at the gate tick '
                   "(native_gate_mass_traffic, 'sync' by default on Windows)")
    p.add_argument('--region-pass', choices=('sync', 'observe'), help='the Linux gate: the region manager pass joined at the gate tick '
                   "(native_gate_region_pass, 'sync' by default on Windows)")
    p.add_argument('--pass-stride', type=int, help='the Linux gate: the synced passes only at the end of every Nth frame (native_gate_pass_stride, '
                   '2 by default on Windows; needs a synced pass)')
    p.add_argument('--spline-join-all', action='store_true', help='the Linux gate: every spline update waits (bounded) until its front '
                   'route request is published (native_gate_spline_join + native_gate_spline_join_all, on by default on Windows; '
                   'needs --serial-pathing)')
    p.add_argument('--engine-refresh-rng', action='store_true', help="the Linux gate: a ship's next engine-parameter refresh from a "
                   "keyed stream (native_gate_engine_refresh_rng, on by default on Windows; needs --world-identities)")
    p.add_argument('--find-order', choices=('observe', 'sort'), help='the Linux gate: find_* candidate lists on saved IDs (needs --world-identities)')
    p.add_argument('--loadout-order', choices=('observe', 'canonical'), help="the Linux gate: what a station wants to restock does not depend on the macros' heap addresses (native_gate_loadout_order)")
    p.add_argument('--fork-save', metavar='TICK[,TICK...][:NAME]', help='the Linux gate: at tick TICK fork X4; the child writes save/mpjoin/NAME.xml.gz (default join_TICK; with several ticks NAME followed by each tick) while the session goes on (native_gate_fork_save, D14; reports/LOCKSTEP-NONBLOCKING-SAVE-20261101.txt)')
    p.add_argument('--fork-save-budget-ms', type=int, default=50, help='how long the tick may wait for the quiet point (1..2000, default 50)')
    p.add_argument('--fork-save-watchdog', type=int, default=600, help="seconds before the child's own alarm ends it (2..3600, default 600)")
    p.add_argument('--fork-save-every', type=int, help='repeat the request every N ticks under the same name, the file replaced (repeated-fork runs)')
    p.add_argument('--fork-save-slot', type=int, help='only this client slot forks (default every client of the overlay)')
    p.add_argument('--join', nargs='?', const='strict', choices=('strict', 'report'),
                   help='hot join, saver side (native_gate_join; the Windows gate, protocol 3/4): at a relay SAVE_AT record this '
                        'client saves after the agreed tick into save/mpjoin/j<T>.xml.gz and writes j<T>.x4join (the side table '
                        'and gate state). strict refuses to save while an unaudited module is armed; report saves anyway and '
                        'marks the package diagnostic (reports/LOCKSTEP-HOTJOIN-20261101.txt)')
    p.add_argument('--join-package', type=Path, help='hot join, joiner side: the saver\'s j<T>.x4join (copied into the overlay); '
                   'the join save itself is the --snapshot')
    p.add_argument('--join-package-sha', help='the package SHA-256 the saver announced (its SAVED record, NGJOINSTATE)')
    p.add_argument('--join-early', action='store_true',
                   help='hot join, joiner side, without the package yet: X4 starts and waits in its start menu for the files '
                        '(the launcher stages the join save and the package, then writes native/'+JOIN_READY+' with both SHA-256); '
                        '--snapshot is a stand-in whose checksum the ready file replaces')
    p.add_argument('--join-absent', metavar='K[,K...]',
                   help="hot join, both sides: the session's absent slots (the relay's --absent; never slot 1). Every per-slot "
                        'module then treats them as neutral until their HANDOVER and requires their records from H+delay '
                        '(native_gate_join.absent)')
    p.add_argument('--join-rejoin', metavar='K[,K...]',
                   help="hot join, both sides: the session's rejoinable slots (the relay's --rejoin, roadmap 15): played from the "
                        'start, neutral after the relay drops them, a later join takes them again (native_gate_join.rejoin)')
    p.add_argument('--join-mode', choices=('strict', 'report'), default='strict',
                   help='joiner: strict stops on any difference between the loaded world and the side table; report applies '
                        'what matches and reports the rest (J1 diagnostics)')
    p.add_argument('--attention-all', action='store_true', help="the Linux gate: every portable object's attention timer re-evaluates at its first admitted call and draws from (tick, ID) (native_gate_attention_all with the hook of native_gate_attention_initial_refresh; needs --world-identities)")
    p.add_argument('--step-trace', nargs='+', metavar='SAVED_ID', help="the Linux gate: the Linear flight model's step, entry and exit, for up to four saved IDs (diagnostic; needs --world-identities)")
    p.add_argument('--step-trace-ticks', type=int, default=3, help='ticks 1..N of the step trace (default 3); N above 600: the 60 ticks ending at N')
    p.add_argument('--step-chain', action='store_true', help="FR8's step chain rows with the step trace (native_gate_step_chain; needs --step-trace)")
    p.add_argument('--fp-redirect', choices=('shadow', 'writer', 'redirect'), help='both gates: the flight parameter refresh recomputed by strict code next to the native one, ulp per field (Option B slice 1; shadow writes nothing, writer writes the writer\'s +0x0..+0xc, redirect also the spline segment length where Windows inlines BezierSpline::Set)')
    p.add_argument('--fp-redirect-watch', nargs='+', metavar='SAVED_ID', help='FP_REDIRECT_ROWs (inputs and results) for up to four saved IDs (needs --fp-redirect and --world-identities)')
    p.add_argument('--fp-redirect-ticks', type=int, default=3, help='ticks 1..N of the FP_REDIRECT_ROWs (default 3, at most 600)')
    p.add_argument('--fp-redirect-solver', choices=('shadow', 'redirect'), help='FR27: the GetSafePos solver on one portable implementation (needs --fp-redirect)')
    p.add_argument('--fp-redirect-drones', choices=('shadow', 'redirect'), help='FR30: the drone factors of get_attackstrength in Windows\' order on both executables (needs --fp-redirect)')
    p.add_argument('--coverage', type=int, metavar='TICKS', help='which listed functions run in ticks 1..TICKS (diagnostic; needs --coverage-list)')
    p.add_argument('--coverage-list', type=Path, help='the function list (Linux virtual addresses or X4.exe image RVAs, one per line), copied next to the gate as coverage.txt')
    p.add_argument('--coverage-from', type=int, metavar='TICK', help='--coverage marks the list at tick TICK instead of tick 1 (1..TICKS)')
    p.add_argument('--tick-hz', type=int, choices=range(20, 121), metavar='20..120',
                   help='native_gate_tick_hz: simulation steps per second (the relay needs the same --tick-hz; the session defaults use 30)')
    p.add_argument('--worker-layout', type=int, choices=range(4, 33), metavar='W',
                   help='native_gate_worker_layout: pathing batches and Jolt jobs laid out as for W job threads (the session defaults: 30; needs --serial-pathing)')
    p.add_argument('--loadout-order-rows', type=int, nargs=2, metavar=('FROM', 'TO'), help='LOADOUT_ROWs in this tick window, at most 600 ticks (needs --loadout-order and --world-identities)')
    p.add_argument('--runtime-id-callers', action='store_true', help='the Linux gate: the table of who allocates runtime IDs, RUNTIME_IDS_CALLER rows (needs --runtime-ids)')
    p.add_argument('--world-controller-rows', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='WORLD_CONTROLLER rows of the watched objects in these ticks (diagnostic)')
    p.add_argument('--runtime-id-removes', action='store_true', help='the Linux gate: RUNTIME_IDS_REMOVE rows, the tick and stack of every removal of a saved object (needs --runtime-ids)')
    p.add_argument('--runtime-ids-local', action='store_true', help='the Linux gate: what only the view asks for takes runtime IDs from its own lists (native_gate_runtime_ids_local; needs --runtime-ids and --created-identities)')
    p.add_argument('--travel-snapshot', action='store_true', help='the Linux gate: the wingman travel decision reads a per-pass snapshot of the leader flag (needs --serial-pathing and path determinism bit 2)')
    p.add_argument('--travel-determinism', action='store_true',
                   help='experimental Linux ordered pathing batches; requires serial pathing, budget lift and saved identities')
    p.add_argument('--world-log-mode', choices=('full', 'hashes'), default='full',
                   help='hashes retains complete captures and their digests without per-object log rows')
    p.add_argument('--world-rolling-slices', type=int, metavar='N',
                   help='experimental Linux census: sample one of N object ranges each tick; not an instantaneous world snapshot')
    p.add_argument('--economy-watch', metavar='SAVED_ID', help='read-only Linux station economy deadlines')
    p.add_argument('--economy-watch-window', type=int, nargs=2, metavar=('FIRST', 'LAST'),
                   help='inclusive station economy evidence window, at most 36000 ticks')
    p.add_argument('--navmesh-post-observe', type=int, nargs=2, metavar=('FIRST', 'LAST'),
                   help='observe Linux navmesh post attempts during startup and this inclusive live tick window')
    p.add_argument('--world-motion-watch', nargs='+', metavar='SAVED_ID',
                   help='default-off Linux Nav motion/timing evidence for up to four saved IDs')
    p.add_argument('--world-motion-window', type=int, nargs=2, metavar=('FIRST', 'LAST'),
                   help='explicit inclusive motion evidence window, at most 18000 ticks')
    p.add_argument('--status-stride', type=int, metavar='N',
                   help='thin diagnostic status logs every N ticks (1..3600)')
    p.add_argument('--probe-profile', action='store_true',
                   help='measure probe sections, including world scan and detailed log output')
    p.add_argument('--gravidar-deadlines', action='store_true', help='the Linux gate: factor-pass deadlines rebased at the first gated Move, low-attention passes keyed (needs --gravidar)')
    p.add_argument('--gravidar', action='store_true', help='the Linux gate: the gated Gravidar pass with keyed units, time sync and the sector round-robin in saved order (needs --serial-pathing, --world-identities, --gate-so)')
    p.add_argument('--event-rows', type=int, metavar='TICKS', help='native_gate_event_rows: one EVENT_ROW per due event in the boot passes and the first TICKS gated ticks, up to 600 (20000 on the Linux gate; needs --event-order)')
    p.add_argument('--event-order', action='store_true', help='native_gate_event_order: due events delivered in (time, saved ID) source order (needs --world-identities)')
    p.add_argument('--event-rng', choices=('observe', 'key'), help='Linux event-delivery RNG scope (needs --event-order and --world-identities)')
    p.add_argument('--economy-load-rng', action='store_true', help='key Linux economy load draws by saved identity and last time')
    p.add_argument('--build-rng', action='store_true', help='key build-storage update scheduling by identity and game time (needs --world-identities)')
    p.add_argument('--event-rng-rows-window', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='record all event deliveries in this tick window (needs --event-rng)')
    p.add_argument('--md-resume-rng', action='store_true', help='native_gate_md_resume_rng: load-time MD cue delays on per-cue streams (needs the snapshot boot)')
    p.add_argument('--boot-hold', action='store_true', help='native_gate_boot_hold: the first AIDirector::Move after the load runs in tick 1 (needs the snapshot boot)')
    p.add_argument('--ai-wait-rng', action='store_true', help='native_gate_ai_wait_rng: load-time AI Wait durations on per-wait streams (needs --world-identities)')
    p.add_argument('--region-rng', choices=('key', 'observe'), help='native_gate_region_rng: hazard region updates on per-region streams (needs --world-identities)')
    p.add_argument('--path-determinism', type=int, choices=(1, 2, 3), help='native_gate_path_determinism mask: 1 stamps the nav refresh per frame (needs --serial-pathing), 2 lifts the pathing budget')
    p.add_argument('--seed-rng', action='store_true', help='test-only MoveWorker frame seed')
    p.add_argument('--actor-diag', action='store_true', help='read-only raw navigation-state diagnostics')
    p.add_argument('--flight-diag', action='store_true', help='read-only per-fixture steering update inputs/outputs')
    p.add_argument('--flight-rng', action='store_true', help='isolate RNG within each fixture steering update')
    p.add_argument('--flight-full', action='store_true', help='use full updates for fixture steering irrespective of wall-time budget')
    p.add_argument('--avoidance-refresh', action='store_true', help='refresh native fixture avoidance geometry every steering call (requires --flight-full)')
    p.add_argument('--steering-init', action='store_true', help='initialize fixture steering constructor random angles deterministically (requires --flight-rng)')
    p.add_argument('--trace-stride', type=int, default=1, help='log verbose per-actor diagnostics every N frames; canonical state and event traces remain complete')
    p.add_argument('--trace-window', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='also log every update in this inclusive diagnostic frame window')
    p.add_argument('--ai-diag', action='store_true', help='observe fixture AI interpreter runs')
    p.add_argument('--registry-md-trace', action='store_true', help='read-only native evaluated construction MD boundary trace')
    p.add_argument('--ai-rng', action='store_true', help='isolate RNG within fixture AI interpreter runs')
    p.add_argument('--interrupt-rng', action='store_true', help='scope fixture native interrupt interpreter RNG, restoring its caller stream')
    p.add_argument('--npc-rng', action='store_true', help='KNOWN-FAILING legacy ordered_invocation_v1 RNG experiment; same-tick ambient calls can shift fixture seeds')
    p.add_argument('--npc-deadline', action='store_true', help='EXPERIMENT: route exact owned audio-ready NPC completion through the native deadline; requires strict lifecycle evidence')
    p.add_argument('--npc-diag', action='store_true', help='read-only named NPC lifecycle and actual native speech selection; implies saved world identities')
    p.add_argument('--npc-pilot', action='store_true', help='read-only saved pilot976ab execution/event trace; implies NPC diagnostics')
    p.add_argument('--interrupt-diag', action='store_true', help='read-only native fixture AI events and interrupt execution')
    p.add_argument('--radar-diag', action='store_true', help='read-only fixture AI radar scan event delivery trace')
    p.add_argument('--radar-serial', action='store_true', help='publish and join native radar work after frame admission, before pathing')
    p.add_argument('--radar-rng', action='store_true', help='isolate native fixture radar scan RNG; requires serial pathing')
    p.add_argument('--radar-initial-refresh', action='store_true', help='align fixture radar refresh and notification timestamps once; requires --radar-rng')
    p.add_argument('--damage-diag', action='store_true', help='read-only native fixture shield absorption and caller trace')
    p.add_argument('--contact-diag', action='store_true', help='read-only native collision manifolds and settings involving fixture ships')
    p.add_argument('--world-identities', action='store_true', help='read-only saved-to-runtime UniverseID import capture; snapshot boot only')
    p.add_argument('--world-hash-stride', type=int, help='hash every imported component at tick1 and every N ticks; read-only, requires --world-identities')
    p.add_argument('--world-hash-schema', choices=('WORLD_IMPORTED_1','WORLD_IMPORTED_2'), default='WORLD_IMPORTED_1', help='opt-in enriched Nav timing/owned pending state; legacy raw timing remains the default')
    p.add_argument('--world-hash-shields', action='store_true',
                   help="census shields in canonical form (native_gate_world_hash_shields = 'canonical': a full shield hashes as its "
                        'maximum with changed time 0, as the lazy read leaves it); both gates; requires --world-hash-stride '
                        '(the Windows default stack sets it in sessions)')
    p.add_argument('--world-hash-watch', action='append', default=[], metavar='SAVED_ID', help='retain canonical hash bytes for up to64 saved IDs (16 lowercase hex digits); requires --world-hash-stride')
    p.add_argument('--fp-attack-capture', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='FR29b, both gates: FP_ATTACK_ROWs of the attack computation (get_attackstrength and its sub-calls, apply) in ticks FIRST..LAST; requires --fp-redirect and --world-identities')
    p.add_argument('--fp-attack-watch', action='append', default=[], metavar='SAVED_ID', help='FR29b: only calls whose attacker or target is one of these saved IDs (up to 32); requires --fp-attack-capture')
    p.add_argument('--world-health-ticks', type=int, nargs=2, metavar=('FIRST', 'LAST'), help='FR28, both gates: a WORLD_HEALTH row (stored hull and shield, game time) per world-hash watch on every tick FIRST..LAST; requires --world-hash-watch')
    p.add_argument('--docking-shape-rng', action='store_true', help='scope native shape refresh for the two disposable dock modules')
    p.add_argument('--docking-shape-refresh', action='store_true', help='refresh the two fixture dock modules every native body update; requires --docking-shape-rng')
    p.add_argument('--agent-diag', action='store_true', help='observe complete fixture pathing-agent updates')
    p.add_argument('--spline-diag', action='store_true', help='read-only fixture spline flight controller trace')
    p.add_argument('--spline-refresh', action='store_true', help='refresh native spline obstacle geometry each full update; requires --spline-diag and --agent-full')
    p.add_argument('--spline-state', action='store_true', help='also hash native spline progress and three speed-limit factors')
    p.add_argument('--spline-join', action='store_true', help='wait up to one second for the fixture spline request before consuming its native result')
    p.add_argument('--agent-rng', action='store_true', help='isolate RNG within complete fixture pathing-agent updates')
    p.add_argument('--agent-full', action='store_true', help='force full updates before fixture pathing-agent behaviour selection')
    p.add_argument('--ship-diag', action='store_true', help='observe fixture ship native Move and recursive child walk')
    p.add_argument('--ship-rng', action='store_true', help='isolate RNG within fixture ship Move and child walk')
    p.add_argument('--params-init', action='store_true', help='recompute fixture movement parameters once after snapshot load')
    p.add_argument('--weapon-diag', action='store_true', help='observe fixture guns by physical upgrade slot')
    p.add_argument('--weapon-rng', action='store_true', help='isolate RNG within each fixture gun native Move')
    p.add_argument('--params-diag', action='store_true', help='observe native movement-parameter builder callers')
    p.add_argument('--nav-diag', action='store_true', help='observe fixture navigation upkeep and refresh deadlines')
    p.add_argument('--nav-rng', action='store_true', help='isolate RNG within fixture navigation upkeep')
    p.add_argument('--nav-initial-refresh', action='store_true', help='make the first registered native navigation update refresh parameters')
    p.add_argument('--strict-state', action='store_true', help='hash raw hull/shield state and native pose/velocities as well as UI state')
    p.add_argument('--shield-refresh', action='store_true', help='invoke the native shield getter at the simulation clock before strict cache reads')
    p.add_argument('--strict-physics', action='store_true', help='also hash native attention and semantic physics state, including wrecks (requires --strict-state)')
    p.add_argument('--velocity-diag', action='store_true', help='observe fixture native velocity feedback writes')
    p.add_argument('--body-diag', action='store_true', help='read frame-end fixture physics body state')
    p.add_argument('--shape-diag', action='store_true', help='observe fixture physics shape refresh calls')
    p.add_argument('--shape-rng', action='store_true', help='isolate fixture physics shape refresh RNG')
    p.add_argument('--shape-initial-refresh', action='store_true', help='align first refresh for each fixture compound holder')
    p.add_argument('--bullet-diag', action='store_true', help='trace fixture bullet creation and native Move')
    p.add_argument('--bullet-rng', action='store_true', help='isolate fixture bullet Move RNG through native impact callbacks')
    p.add_argument('--death-diag', action='store_true', help='trace fixture native deferred KillEvent handling')
    p.add_argument('--death-rng', action='store_true', help='isolate fixture native KillEvent RNG including wreck creation')
    p.add_argument('--mass-diag', action='store_true', help='observe native shape notifications and mass property changes')
    p.add_argument('--attention-diag', action='store_true', help='trace native fixture attention refresh')
    p.add_argument('--attention-rng', action='store_true', help='isolate native fixture attention refresh RNG')
    p.add_argument('--attention-initial-refresh', action='store_true', help='align first native fixture attention refresh deadline')
    p.add_argument('--session-clients', action='store_true',
                   help='native input wire 3: N=2..8 clients from the lane session (@X4LANE_CLIENTS@); relay needs --clients {clients}')
    p.add_argument('--bare', action='store_true',
                   help='native_gate_defaults = false: the bare gate, only the keys these flags set (census runs of single modules). '
                        'Without it a battle snapshot overlay is a session with the default stack (tools/dev/native_gate_defaults.lua, '
                        'reports/LOCKSTEP-DEFAULTS-20261101.txt); the Linux gate, clock or fixed-tick boots and the two-player '
                        'fixtures are always bare (the default stack needs the battle snapshot and the Windows modules)')
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args(argv)
    if args.session_clients and (args.command_test or args.docking_state or args.docking_shape_rng):
        p.error('--session-clients excludes the two-player command and docking fixtures')
    if args.registry_md_trace and (not args.world_identities or not args.serial_pathing or not (args.ai_diag or args.ai_rng) or not (args.interrupt_diag or args.interrupt_rng)):
        p.error('--registry-md-trace requires --world-identities, --serial-pathing, --ai-diag or --ai-rng, and --interrupt-diag or --interrupt-rng')
    if args.snapshot_prebind and (not args.snapshot or args.mode!='battle' or not args.world_identities or not args.serial_pathing):
        p.error('--snapshot-prebind requires a battle snapshot, --world-identities and --serial-pathing')
    fixture=None;snapshot_checksum=None
    if args.snapshot_prebind:
        try:
            snapshot_checksum=hashlib.sha256(args.snapshot.read_bytes()).hexdigest()
            fixture=snapshot_fixture(args.snapshot)
            if hashlib.sha256(args.snapshot.read_bytes()).hexdigest()!=snapshot_checksum:
                raise ValueError('snapshot changed while validating the fixture')
        except (ValueError,OSError,ET.ParseError) as error:p.error(str(error))
    player_order_lines=None
    if args.player_orders:
        if args.mode!='battle' or not args.snapshot:p.error('--player-orders requires a battle snapshot')
        if args.command_test:p.error('--player-orders excludes the tactical command plan')
        if not args.session_clients:p.error('--player-orders needs --session-clients (native input wire 3)')
        args.world_identities=True
        actors={}
        def reference(text):
            match=re.fullmatch(r'@(sector:)?([1-9][0-9]?)',text)
            if not match or int(match.group(2))>12:raise ValueError(f'invalid fixture reference {text!r}')
            if 'ids' not in actors:actors['ids']=fixture or snapshot_fixture(args.snapshot)
            saved=actors['ids'][int(match.group(2))-1]
            return player_orders.fixture_sector(args.snapshot,saved,_snapshot_starts) if match.group(1) else saved
        try:player_order_lines=player_orders.overlay_config(json.loads(args.player_orders.read_text(encoding='utf-8')),reference)
        except (ValueError,TypeError,KeyError,OSError,ET.ParseError) as error:p.error(str(error))
    if args.world_identities and (not args.snapshot or (args.mode!='battle' and not args.gate_so)):
        p.error('--world-identities requires a battle snapshot (or the Linux gate with a snapshot)')
    if args.world_hash_stride is not None and (not args.world_identities or not 1<=args.world_hash_stride<=18000):
        p.error('--world-hash-stride requires --world-identities and stride1..18000')
    if args.world_hash_shields and args.world_hash_stride is None:
        p.error('--world-hash-shields requires --world-hash-stride')
    if args.status_stride is not None and not 1 <= args.status_stride <= 3600:
        p.error('--status-stride must be between 1 and 3600')
    if args.world_hash_schema=='WORLD_IMPORTED_2' and args.world_hash_stride is None:
        p.error('--world-hash-schema WORLD_IMPORTED_2 requires --world-hash-stride')
    if args.world_rolling_slices is not None:
        if not args.created_identities:
            p.error('--world-rolling-slices requires --created-identities')
        if (not args.gate_so or not 1 <= args.world_rolling_slices <= 18000
                or args.world_hash_schema != 'WORLD_IMPORTED_2' or args.world_hash_stride is None
                or args.world_log_mode != 'hashes'):
            p.error('--world-rolling-slices requires Linux, 1..18000 slices, schema 2 and hashes-only output')
        if any((args.world_hash_watch, args.world_health_ticks,
                args.join, args.join_package, args.join_early)):
            p.error('rolling census does not support watches, trace or join/checkpoint consumers')
    if args.world_hash_watch and (args.world_hash_stride is None or len(args.world_hash_watch)>64 or len(set(args.world_hash_watch))!=len(args.world_hash_watch) or any(len(s)!=16 or any(c not in '0123456789abcdef' for c in s) or int(s,16)==0 for s in args.world_hash_watch)):
        p.error('--world-hash-watch requires stride,1..64 unique nonzero16-digit lowercase hex IDs')
    if args.economy_watch is not None or args.economy_watch_window is not None:
        from economy_watch_config import validate_configuration
        try:
            validate_configuration(args.economy_watch, args.economy_watch_window)
        except ValueError as error:
            p.error(str(error))
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--economy-watch requires Linux, a snapshot and --world-identities')
    if args.navmesh_post_observe is not None:
        from navmesh_post_config import validate_window
        try:
            validate_window(args.navmesh_post_observe)
        except ValueError as error:
            p.error(str(error))
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--navmesh-post-observe requires Linux, a snapshot and --world-identities')
    if args.world_motion_watch is not None or args.world_motion_window is not None:
        from world_motion_evidence import validate_configuration
        try:
            validate_configuration(args.world_motion_watch, args.world_motion_window)
        except ValueError as error:
            p.error(str(error))
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--world-motion-watch requires Linux, a snapshot and --world-identities')
    if args.world_health_ticks and (not args.world_hash_watch or not 1<=args.world_health_ticks[0]<=args.world_health_ticks[1]):
        p.error('--world-health-ticks requires --world-hash-watch and ticks 1 <= FIRST <= LAST')
    if args.fp_attack_capture and (not args.fp_redirect or not args.world_identities or not 1<=args.fp_attack_capture[0]<=args.fp_attack_capture[1]):
        p.error('--fp-attack-capture requires --fp-redirect, --world-identities and ticks 1 <= FIRST <= LAST')
    if args.fp_attack_watch and (not args.fp_attack_capture or len(args.fp_attack_watch)>32 or len(set(args.fp_attack_watch))!=len(args.fp_attack_watch) or any(len(s)!=16 or any(c not in '0123456789abcdef' for c in s) or int(s,16)==0 for s in args.fp_attack_watch)):
        p.error('--fp-attack-watch requires --fp-attack-capture and 1..32 unique nonzero 16-digit lowercase hex IDs')
    if args.command_plan == 'docking':args.docking_state = True
    if args.docking_exit!='diagonal' and args.command_plan!='docking':p.error('--docking-exit above requires the docking command plan')
    if args.docking_shape_refresh and not args.docking_shape_rng:p.error('--docking-shape-refresh requires --docking-shape-rng')
    if args.docking_state and not (args.command_test and args.fleet_state):p.error('--docking-state requires --command-test and --fleet-state')
    if args.docking_shape_rng:
        if not args.docking_state or not args.shape_rng or not args.shape_initial_refresh:p.error('--docking-shape-rng requires docking state, --shape-rng and --shape-initial-refresh')
    if args.damage_diag:
        if not args.snapshot:p.error('--damage-diag requires snapshot boot')
        args.actor_diag = True
    if args.contact_diag:
        if not args.snapshot:p.error('--contact-diag requires snapshot boot')
        args.actor_diag = True
    if args.npc_rng or args.npc_deadline or args.npc_pilot:args.npc_diag = True
    if args.npc_diag:
        if not args.snapshot or args.mode!='battle':p.error('--npc-diag requires a battle snapshot')
        args.world_identities = True
        args.interrupt_diag = True
    if args.interrupt_rng:args.interrupt_diag = True
    if args.interrupt_diag:
        args.ai_diag = True
    if args.radar_initial_refresh and not args.radar_rng:p.error('--radar-initial-refresh requires --radar-rng')
    if args.radar_rng and not args.gate_so:args.radar_serial = True  # the Linux gate: with --gravidar (its radar pass), below
    if args.radar_serial:
        if not args.serial_pathing:p.error('--radar-serial requires --serial-pathing')
        args.radar_diag = True
    if args.radar_diag:
        args.ai_diag = True
    if args.command_test and (args.mode != 'battle' or not args.snapshot):
        p.error('--command-test requires a battle snapshot')
    if args.command_plan != 'combat' and not args.command_test:
        p.error('--command-plan requires --command-test')
    if args.boost_diag and not args.command_test:
        p.error('--boost-diag requires --command-test')
    if args.travel_diag and not args.command_test:
        p.error('--travel-diag requires --command-test')
    if bool(args.command_replay) != (args.command_plan == 'replay'):
        p.error('--command-replay and --command-plan replay require each other')
    replay = replay_plan(args.command_replay) if args.command_replay else None
    if args.order_state and not (args.strict_physics and args.steering_init):
        p.error('--order-state requires --strict-physics and --steering-init')
    if args.spline_refresh and not (args.spline_diag and args.agent_full):
        p.error('--spline-refresh requires --spline-diag and --agent-full')
    if args.spline_state and not (args.spline_diag and args.order_state):
        p.error('--spline-state requires --spline-diag and --order-state')
    if args.spline_join and not (args.spline_diag and args.agent_full and args.serial_pathing):
        p.error('--spline-join requires --spline-diag, --agent-full and --serial-pathing')
    if args.fleet_state and not args.spline_state:
        p.error('--fleet-state requires --spline-state')
    if args.command_plan=='fleet' and not args.fleet_state:
        p.error('--command-plan fleet requires --fleet-state')
    if not 1 <= args.trace_stride <= 600:
        p.error('--trace-stride must be 1..600')
    if args.trace_window and not 0 <= args.trace_window[0] <= args.trace_window[1] <= 18000:
        p.error('--trace-window must satisfy 0 <= FIRST <= LAST <= 18000')
    if args.avoidance_refresh and not args.flight_full:
        p.error('--avoidance-refresh requires --flight-full')
    if args.steering_init and not args.flight_rng:
        p.error('--steering-init requires --flight-rng')
    if args.strict_physics and not args.strict_state:
        p.error('--strict-physics requires --strict-state')
    if args.strict_state and args.mode != 'battle':
        p.error('--strict-state requires battle mode')
    if args.shield_refresh and (not args.strict_state or not args.snapshot):
        p.error('--shield-refresh requires a strict-state battle snapshot')
    if args.travel_determinism:
        if args.travel_snapshot:
            p.error('--travel-determinism and --travel-snapshot are alternatives')
        if (not args.gate_so or not args.snapshot or not args.world_identities
                or not args.serial_pathing or not (args.path_determinism or 0) & 2):
            p.error('--travel-determinism needs --gate-so, a snapshot, --world-identities, '
                    '--serial-pathing and path determinism bit 2')
    if args.gate_so:
        # The Linux gate core owns fixed dt itself (snapshot boot) and has no fixture modules yet;
        # world identities and the world hash are ported (src/native/engine/linux/gate_world.h).
        if not args.snapshot or args.mode not in ('clock', 'battle'):
            p.error('--gate-so supports the snapshot boot with --mode clock or battle only')
        if args.mode == 'battle' and not args.snapshot_prebind:
            p.error('--gate-so --mode battle needs --snapshot-prebind (the Linux gate binds the snapshot fixture)')
        allowed = {'gate_so', 'snapshot', 'mode', 'session_clients', 'seed_rng', 'out', 'serial_pathing', 'path_determinism', 'region_rng', 'ai_wait_rng', 'md_resume_rng', 'boot_hold', 'event_order', 'event_rows', 'event_rng', 'event_rng_rows_window', 'build_rng', 'economy_load_rng', 'gravidar', 'gravidar_deadlines', 'travel_snapshot', 'runtime_ids', 'runtime_id_callers', 'runtime_id_removes', 'world_controller_rows', 'runtime_ids_local','script_rng', 'script_rng_mask', 'script_rng_rows', 'script_rng_rows_window', 'script_rng_trace', 'script_rng_natural', 'script_rng_unmapped', 'md_timed_rng', 'find_order', 'loadout_order', 'loadout_order_rows', 'attention_all', 'nav_key', 'step_trace', 'step_trace_ticks', 'step_chain', 'fp_redirect', 'fp_redirect_watch', 'fp_redirect_ticks', 'fp_redirect_solver', 'coverage', 'coverage_list', 'coverage_from', 'tick_hz','gravidar_wide', 'spawn_rng', 'weapon_fire_rng', 'engine_refresh_rng', 'spline_join_all', 'actor_rng_all', 'actor_rng_rows', 'player_timer', 'tempzone_order', 'warp_rng', 'warp_exit', 'flight_limits', 'body1_mass', 'body_step_diag', 'velocity_diag', 'impulse_diag', 'ik_diag', 'ik_step', 'ik_wrap', 'mining_camera', 'mass_traffic', 'region_pass', 'pass_stride', 'created_identities', 'created_load', 'portable_created', 'nav_cadence', 'nav_params_init', 'nav_probe_init', 'nav_diag', 'nav_rng', 'nav_initial_refresh', 'attention_diag', 'attention_rng', 'attention_initial_refresh', 'shape_diag', 'shape_rng', 'shape_initial_refresh', 'shape_refresh', 'radar_rng', 'radar_initial_refresh', 'steer_roll', 'avoid_angle', 'probes_diag', 'pursuit_speed', 'weave_phase', 'contact_diag', 'worker_layout', 'island_order', 'constraint_diag', 'contact_mass', 'path_budget', 'session_md', 'sound_rng', 'death_all', 'death_all_rows', 'wreck_clock_rows', 'path_transforms', 'contact_orient', 'ui_lazy', 'bullet_cadence',
                   'fork_save', 'fork_save_budget_ms', 'fork_save_watchdog', 'fork_save_every', 'fork_save_slot', 'world_identities', 'world_hash_stride', 'world_hash_schema', 'world_hash_watch', 'world_hash_shields',
                   'fp_redirect_drones', 'world_health_ticks', 'fp_attack_capture', 'fp_attack_watch'}
        allowed.add('travel_determinism')
        allowed.add('area_jobs')
        # The battle fixture on Linux (linux/gate_battle.h, gate_flight.h): the snapshot's twelve, their state row, steering.
        allowed.update(('snapshot_prebind', 'actor_diag', 'strict_state', 'shield_refresh', 'order_state', 'fleet_state',
                        'flight_diag', 'flight_rng', 'flight_full', 'avoidance_refresh', 'steering_init', 'agent_full', 'spline_diag', 'spline_refresh', 'spline_state', 'params_init', 'strict_physics', 'body_diag', 'params_diag'))
        allowed.add('path_transform_observe')
        allowed.update(('world_motion_watch', 'world_motion_window', 'economy_watch', 'economy_watch_window', 'navmesh_post_observe'))
        allowed.update(('world_log_mode', 'world_rolling_slices', 'probe_profile', 'status_stride'))
        unported = sorted(k for k, v in vars(args).items() if k not in allowed and v != p.get_default(k))
        if unported:
            p.error('not ported to the Linux gate: ' + ', '.join('--' + k.replace('_', '-') for k in unported))
        if args.params_diag and args.fp_redirect:
            p.error('--params-diag and --fp-redirect both hook the Linux flight-parameter refresh entry (0x14378c0): use one')
    if not args.snapshot and not args.fixedtick_dll:
        p.error('ordinary gate requires --fixedtick-dll')
    agent = args.agent_diag or args.agent_rng or args.agent_full or args.spline_diag
    ship = args.ship_diag or args.ship_rng
    attention = args.attention_diag or args.attention_rng or args.attention_initial_refresh
    death = args.death_diag or args.death_rng
    bullet = args.bullet_diag or args.bullet_rng
    weapon = args.weapon_diag or args.weapon_rng or bullet
    nav = args.nav_diag or args.nav_rng or args.nav_initial_refresh
    shape = args.shape_diag or args.shape_rng or args.shape_initial_refresh
    if (args.flight_diag or args.flight_rng or args.flight_full or args.ai_diag or args.ai_rng or agent or ship or weapon or nav or shape or death or attention or args.mass_diag or args.params_init or args.params_diag or args.velocity_diag) and not args.snapshot:
        p.error('native fixture experiments require snapshot boot without the fixedtick DLL')
    if args.out.exists():
        p.error('output must be a new directory so previous native inputs remain frozen')
    root = Path(__file__).resolve().parents[2]
    args.out.mkdir(parents=True)
    for directory in ('ui', 'native', 'md'):
        (args.out/directory).mkdir()
    if args.gate_dll:
        gate_target = 'native/libx4lan_gate_64.so' if args.gate_dll.suffix.lower() == '.so' else 'native/x4lan_gate_64.dll'
        gate_input = (args.gate_dll, gate_target)
    else:
        gate_target = 'native/libx4lan_gate_64.so' if args.gate_so.name == 'libx4lan_gate_64.so' else 'native/x4lan_gate.so'
        gate_input = (args.gate_so, gate_target)
    inputs = [gate_input, (root/'tools/dev/native_gate_probe.lua', 'ui/native_gate_probe.lua')]
    if args.stage_gate_so:
        inputs.append((args.stage_gate_so, 'native/libx4lan_gate_64.so'))
    if not args.snapshot:
        inputs.append((args.fixedtick_dll, 'native/x4lan_fixedtick_64.dll'))
    for source, target in inputs:
        if target.startswith('native/'):
            _link_or_copy(source, args.out/target)
        else:
            shutil.copy2(source, args.out/target)
    if args.mode == 'battle':
        shutil.copy2(root/'tools/dev/native_gate_battle.xml', args.out/'md/native_gate_battle.xml')
    ui_files = 'ui/native_gate_probe.lua\n'
    if args.order_state:
        shutil.copy2(root/'tools/dev/native_gate_orders.lua', args.out/'ui/native_gate_orders.lua')
        ui_files = 'ui/native_gate_orders.lua\n'+ui_files
    if args.fleet_state:
        shutil.copy2(root/'tools/dev/native_gate_fleet.lua', args.out/'ui/native_gate_fleet.lua')
        ui_files = 'ui/native_gate_fleet.lua\n'+ui_files
    if args.docking_state:
        (args.out/'libraries').mkdir()
        shutil.copy2(root/'tools/dev/native_gate_dock_plan.xml',args.out/'libraries/constructionplans.xml')
        shutil.copy2(root/'tools/dev/native_gate_docking.lua',args.out/'ui/native_gate_docking.lua')
        ui_files = 'ui/native_gate_docking.lua\n'+ui_files
    if args.command_test:
        shutil.copy2(root/'tools/dev/native_gate_commands.lua', args.out/'ui/native_gate_commands.lua')
        shutil.copy2(root/'tools/dev/native_gate_commands.xml', args.out/'md/native_gate_commands.xml')
        ui_files = 'ui/native_gate_commands.lua\n'+ui_files
        if args.command_plan == 'live':
            shutil.copy2(root/'tools/dev/native_gate_live.lua', args.out/'ui/native_gate_live.lua')
            ui_files = 'ui/native_gate_live.lua\n'+ui_files
    if args.player_orders:
        for name in ('native_gate_player_orders.lua','native_gate_player_orders_core.lua'):
            shutil.copy2(root/'tools/dev'/name,args.out/'ui'/name)
        shutil.copy2(root/'tools/dev/native_gate_player_orders.xml',args.out/'md/native_gate_player_orders.xml')
        ui_files = 'ui/native_gate_player_orders_core.lua\nui/native_gate_player_orders.lua\n'+ui_files
    if args.join or args.join_package or args.join_early:
        # Hot join: the JOIN input section and the probe state providers (native_gate_join_core.lua).
        shutil.copy2(root/'tools/dev/native_gate_join_core.lua', args.out/'ui/native_gate_join_core.lua')
        ui_files = 'ui/native_gate_join_core.lua\n'+ui_files
    if args.join or args.join_package or args.join_early or args.session_clients:
        # The shipyard diagnostic's and the build refresh's cues (native_gate_join_shipyards = {ticks},
        # native_gate_join_refresh_builds); they act only on the probe's events, which only a join raises. Every play
        # overlay carries the file, joins or not, so that a session, a drop-in session and a joiner's overlay of one
        # release have the same files where X4 looks a patch up by its path: an X4 that waits with one of them takes
        # another in place, no restart (src/lockstep/launcher/netlobby.py LobbyGame.refusal; 25 Nov: this file was the
        # only one that differed).
        shutil.copy2(root/'tools/dev/native_gate_join_shipyards.xml', args.out/'md/native_gate_join_shipyards.xml')
    if args.session_clients:
        # Protocol 3 input multiplexer (pilot, orders and hit claim sections share one blob).
        shutil.copy2(root/'tools/dev/native_gate_inputs_core.lua',args.out/'ui/native_gate_inputs_core.lua')
        # Relayed UI FFI calls' section codec (native_gate_ui_relay, presentation/ui/replay/ui_exports.h).
        shutil.copy2(root/'tools/dev/native_gate_ffi_relay_core.lua',args.out/'ui/native_gate_ffi_relay_core.lua')
        ui_files = 'ui/native_gate_inputs_core.lua\nui/native_gate_ffi_relay_core.lua\n'+ui_files
    # The session defaults (native_gate_defaults.lua): a battle snapshot session on the Windows gate runs the default stack;
    # every other overlay is the bare gate, said in its config and in the probe's log (DEFAULTS_OFF).
    fixtures = [name for name in ('command_test', 'docking_state', 'docking_shape_rng', 'docking_shape_refresh')
                if getattr(args, name, None)]
    bare_why = ('--bare' if args.bare else 'the Linux gate runs the core subset' if args.gate_so else
                'a fixed-tick boot' if not args.snapshot else 'clock mode' if args.mode != 'battle' else
                'two-player fixtures: ' + ', '.join(fixtures) if fixtures else None)
    if bare_why:
        ui_files = 'ui/native_gate_defaults.lua\n' + ui_files
        shutil.copy2(root/'tools/dev/native_gate_defaults.lua', args.out/'ui/native_gate_defaults.lua')
        print(f'DEFAULTS_OFF native_gate_defaults = false ({bare_why})')
        if args.session_md:
            session_defaults.ship_md(args.out)
            print('SESSION_MD the default stack MD scripts and stock script patches shipped')
    else:
        ui_files = '\n'.join(session_defaults.ship_files(args.out, ui_files.split())) + '\n'
        print('DEFAULTS session overlay: the default stack (tools/dev/native_gate_defaults.lua) on top of these flags')
    (args.out/'ui.xml.files').write_text(ui_files, encoding='utf-8')
    (args.out/'ui/config.lua.append').write_text(('X4LAN_CONFIG.native_gate_defaults = false  -- ' + bare_why + '\n' if bare_why else '') +
                                                 '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.native_gate_hash = "%s"
X4LAN_CONFIG.native_gate_start_time = 5
X4LAN_CONFIG.test_profile = "45841"
X4LAN_CONFIG.host = "127.0.0.1"
X4LAN_CONFIG.port = @X4LANE_PORT@
X4LAN_CONFIG.token = "@X4LANE_TOKEN@"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
''' % args.mode, encoding='utf-8')
    with (args.out / 'ui/config.lua.append').open('a', encoding='utf-8') as config:
        if args.navmesh_post_observe is not None:
            config.write('X4LAN_CONFIG.native_gate_navmesh_post_observe = {%d,%d}\n' % tuple(args.navmesh_post_observe))
        if args.economy_watch is not None:
            config.write(f"X4LAN_CONFIG.native_gate_economy_watch = '{args.economy_watch}'\n")
            config.write('X4LAN_CONFIG.native_gate_economy_watch_window = {%d,%d}\n' % tuple(args.economy_watch_window))
        if args.world_motion_watch is not None:
            config.write('X4LAN_CONFIG.native_gate_world_motion_watch = {' + ','.join(repr(saved) for saved in args.world_motion_watch) + '}\n')
            config.write('X4LAN_CONFIG.native_gate_world_motion_window = {%d,%d}\n' % tuple(args.world_motion_window))
        if args.world_log_mode == 'hashes':
            config.write('X4LAN_CONFIG.native_gate_world_detail_rows = false\n')
        if args.world_rolling_slices is not None:
            config.write(f'X4LAN_CONFIG.native_gate_world_rolling_slices = {args.world_rolling_slices}\n')
        if args.status_stride is not None:
            config.write(f'X4LAN_CONFIG.native_gate_status_stride = {args.status_stride}\n')
        if args.probe_profile:
            config.write('X4LAN_CONFIG.native_gate_probe_profile = true\n')
    if args.session_clients:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@\n')
    if args.command_test:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_command_test = "{args.command_test}"\n')
            config.write(f'X4LAN_CONFIG.native_gate_command_plan = "{args.command_plan}"\n')
            if replay:
                config.write('X4LAN_CONFIG.native_gate_command_replay = '+replay+'\n')
            if args.docking_state:
                config.write('X4LAN_CONFIG.native_gate_docking_state = true\n')
                config.write(f'X4LAN_CONFIG.native_gate_docking_exit = "{args.docking_exit}"\n')
            if args.boost_diag or args.command_plan == 'withdraw':
                config.write('X4LAN_CONFIG.native_gate_boost_diag = true\n')
            if args.travel_diag or args.command_plan == 'travel':
                config.write('X4LAN_CONFIG.native_gate_travel_diag = true\n')
    if player_order_lines:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(player_order_lines)
    if args.order_state:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_order_state = true\n')
    if args.fleet_state:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_fleet_state = true\n')
    if args.trace_stride != 1:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_trace_stride = {args.trace_stride}\n')
    if args.trace_window:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_trace_window = {'+','.join(map(str,args.trace_window))+'}\n')
    if any((args.seed_rng, args.flight_rng, args.ai_rng, args.agent_rng, args.ship_rng,
            args.weapon_rng, args.nav_rng, args.shape_rng, args.bullet_rng, args.death_rng, args.attention_rng,args.npc_rng)):
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_rng_schema = 2\n')
    if args.snapshot:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_snapshot_sha = "'+(args.snapshot_sha or snapshot_checksum or hashlib.sha256(args.snapshot.read_bytes()).hexdigest())+'"\n')
            if fixture:config.write('X4LAN_CONFIG.native_gate_snapshot_fixture = {'+','.join(repr(saved) for saved in fixture)+'}\n')
    if args.serial_pathing:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_serial_pathing = true\n')
    if args.runtime_ids:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--runtime-ids needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_runtime_ids = true\n')
    if args.script_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--script-rng needs --gate-so, the snapshot boot and --world-identities')
        mask = args.script_rng_mask if args.script_rng_mask is not None else 3
        if args.script_rng_natural and not args.script_rng_rows:
            p.error('--script-rng-natural needs --script-rng-rows')
        if args.script_rng_trace and not (args.script_rng_rows or args.script_rng_rows_window):
            p.error('--script-rng-trace needs --script-rng-rows or --script-rng-rows-window')
        if args.script_rng_unmapped and not mask & 1:
            p.error('--script-rng-unmapped needs the AI bit of the mask')
        if not mask & 3:
            p.error('--script-rng-mask needs the AI or the MD bit')
        if args.md_timed_rng and not mask & 2:
            p.error('--md-timed-rng needs the MD bit of the mask')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_script_rng = '{args.script_rng}'\n")
            config.write(f'X4LAN_CONFIG.native_gate_script_rng_mask = {mask}\n')
            if args.script_rng_rows:
                config.write('X4LAN_CONFIG.native_gate_script_rng_rows = true\n')
                config.write(f'X4LAN_CONFIG.native_gate_script_rng_rows_ticks = {args.script_rng_rows}\n')
            if args.script_rng_rows_window:
                first, last = args.script_rng_rows_window
                if not 1 <= first <= last or last - first > 600:
                    p.error('--script-rng-rows-window needs 1 <= FIRST <= LAST, at most 600 apart')
                if not args.script_rng_rows:
                    config.write('X4LAN_CONFIG.native_gate_script_rng_rows = true\n')
                config.write(f'X4LAN_CONFIG.native_gate_script_rng_rows_window = {{{first}, {last}}}\n')
            if args.script_rng_natural:
                config.write('X4LAN_CONFIG.native_gate_script_rng_natural = true\n')
            if args.script_rng_trace:
                config.write('X4LAN_CONFIG.native_gate_script_rng_trace = true\n')
            if args.script_rng_unmapped:
                config.write("X4LAN_CONFIG.native_gate_script_rng_unmapped = 'key'\n")
            if args.md_timed_rng:
                config.write('X4LAN_CONFIG.native_gate_md_timed_rng = true\n')
    elif (args.script_rng_mask is not None or args.script_rng_rows or args.script_rng_rows_window or args.script_rng_natural or args.script_rng_trace or
          args.script_rng_unmapped or args.md_timed_rng):
        p.error('these options need --script-rng')
    if args.nav_cadence:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--nav-cadence needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_nav_cadence = '{args.nav_cadence}'\n")
            if args.nav_params_init:
                config.write('X4LAN_CONFIG.native_gate_nav_params_init = true\n')
            if args.nav_key:
                if not args.world_identities:
                    p.error('--nav-key needs --world-identities')
                config.write('X4LAN_CONFIG.native_gate_nav_key = true\n')
            if args.nav_probe_init:
                config.write('X4LAN_CONFIG.native_gate_nav_probe_init = true\n')
    elif args.nav_params_init or args.nav_probe_init or args.nav_key:
        p.error('--nav-params-init, --nav-probe-init and --nav-key need --nav-cadence')
    if args.created_identities:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--created-identities needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_created_identities = true\n')
            if args.created_load:
                config.write('X4LAN_CONFIG.native_gate_created_load = true\n')
            if args.portable_created:
                config.write('X4LAN_CONFIG.native_gate_portable_created = true\n')
    elif args.created_load or args.portable_created:
        p.error('--created-load and --portable-created need --created-identities')
    if args.gravidar_wide:
        if not args.gravidar:
            p.error('--gravidar-wide needs --gravidar')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_gravidar_wide = '{args.gravidar_wide}'\n")
    if args.spawn_rng:
        if not args.gate_so or not args.snapshot:
            p.error('--spawn-rng needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_spawn_rng = '{args.spawn_rng}'\n")
    if args.weapon_fire_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--weapon-fire-rng needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_weapon_fire_rng = true\n')
    if args.economy_load_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--economy-load-rng needs --gate-so, snapshot boot and --world-identities')
        with (args.out / 'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_economy_load_rng = true\n')
    if args.build_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--build-rng needs --gate-so, the snapshot boot and --world-identities')
        with (args.out / 'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_build_rng = true\n')
    if args.engine_refresh_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--engine-refresh-rng needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_engine_refresh_rng = true\n')
    if args.actor_rng_all:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--actor-rng-all needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_agent_rng = true\n')
            config.write('X4LAN_CONFIG.native_gate_ship_rng = true\n')
            config.write('X4LAN_CONFIG.native_gate_actor_rng_all = true\n')
            if args.actor_rng_rows:
                config.write('X4LAN_CONFIG.native_gate_actor_rng_rows = true\n')
    elif args.actor_rng_rows:
        p.error('--actor-rng-rows needs --actor-rng-all')
    if args.player_timer:
        if not args.gate_so or not args.snapshot:
            p.error('--player-timer needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_player_timer = true\n')
    if args.warp_rng:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--warp-rng needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_warp_rng = '{args.warp_rng}'\n")
    if args.tempzone_order:
        if not args.gate_so or not args.snapshot:
            p.error('--tempzone-order needs --gate-so and the snapshot boot')
        if not (args.travel_snapshot or args.travel_determinism):
            p.error('--tempzone-order needs --travel-snapshot or --travel-determinism '
                    '(complete pathing command-list splices)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write("X4LAN_CONFIG.native_gate_tempzone_order = 'order'\n")
    if args.warp_exit:
        if not args.gate_so or not args.snapshot:
            p.error('--warp-exit needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_warp_exit = true\n')
    if args.flight_limits:
        if not args.gate_so or not args.snapshot:
            p.error('--flight-limits needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_flight_limits = true\n')
    if args.body1_mass:
        if not args.gate_so or not args.snapshot:
            p.error('--body1-mass needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_body1_mass = '{args.body1_mass}'"+chr(10))
    if args.ik_wrap:
        if not args.gate_so or not args.snapshot:
            p.error('--ik-wrap needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ik_wrap = true'+chr(10))
    if args.probes_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_probes_diag = true'+chr(10))
    if args.weave_phase:
        if not args.gate_so or not args.snapshot:
            p.error('--weave-phase needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_weave_phase = true'+chr(10))
    if args.sound_rng:
        if not args.snapshot or not (args.mass_traffic or args.region_pass):
            p.error('--sound-rng needs the snapshot boot and --mass-traffic or --region-pass (the region camera group)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_sound_rng = '{args.sound_rng}'"+chr(10))
    if args.death_all:
        if not args.snapshot:
            p.error('--death-all needs the snapshot boot (the world identities key the ships)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write("X4LAN_CONFIG.native_gate_death_rng = 'all'"+chr(10))
    if args.bullet_cadence:
        if not args.snapshot:
            p.error('--bullet-cadence needs the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_bullet_cadence = {args.bullet_cadence!r}'+chr(10))
    if args.ui_lazy:
        if not args.snapshot or not args.world_identities:
            p.error('--ui-lazy needs the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_ui_lazy = {args.ui_lazy!r}'+chr(10))
    if args.contact_orient:
        if not args.snapshot or not args.world_identities:
            p.error('--contact-orient needs the snapshot boot and --world-identities')
        value = 'true' if args.contact_orient == 'on' else repr(args.contact_orient)
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_contact_orient = {value}'+chr(10))
    if args.path_transforms:
        if not args.snapshot or not args.serial_pathing or not args.travel_determinism:
            p.error('--path-transforms needs the snapshot boot, --serial-pathing and --travel-determinism (the inline batch jobs)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_path_transforms = '{args.path_transforms}'"+chr(10))
    if args.wreck_clock_rows:
        first, last = args.wreck_clock_rows
        if not 1 <= first <= last:
            p.error('--wreck-clock-rows FIRST LAST needs 1 <= FIRST <= LAST')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_wreck_clock_rows = {{{first}, {last}}}'+chr(10))
    if args.death_all_rows:
        if not args.death_all:
            p.error('--death-all-rows needs --death-all')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_death_all_rows = true'+chr(10))
    if args.path_budget is not None:
        if not args.snapshot or not args.serial_pathing or args.path_budget < 1:
            p.error('--path-budget N needs N >= 1, the snapshot boot and --serial-pathing')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_path_budget = {args.path_budget}'+chr(10))
    if args.area_jobs:
        if not args.gate_so or not args.snapshot:
            p.error('--area-jobs needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_area_jobs = true'+chr(10))
    if args.contact_mass:
        if not args.gate_so or not args.snapshot:
            p.error('--contact-mass needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_contact_mass = true'+chr(10))
    if args.island_order:
        if not args.snapshot or not args.world_identities:
            p.error('--island-order needs the snapshot boot and the world identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_island_order = true'+chr(10))
    if args.constraint_diag:
        if not args.snapshot or args.mode != 'battle':
            p.error('--constraint-diag needs a battle snapshot (the fixture actors)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_constraint_diag = true'+chr(10))
    if args.pursuit_speed:
        if not args.gate_so or not args.snapshot:
            p.error('--pursuit-speed needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_pursuit_speed = true'+chr(10))
    if args.avoid_angle:
        if not args.gate_so or not args.snapshot:
            p.error('--avoid-angle needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_avoid_angle = true'+chr(10))
    if args.steer_roll:
        if not args.gate_so or not args.snapshot:
            p.error('--steer-roll needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_steer_roll = true'+chr(10))
    if args.ik_step:
        if not args.gate_so or not args.snapshot:
            p.error('--ik-step needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ik_step = true'+chr(10))
    if args.ik_diag:
        if not args.gate_so or not args.snapshot:
            p.error('--ik-diag needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ik_diag = true'+chr(10))
    if args.impulse_diag:
        if not args.gate_so or not args.snapshot:
            p.error('--impulse-diag needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_impulse_diag = true'+chr(10))
    if args.body_step_diag:
        if not args.gate_so or not args.snapshot:
            p.error('--body-step-diag needs --gate-so and the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_body_step_diag = true'+chr(10))
    if args.shape_refresh:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--shape-refresh needs --gate-so, the snapshot boot and --world-identities')
        if not args.mass_traffic and not args.region_pass:
            p.error('--shape-refresh needs --mass-traffic or --region-pass (a pass join)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_shape_refresh = '{args.shape_refresh}'" + chr(10))
    if args.mining_camera:
        if not args.gate_so or not args.snapshot:
            p.error('--mining-camera needs --gate-so and the snapshot boot')
        if not (args.mass_traffic or args.region_pass):
            p.error('--mining-camera needs --mass-traffic or --region-pass (a pass join)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write("X4LAN_CONFIG.native_gate_mining_camera = 'view'\n")
    if args.mass_traffic or args.region_pass or args.pass_stride is not None:
        if not args.gate_so or not args.snapshot:
            p.error('--mass-traffic, --region-pass and --pass-stride need --gate-so and the snapshot boot')
        if args.pass_stride is not None and (not 1 <= args.pass_stride <= 16 or 'sync' not in (args.mass_traffic, args.region_pass)):
            p.error('--pass-stride needs 1..16 and a synced pass')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            if args.mass_traffic:
                config.write(f"X4LAN_CONFIG.native_gate_mass_traffic = '{args.mass_traffic}'\n")
            if args.region_pass:
                config.write(f"X4LAN_CONFIG.native_gate_region_pass = '{args.region_pass}'\n")
            if args.pass_stride is not None:
                config.write(f'X4LAN_CONFIG.native_gate_pass_stride = {args.pass_stride}\n')
    if args.spline_join_all:
        if not args.gate_so or not args.snapshot or not args.serial_pathing:
            p.error('--spline-join-all needs --gate-so, the snapshot boot and --serial-pathing')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_spline_join = true\n')
            config.write('X4LAN_CONFIG.native_gate_spline_join_all = true\n')
    if args.find_order:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--find-order needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_find_order = '{args.find_order}'\n")
    if args.fork_save:
        ticks, _, name = args.fork_save.partition(':')
        ticks = ticks.split(',')
        name = name or (f'join_{ticks[0]}' if len(ticks) == 1 else 'join')
        # Several ticks: each file is NAME followed by its tick, at most 15 characters in all.
        longest = len(name) + (len(ticks[-1]) if len(ticks) > 1 else 0)
        if not args.gate_so or not args.snapshot or not all(t.isdigit() and 2 <= int(t) <= 10**9 for t in ticks) or \
                any(int(a) >= int(b) for a, b in zip(ticks, ticks[1:])) or not 1 <= len(name) <= longest <= 15 or \
                any(not (ch.isascii() and (ch.isalnum() or ch in '_-')) for ch in name) or (len(ticks) > 1 and args.fork_save_every):
            p.error('--fork-save needs --gate-so, the snapshot boot, increasing ticks 2..10^9 (several only without --fork-save-every) '
                    'and a name of letters, digits, _ or -, at most 15 characters with the tick')
        tick = ticks[0] if len(ticks) == 1 else '{' + ', '.join(ticks) + '}'
        if not 1 <= args.fork_save_budget_ms <= 2000 or not 2 <= args.fork_save_watchdog <= 3600 or \
                (args.fork_save_every is not None and not 2 <= args.fork_save_every <= 10**6) or \
                (args.fork_save_slot is not None and not 1 <= args.fork_save_slot <= 8):
            p.error('--fork-save-budget-ms 1..2000, --fork-save-watchdog 2..3600, --fork-save-every 2..10^6, --fork-save-slot 1..8')
        every = (f', every = {args.fork_save_every}' if args.fork_save_every else '') + (f", slot = 'p{args.fork_save_slot}'" if args.fork_save_slot else '')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_fork_save = {{tick = {tick}, name = '{name}', budget_ms = {args.fork_save_budget_ms}, "
                         f"watchdog_s = {args.fork_save_watchdog}{every}}}\n")
    elif args.fork_save_budget_ms != 50 or args.fork_save_watchdog != 600 or args.fork_save_every is not None or args.fork_save_slot is not None:
        p.error('--fork-save-budget-ms, --fork-save-watchdog, --fork-save-every and --fork-save-slot need --fork-save')
    if args.join or args.join_package or args.join_early:
        if args.gate_so or not args.gate_dll or not args.snapshot or not args.session_clients or not args.world_identities:
            p.error('--join and --join-package need the Windows gate (--gate-dll), the snapshot boot, --session-clients and '
                    '--world-identities')
        if args.join_early and (args.join_package or args.join_package_sha):
            p.error('--join-early takes no package: the launcher stages it after X4 started')
        joiner = ''
        if args.join_early:
            joiner = (f", joiner = {{package = './extensions/x4_lan_lab/native/join.x4join', sha = 'early', "
                      f"ready = './extensions/x4_lan_lab/native/{JOIN_READY}', mode = '{args.join_mode}'}}")
        elif args.join_package:
            sha = (args.join_package_sha or '').lower()
            if len(sha) != 64 or any(c not in '0123456789abcdef' for c in sha) or not args.join_package.is_file():
                p.error('--join-package needs the package file and --join-package-sha (64 hex)')
            if hashlib.sha256(args.join_package.read_bytes()).hexdigest() != sha:
                p.error('--join-package does not match --join-package-sha')
            (args.out/'native').mkdir(parents=True, exist_ok=True)
            shutil.copyfile(args.join_package, args.out/'native'/'join.x4join')
            joiner = (f", joiner = {{package = './extensions/x4_lan_lab/native/join.x4join', sha = '{sha}', "
                      f"mode = '{args.join_mode}'}}")
        elif args.join_package_sha or args.join_mode != 'strict':
            p.error('--join-package-sha and --join-mode need --join-package or --join-early')
        absent = ''
        if args.join_absent:
            try:
                slots = sorted({int(v) for v in args.join_absent.split(',') if v.strip()})
            except ValueError:
                slots = []
            if not slots or slots[0] < 2 or slots[-1] > 8:
                p.error('--join-absent needs slots 2..8 (slot 1 is never absent)')
            absent = f", absent = {{{', '.join(map(str, slots))}}}"
        rejoin = ''
        if args.join_rejoin:
            try:
                again = sorted({int(v) for v in args.join_rejoin.split(',') if v.strip()})
            except ValueError:
                again = []
            listed = {int(v) for v in (args.join_absent or '').split(',') if v.strip().isdigit()}
            if not again or again[0] < 2 or again[-1] > 8 or set(again) & listed:
                p.error('--join-rejoin needs slots 2..8, none of them absent (slot 1 is never dropped and rejoined)')
            rejoin = f", rejoin = {{{', '.join(map(str, again))}}}"
        # A joiner saves too once it plays (every present slot saves at a later join's SAVE_AT): in its own join mode, the
        # session's (run t1, 5 Dec: a joiner left at 'strict' refused the second joiner's save, reason unsupported_module).
        save = args.join or (args.join_mode if args.join_package or args.join_early else 'strict')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_join = {{save = '{save}'{joiner}{absent}{rejoin}}}\n")
    elif args.join_package_sha or args.join_mode != 'strict' or args.join_absent or args.join_rejoin or args.join_early:
        p.error('--join-package-sha, --join-mode, --join-absent and --join-rejoin need --join or --join-package')
    if args.attention_all:
        if not args.gate_so or not args.snapshot or not args.world_identities:
            p.error('--attention-all needs --gate-so, the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_attention_initial_refresh = true\n')
            config.write('X4LAN_CONFIG.native_gate_attention_all = true\n')
    if args.path_transform_observe:
        first, last = args.path_transform_observe
        if (not args.gate_so or not args.snapshot or not args.world_identities or
                not args.travel_determinism or args.step_chain or first < 1 or last < first or last - first >= 600):
            p.error('--path-transform-observe needs Linux ordered pathing, identities, a window of at most 600 ticks, and no step chain')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_path_transform_observe = {{{first}, {last}}}\n')
    if args.step_trace:
        ids = [i.lower() for i in args.step_trace]
        if not args.gate_so or not args.snapshot or not args.world_identities or len(ids) > 4 or any(len(i) != 16 or any(c not in '0123456789abcdef' for c in i) for i in ids):
            p.error('--step-trace needs --gate-so, the snapshot boot, --world-identities and one to four 16-digit saved IDs')
        if not 1 <= args.step_trace_ticks <= 1000000:
            p.error('--step-trace-ticks: 1..600 (ticks 1..N), or N up to 1000000 for the 60 ticks ending at N')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_step_trace = {' + ', '.join(f"'{i}'" for i in ids) + '}\n')
            config.write(f'X4LAN_CONFIG.native_gate_step_trace_ticks = {args.step_trace_ticks}\n')
            if args.step_chain:
                config.write('X4LAN_CONFIG.native_gate_step_chain = true\n')
    elif args.step_chain:
        p.error('--step-chain needs --step-trace')
    if args.fp_redirect_watch and not args.fp_redirect:
        p.error('--fp-redirect-watch needs --fp-redirect')
    if args.fp_redirect_solver and not args.fp_redirect:
        p.error('--fp-redirect-solver needs --fp-redirect')
    if args.fp_redirect_drones and not args.fp_redirect:
        p.error('--fp-redirect-drones needs --fp-redirect')
    if args.fp_redirect:
        ids = [i.lower() for i in args.fp_redirect_watch or []]
        if len(ids) > 4 or any(len(i) != 16 or any(c not in '0123456789abcdef' for c in i) for i in ids) or (ids and not args.world_identities):
            p.error('--fp-redirect-watch: up to four 16-digit saved IDs, with --world-identities')
        if not 1 <= args.fp_redirect_ticks <= 600:
            p.error('--fp-redirect-ticks: 1..600')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_fp_redirect = '{args.fp_redirect}'\n")
            if ids:
                config.write('X4LAN_CONFIG.native_gate_fp_redirect_watch = {' + ', '.join(f"'{i}'" for i in ids) + '}\n')
            config.write(f'X4LAN_CONFIG.native_gate_fp_redirect_ticks = {args.fp_redirect_ticks}\n')
            if args.fp_redirect_solver:
                config.write(f"X4LAN_CONFIG.native_gate_fp_redirect_solver = '{args.fp_redirect_solver}'\n")
            if args.fp_redirect_drones:
                config.write(f"X4LAN_CONFIG.native_gate_fp_redirect_drones = '{args.fp_redirect_drones}'\n")
    if args.tick_hz is not None:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_tick_hz = {args.tick_hz}'+chr(10))
    if args.worker_layout is not None:
        if not args.serial_pathing:
            p.error('--worker-layout needs --serial-pathing (the layout is applied in the pathing release)')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_worker_layout = {args.worker_layout}'+chr(10))
    if args.coverage or args.coverage_list or args.coverage_from is not None:
        # Both gates: the list is Linux virtual addresses for --gate-so, X4.exe image RVAs for --gate-dll.
        if not (args.gate_so or args.gate_dll) or not args.coverage or not args.coverage_list or not 1 <= args.coverage <= 6000 \
                or not args.coverage_list.is_file():
            p.error('--coverage needs --gate-so or --gate-dll, 1..6000 ticks and an existing --coverage-list')
        if args.coverage_from is not None and not 1 <= args.coverage_from <= args.coverage:
            p.error('--coverage-from needs 1..--coverage')
        (args.out / 'native').mkdir(parents=True, exist_ok=True)
        shutil.copyfile(args.coverage_list, args.out / 'native' / 'coverage.txt')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_coverage = {args.coverage}\n')
            if args.coverage_from is not None:
                config.write(f'X4LAN_CONFIG.native_gate_coverage_from = {args.coverage_from}\n')
    if args.loadout_order_rows and not args.loadout_order:
        p.error('--loadout-order-rows needs --loadout-order')
    if args.loadout_order:
        rows = args.loadout_order_rows
        if not args.gate_so or not args.snapshot or (rows and not args.world_identities):
            p.error('--loadout-order needs --gate-so and the snapshot boot (its rows --world-identities)')
        if rows and not (1 <= rows[0] <= rows[1] and rows[1] - rows[0] <= 600):
            p.error('--loadout-order-rows: 1 <= FROM <= TO, at most 600 ticks')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_loadout_order = '{args.loadout_order}'\n")
            if rows:
                config.write(f'X4LAN_CONFIG.native_gate_loadout_order_rows = {{{rows[0]}, {rows[1]}}}\n')
    if args.runtime_id_callers:
        if not args.runtime_ids:
            p.error('--runtime-id-callers needs --runtime-ids')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_runtime_ids_callers = true\n')
    if args.runtime_id_removes:
        if not args.runtime_ids:
            p.error('--runtime-id-removes needs --runtime-ids')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_runtime_ids_removes = true\n')
    if args.world_controller_rows:
        first, last = args.world_controller_rows
        if not args.world_hash_watch or not 1 <= first <= last:
            p.error('--world-controller-rows FIRST LAST needs --world-hash-watch and 1 <= FIRST <= LAST')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_world_controller_rows = {{{first}, {last}}}\n')
    if args.runtime_ids_local:
        if not args.runtime_ids or not args.created_identities:
            p.error('--runtime-ids-local needs --runtime-ids and --created-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_runtime_ids_local = true\n')
    if args.travel_determinism:
        with (args.out / 'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_travel_determinism = true\n')
    if args.travel_snapshot:
        if not args.gate_so or not args.snapshot or not args.serial_pathing or not args.path_determinism or not args.path_determinism & 2:
            p.error('--travel-snapshot needs --gate-so, the snapshot boot, --serial-pathing and path determinism bit 2')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_travel_snapshot = true\n')
    if args.gravidar_deadlines and not args.gravidar:
        p.error('--gravidar-deadlines needs --gravidar')
    if args.gravidar:
        if not args.gate_so or not args.snapshot or not args.world_identities or not args.serial_pathing:
            p.error('--gravidar needs --gate-so, the snapshot boot, --world-identities and --serial-pathing')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            for key in ('radar_serial', 'gravidar_key_all', 'gravidar_time_sync', 'ai_schedule', 'gravidar_load_pass', 'gravidar_sector_order'):
                config.write(f'X4LAN_CONFIG.native_gate_{key} = true\n')
            if args.gravidar_deadlines:
                config.write('X4LAN_CONFIG.native_gate_gravidar_deadlines = true\n')
            if args.gate_so and args.radar_rng:  # the fixture's radar units (linux/gate_gravidar.h)
                config.write('X4LAN_CONFIG.native_gate_radar_rng = true\n')
                if args.radar_initial_refresh:
                    config.write('X4LAN_CONFIG.native_gate_radar_initial_refresh = true\n')
    elif args.gate_so and (args.radar_rng or args.radar_initial_refresh):
        p.error('--radar-rng and --radar-initial-refresh need --gravidar on the Linux gate')
    event_row_ticks = 20000 if args.gate_so else 600
    if args.event_rows is not None and (not args.event_order or not 0 <= args.event_rows <= event_row_ticks):
        p.error(f'--event-rows needs --event-order and 0..{event_row_ticks} ticks')
    if args.event_order:
        if not args.snapshot or not args.world_identities:
            p.error('--event-order needs the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_event_order = true\n')
            if args.event_rows is not None:
                config.write(f'X4LAN_CONFIG.native_gate_event_rows = {args.event_rows}\n')
    if args.event_rng_rows_window and not args.event_rng:
        p.error('--event-rng-rows-window needs --event-rng')
    if args.event_rng:
        if not args.gate_so or not args.event_order or not args.snapshot or not args.world_identities:
            p.error('--event-rng needs --gate-so, --event-order, the snapshot boot and --world-identities')
        if args.event_rng_rows_window:
            first, last = args.event_rng_rows_window
            if first < 1 or last < first or last - first > 600:
                p.error('--event-rng-rows-window needs 1 <= FIRST <= LAST, at most 600 apart')
        with (args.out / 'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_event_rng = '{args.event_rng}'\n")
            if args.event_rng_rows_window:
                config.write(f'X4LAN_CONFIG.native_gate_event_rng_rows = {{{first},{last}}}\n')
    if args.md_resume_rng or args.boot_hold:
        if not args.snapshot:
            p.error('--md-resume-rng and --boot-hold need the snapshot boot')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            if args.md_resume_rng:
                config.write('X4LAN_CONFIG.native_gate_md_resume_rng = true\n')
            if args.boot_hold:
                config.write('X4LAN_CONFIG.native_gate_boot_hold = true\n')
    if args.ai_wait_rng:
        if not args.snapshot or not args.world_identities:
            p.error('--ai-wait-rng needs the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ai_wait_rng = true\n')
    if args.region_rng:
        if not args.snapshot or not args.world_identities:
            p.error('--region-rng needs the snapshot boot and --world-identities')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f"X4LAN_CONFIG.native_gate_region_rng = '{args.region_rng}'\n")
    if args.path_determinism:
        if not args.snapshot or (args.path_determinism & 1 and not args.serial_pathing):
            p.error('--path-determinism needs the snapshot boot, and mask bit 1 needs --serial-pathing')
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write(f'X4LAN_CONFIG.native_gate_path_determinism = {args.path_determinism}\n')
    if args.seed_rng:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_seed_rng = true\n')
    if args.interrupt_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_interrupt_diag = true\n')
            config.write('X4LAN_CONFIG.native_gate_interrupt_steps = true\n')
            config.write('X4LAN_CONFIG.native_gate_nested_actions = true\n')
            config.write('X4LAN_CONFIG.native_gate_npc_lifecycle = true\n')
            if args.interrupt_rng:config.write('X4LAN_CONFIG.native_gate_interrupt_rng = true\n')
            if args.npc_rng:config.write('X4LAN_CONFIG.native_gate_npc_rng = true\n')
            if args.npc_deadline:config.write('X4LAN_CONFIG.native_gate_npc_deadline = true\n')
            if args.npc_diag:
                config.write('X4LAN_CONFIG.native_gate_npc_diag = true\n')
                config.write('X4LAN_CONFIG.native_gate_npc_finish = true\n')
                config.write('X4LAN_CONFIG.native_gate_npc_trigger = true\n')
                config.write('X4LAN_CONFIG.native_gate_npc_provenance = true\n')
                config.write('X4LAN_CONFIG.native_gate_npc_provenance_origin = true\n')
                if args.npc_pilot:config.write('X4LAN_CONFIG.native_gate_npc_pilot = 620203\nX4LAN_CONFIG.native_gate_npc_pilot_origin = true\n')
    if args.world_identities:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_world_identities = true\n')
            if args.world_hash_stride is not None:
                config.write(f'X4LAN_CONFIG.native_gate_world_hash_stride = {args.world_hash_stride}\n')
                config.write(f'X4LAN_CONFIG.native_gate_world_hash_schema = {args.world_hash_schema!r}\n')
                config.write('X4LAN_CONFIG.native_gate_world_timing_fields = true\n')
                if args.world_hash_shields:
                    config.write("X4LAN_CONFIG.native_gate_world_hash_shields = 'canonical'\n")
            if args.world_hash_watch:config.write('X4LAN_CONFIG.native_gate_world_hash_watch = {'+','.join(repr(s) for s in args.world_hash_watch)+'}\n')
            if args.world_health_ticks:config.write('X4LAN_CONFIG.native_gate_world_health_ticks = {%d,%d}\n' % tuple(args.world_health_ticks))
            if args.fp_attack_capture:config.write('X4LAN_CONFIG.native_gate_fp_attack_capture = {%d,%d}\n' % tuple(args.fp_attack_capture))
            if args.fp_attack_watch:config.write('X4LAN_CONFIG.native_gate_fp_attack_watch = {'+','.join(repr(s) for s in args.fp_attack_watch)+'}\n')
    if args.registry_md_trace:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_registry_md_trace = true\n')
            config.write('X4LAN_CONFIG.native_gate_registry_origin_schema = 1\n')
            config.write('X4LAN_CONFIG.native_gate_registry_origin_identity_schema = 1\n')
    if args.damage_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_damage_diag = true\n')
    if args.contact_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_contact_diag = true\n')
            if not args.gate_so:   # the Linux gate has the CONTACT rows only, not the order or properties traces
                config.write('X4LAN_CONFIG.native_gate_contact_order = true\n')
                config.write('X4LAN_CONFIG.native_gate_contact_properties = true\n')
    if args.docking_shape_rng:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_docking_shape_rng = true\n')
            config.write('X4LAN_CONFIG.native_gate_docking_extra_shapes = true\n')
            if args.docking_shape_refresh:config.write('X4LAN_CONFIG.native_gate_docking_shape_refresh = true\n')
    if args.actor_diag or args.flight_diag or args.flight_rng or args.flight_full or args.ai_diag or args.ai_rng or agent or ship or weapon or nav or shape or death or attention or args.mass_diag or args.params_init or args.params_diag or args.strict_state or args.velocity_diag or args.body_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_actor_diag = true\n')
    if args.flight_diag or args.flight_rng or args.flight_full:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_flight_diag = true\n')
            if args.flight_rng:
                config.write('X4LAN_CONFIG.native_gate_flight_rng = true\n')
            if args.flight_full:
                config.write('X4LAN_CONFIG.native_gate_flight_full = true\n')
            if args.avoidance_refresh:
                config.write('X4LAN_CONFIG.native_gate_avoidance_refresh = true\n')
            if args.steering_init:
                config.write('X4LAN_CONFIG.native_gate_steering_init = true\n')
                config.write('X4LAN_CONFIG.native_gate_steering_schema = 2\n')
    if args.ai_diag or args.ai_rng:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ai_diag = true\n')
            if args.radar_diag:
                config.write('X4LAN_CONFIG.native_gate_radar_diag = true\n')
            if args.radar_serial:
                config.write('X4LAN_CONFIG.native_gate_radar_serial = true\n')
                config.write('X4LAN_CONFIG.native_gate_radar_contacts = true\n')
            if args.radar_rng:
                config.write('X4LAN_CONFIG.native_gate_radar_rng = true\n')
            if args.radar_initial_refresh:
                config.write('X4LAN_CONFIG.native_gate_radar_initial_refresh = true\n')
            if args.ai_rng:
                config.write('X4LAN_CONFIG.native_gate_ai_rng = true\n')
    if args.spline_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_spline_diag = true\n')
            if args.spline_refresh:
                config.write('X4LAN_CONFIG.native_gate_spline_refresh = true\n')
            if args.spline_state:
                config.write('X4LAN_CONFIG.native_gate_spline_state = true\n')
            if args.spline_join:
                config.write('X4LAN_CONFIG.native_gate_spline_join = true\n')
    if agent:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_agent_diag = true\n')
            if args.agent_rng:
                config.write('X4LAN_CONFIG.native_gate_agent_rng = true\n')
            if args.agent_full:
                config.write('X4LAN_CONFIG.native_gate_agent_full = true\n')
    if ship:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_ship_diag = true\n')
            if args.ship_rng:
                config.write('X4LAN_CONFIG.native_gate_ship_rng = true\n')
    if args.params_init:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_params_init = true\n')
    if weapon:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_weapon_diag = true\n')
            if args.weapon_rng:
                config.write('X4LAN_CONFIG.native_gate_weapon_rng = true\n')
    if args.params_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_params_diag = true\n')
    if nav:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_nav_diag = true\n')
            if args.nav_rng:
                config.write('X4LAN_CONFIG.native_gate_nav_rng = true\n')
            if args.nav_initial_refresh:
                config.write('X4LAN_CONFIG.native_gate_nav_initial_refresh = true\n')
    if args.strict_state:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_strict_state = true\n')
            if args.shield_refresh:
                config.write('X4LAN_CONFIG.native_gate_shield_refresh = true\n')
            if args.strict_physics:
                config.write('X4LAN_CONFIG.native_gate_strict_physics = true\n')
    if attention:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_attention_diag = true\n')
            if args.attention_rng:
                config.write('X4LAN_CONFIG.native_gate_attention_rng = true\n')
            if args.attention_initial_refresh:
                config.write('X4LAN_CONFIG.native_gate_attention_initial_refresh = true\n')
    if args.mass_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_mass_diag = true\n')
    if death:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_death_diag = true\n')
            if args.death_rng:
                config.write('X4LAN_CONFIG.native_gate_death_rng = true\n')
    if bullet:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_bullet_diag = true\n')
            if args.bullet_rng:
                config.write('X4LAN_CONFIG.native_gate_bullet_rng = true\n')
    if args.velocity_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_velocity_diag = true\n')
    if args.body_diag:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_body_diag = true\n')
    if shape:
        with (args.out/'ui/config.lua.append').open('a', encoding='utf-8') as config:
            config.write('X4LAN_CONFIG.native_gate_shape_diag = true\n')
            if not args.gate_so:  # the lifetime rows are the Windows gate's (linux/gate_shape.h has the SHAPE rows only)
                config.write('X4LAN_CONFIG.native_gate_shape_lifetimes = true\n')
                config.write('X4LAN_CONFIG.native_gate_shape_lifetime_ids = true\n')
            if args.shape_rng:
                config.write('X4LAN_CONFIG.native_gate_shape_rng = true\n')
            if args.shape_initial_refresh:
                config.write('X4LAN_CONFIG.native_gate_shape_initial_refresh = true\n')
    if not args.no_manifest:
        manifest = {str(f.relative_to(args.out)): hashlib.sha256(f.read_bytes()).hexdigest()
                    for f in args.out.rglob('*') if f.is_file()}
        (args.out/'x4lane-manifest.json').write_text(json.dumps(manifest, indent=2)+'\n', encoding='utf-8')
    return 0


if __name__ == '__main__':
    sys.exit(main())
