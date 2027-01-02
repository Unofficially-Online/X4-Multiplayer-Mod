"""Every PC of a game plays with the HOST's simulation switches.

The X4MP_ environment switches turn parts of the mod on and off, one PC at a time. A part that decides anything in the
simulation must be the same on every PC: one player who turned it off alone would leave the others at the first step it
decides, and that looks like a fault of the build. So the host's values go to every player, and a player's own different
value loses.

This module is the ONE place that says which names belong to the simulation (SIMULATION, with the values each switch
allows) and which are a PC's own business (OWN: display, sound, logs, folders, numbers of helper threads, the launcher's
own steps, tests). A name in neither counts as simulation, and tests/test_host_switches.py fails until it is sorted.

The way of the list:
- the host: host_list() when its files for the joiners are made (netkit.upload_files: the recipe's 'switches'), so every
  new game, continued save and resync sends the list of that moment; the session record of a running game has it too
  (joinfiles.write_session, for x4ls join);
- a joiner: take() as soon as the checked recipe is there (netjoin.checked_session; of the same playtest kit, which
  fetches no recipe, the host's lobby answer: netlan.admit), before its X4 starts or loads. The
  launcher's own environment then holds the host's values, so a new X4 starts with them. The PC's own come back when it
  hosts or joins again (release());
- an X4 that runs already (the Multiplayer page's, a resync in place) kept the environment it was started with:
  config_lines() gives every config.lua (extension.config_text) the values, and the probe puts them into that process
  through the gate library (gate.host_switch, src/native/rust/engine/perf/stations.rs) before that library or its copy
  for this game reads one. A switch unset at the host is the build's own default there. Its row in X4's log:
  HOST_SWITCHES applied= changed=. X4's Lua itself has no function for it.

What a host sends is data: only names of SIMULATION, only values its pattern allows; the rest is dropped with one log
row. A host without a list (an older launcher) changes nothing here: this PC keeps its own values, and the log says so."""
import os
import re
import threading

PREFIX = 'X4MP_'
FLAG, TWO, THREE = '[01]', '[0-2]', '[0-3]'
PARTS = r'\d{1,3}|0[xX][0-9a-fA-F]{1,3}'
OWNER = r'(?:0x[0-9a-fA-F]{1,16}|\d{1,20}):[1-8]'   # <sector key>:<slot> (perf/sector_owner/plan.rs)
PLAYER = r'(?:\d{1,20}|0x[0-9a-fA-F]{1,16}):\d{1,9}:\d{1,9}'   # a player of a test: the sector's key, the first and the last step there

# The switches that can change a result of the simulation or its order (in doubt: here), and the values each allows.
SIMULATION = {
    **dict.fromkeys((
        'X4MP_AIM_PLACE', 'X4MP_TURNING', 'X4MP_DRIVE_TOLD', 'X4MP_SHIP_HIT_TOLD', 'X4MP_LEAK_TOLD', 'X4MP_PAIRS_END', 'X4MP_DOCK_PAIRS', 'X4MP_TOUCH_ORDER', 'X4MP_PLAIN_SPEED', 'X4MP_LATER_PLACE', 'X4MP_FREE_FRONTS', 'X4MP_CHAIR_BY_WAY', 'X4MP_GONE_SENT', 'X4MP_TOUCH_WORK', 'X4MP_PLAYED_WAITS', 'X4MP_ENDS_FREE', 'X4MP_SHOT_PLACE', 'X4MP_LOOK_TIMES', 'X4MP_PROBE_LATER', 'X4MP_DOCK_PAUSE', 'X4MP_EVENT_TIMES', 'X4MP_JOIN_NUMBERS', 'X4MP_JOIN_VISION', 'X4MP_DODGE_DEAD',
        'X4MP_BACKGROUND', 'X4MP_FAR_UPKEEP', 'X4MP_FAST_CHEAP_LINEAR', 'X4MP_FIGHT_MOVE_STATIONS',
        'X4MP_HIT_KEPT',
        'X4MP_HIT_BORDER',
        'X4MP_LOAD_TRAFFIC_ONCE', 'X4MP_LOOK_NUMBERS', 'X4MP_OCTREE_TEST_OLD', 'X4MP_OFFER_ORDER', 'X4MP_PROBE_SCANS',
        'X4MP_OWN_POSTS',
        'X4MP_OWN_SNAP_CREATE', 'X4MP_OWN_SNAP_REMOVE', 'X4MP_OWN_SNAP_SCOPE_CHECK', 'X4MP_OWN_SNAP_SCOPE_WALK',
        'X4MP_OWN_SNAP_WALK', 'X4MP_PIPE_FAR_THIRD', 'X4MP_PIPE_PATH', 'X4MP_RATE_120HZ', 'X4MP_RATE_60HZ',
        'X4MP_SCRIPT_PLACE', 'X4MP_SHIP_FITTINGS', 'X4MP_SHIP_HEALTH', 'X4MP_SHIP_HOLD', 'X4MP_LOOSE_SHIELDS', 'X4MP_SALVOS_OVER', 'X4MP_POLICE_GO_ON', 'X4MP_DRONES_HOME', 'X4MP_PICKUPS_TOLD', 'X4MP_PICKUP_PILOTS', 'X4MP_DRONE_PAIRS', 'X4MP_HOME_HEARS', 'X4MP_WRECKS_GO', 'X4MP_CELLS_LAID', 'X4MP_SLOT_PLACES', 'X4MP_SHIP_MOUNTS', 'X4MP_NEAR_PARTS', 'X4MP_NEAR_BARE', 'X4MP_POSE_BOXES', 'X4MP_SIZES_TOLD', 'X4MP_BROKEN_SINCE', 'X4MP_STILL_SPEED', 'X4MP_FRESH_LOOKS', 'X4MP_ANSWERED_ROCKS', 'X4MP_EARLY_WORD', 'X4MP_CREW_MODEL', 'X4MP_CREW_ORDERS', 'X4MP_STATION_GUNS_LAST', 'X4MP_NEAR_MOUNTS', 'X4MP_MOUNTS_HOME', 'X4MP_DECK_KINDS', 'X4MP_SOLO_ASYNC_PASSES', 'X4MP_TOW_STATE', 'X4MP_WAITS_FIRST',
        'X4MP_PICKUP_STATE', 'X4MP_PILOT_DOCKS',
        'X4MP_QUIET_ANIMS', 'X4MP_V3_CONTACTS', 'X4MP_V3_EVENTS_AHEAD',
        'X4MP_ANIM_CATCH_UP', 'X4MP_HIT_NAMES', 'X4MP_SHAKE_WORD', 'X4MP_NOISE_WORD', 'X4MP_TUNNEL_WORD', 'X4MP_MONEY_WORD', 'X4MP_FLARE_WORD', 'X4MP_MINDS_TOLD', 'X4MP_KILLS_ONCE', 'X4MP_MINDS_LATER', 'X4MP_TALK_WAITS', 'X4MP_REQUEST_LIVES', 'X4MP_SCOPE_ORDERS', 'X4MP_LOST_WRECK', 'X4MP_PERSON_SIZE', 'X4MP_RAY_TIES', 'X4MP_SCENE_SYNC', 'X4MP_SIGN_ORDER', 'X4MP_ZONE_HOLDS', 'X4MP_TRAFFIC_TELLS', 'X4MP_NUMBER_TURN',
        'X4MP_LINUX_GRAVIDAR_SCANNED', 'X4MP_LINUX_PATH_DET_ID_CACHE', 'X4MP_LINUX_PATH_PARALLEL', 'X4MP_LINUX_PATH_PASS',
        'X4MP_LINUX_PATH_STAMP', 'X4MP_LINUX_RADAR_WALK', 'X4MP_LINUX_RADAR_WARM', 'X4MP_LINUX_SCOPE_FAST'), FLAG),
    **dict.fromkeys((
        'X4MP_BANK_PAR', 'X4MP_BATTLE_AVOID', 'X4MP_BUBBLE_REMERGE', 'X4MP_CADENCE_120', 'X4MP_COURSE_STAYS', 'X4MP_COW_SAVE', 'X4MP_DIRTY_PAGES', 'X4MP_HIT_THROUGH', 'X4MP_ID_STEP',
        'X4MP_LEFT_LEADER', 'X4MP_LOAD_FAST', 'X4MP_MERKLE_RESYNC', 'X4MP_MOTION_INDEX', 'X4MP_OBSERVE_SPEED', 'X4MP_OOS_SHARD',
        'X4MP_OOS_STRIDE', 'X4MP_OWN_ECONOMY',
        'X4MP_OWN_EVENTS_BUS', 'X4MP_OWN_PATH', 'X4MP_OWN_PHYS_SCENES', 'X4MP_OWN_TRIM', 'X4MP_OWN_VIEWCACHE',
        'X4MP_PLOT_TRAFFIC',
        'X4MP_OWN_WAKEWHEEL', 'X4MP_PART_LISTS', 'X4MP_PATH_COLLECT', 'X4MP_PATH_TIDY', 'X4MP_PILOT_PLACES', 'X4MP_PIPE_CHECKS', 'X4MP_PIPE_FAR', 'X4MP_PIPE_VIEW',
        'X4MP_LOOK_STEERED', 'X4MP_LOOK_WAYS', 'X4MP_LOAD_ZONES', 'X4MP_TURN_FLOWS_ON', 'X4MP_TRIGGERS_KEPT', 'X4MP_HOME_AHEAD', 'X4MP_LONE_ZONES_CLEAR', 'X4MP_CUTTERS_HOME', 'X4MP_DOCK_WRECKS', 'X4MP_ROPE_LIVE', 'X4MP_FLIES_AS_SAID', 'X4MP_FIELD_ZONE_NAMES', 'X4MP_SAME_HOLDERS', 'X4MP_SITE_SIGNS', 'X4MP_INSIDE_FLIES', 'X4MP_ROPE_TOLD', 'X4MP_DRONE_CRATES', 'X4MP_CRATE_HOLDS', 'X4MP_TOW_OLD', 'X4MP_ROCKS_BACK', 'X4MP_LAST_WORD', 'X4MP_CUBES', 'X4MP_REST_INSIDE', 'X4MP_EXPLORED', 'X4MP_ORDERS_READY', 'X4MP_GONE_IS_NOTHING', 'X4MP_REFIT_BACK', 'X4MP_DRONES_APART', 'X4MP_COMPANY_REMEMBERS', 'X4MP_ENGINES_TOLD', 'X4MP_AIM_TOLD', 'X4MP_WAY_AROUND', 'X4MP_WRECK_PLACE', 'X4MP_SIGN_NO_BODY', 'X4MP_ROUNDS', 'X4MP_LAY_LEFT', 'X4MP_DEAD_STAY', 'X4MP_PLAIN_STAMPS', 'X4MP_PM_FAST', 'X4MP_LIST_MISSILES', 'X4MP_NAMELESS_APART',
        'X4MP_PRES_CONTEXT', 'X4MP_PRES_HOOKS', 'X4MP_REGIONS_DUE', 'X4MP_REGION_DELTA', 'X4MP_RESILIENT_IDS',
        'X4MP_SAFE_POS', 'X4MP_QUICK_PLACE', 'X4MP_SCRIPT_BYPASS',
        'X4MP_SCRIPT_VM', 'X4MP_SEARCH_BYPASS', 'X4MP_SEARCH_INDEX', 'X4MP_SECTOR_SPEEDS',
        'X4MP_SIM_BYPASS', 'X4MP_SPECULATE',
        'X4MP_SPLIT_ATTENTION', 'X4MP_SPREAD_SKIP', 'X4MP_TRADE_SEARCH', 'X4MP_TRAFFIC_NOWAIT', 'X4MP_TRAFFIC_PAR',
        'X4MP_TRIG_CACHE',
        'X4MP_V3_CUTS', 'X4MP_V3_EVENTS', 'X4MP_V3_PROBE', 'X4MP_V4_RADAR', 'X4MP_WAKE_SPOT'), TWO),
    **dict.fromkeys(('X4MP_FIGHT_MOVE', 'X4MP_JOIN_GROUPS', 'X4MP_PIPE_COPY', 'X4MP_PIPE_EVENTS', 'X4MP_SIM_STORE',
                     'X4MP_UNDOCK_LAST', 'X4MP_PLACE_BOXES', 'X4MP_V3_SCRIPTS'), THREE),
    **dict.fromkeys(('X4MP_OWN_TRIM_PARTS', 'X4MP_PIPE_CHECKS_PARTS', 'X4MP_SCRIPT_CUTS_PARTS', 'X4MP_V3_CUTS_PARTS',
                     'X4MP_V3_PROBE_PARTS'), PARTS),
    'X4MP_AI_BUDGET': r'[0-2]|\d{2,4}',
    'X4MP_CHECK_STRIDE': r'(?:alt|verify)?\d{1,2}',
    'X4MP_CPU_WEIGHTS': r'[0-9D:;,. ]{1,64}',
    'X4MP_FIGHT_GUNS': r'\d{1,3}',
    'X4MP_GUNS_NOTICE_ALL': FLAG,
    'X4MP_PATH_EARLY': '0|[1-3](?:/[1-3]){0,7}',   # 1, 2 and 3 are one simulation, by client in a test; 0 is another
    'X4MP_TRAFFIC_EARLY': '0|[12](?:/[12]){0,7}',   # as X4MP_PATH_EARLY
    'X4MP_ROUTES_BESIDE': '0|[12](?:/[12]){0,7}',   # the same: routes worked out beside the menus, every PC of a game alike
    'X4MP_PICTURE_STILL': r'[02](?:t\d{1,2})?',   # t and milliseconds: a test's longer picture
    'X4MP_PIN_STRIDE': r'(?:alt)?\d{1,2}',
    'X4MP_PIPE_FAR_PARTS': '[1-7]t?',
    'X4MP_SHOOT_ROCKS': r'\d{1,7}',   # a test's: from this step on places a miner shoots at are shot
    'X4MP_PASSAGES': FLAG,   # a test's: the log has a row for each warp of the game, with who found it
    'X4MP_SECTOR_OWNER': rf'0|(?:all|far|near|{OWNER}(?:,{OWNER}){{0,159}})(?:@\d{{1,9}})?',
    'X4MP_SECTOR_TRAVEL': rf'{PLAYER}(?:,{PLAYER}){{0,3}}',
    'X4MP_SECTOR_AIMS': FLAG,
    'X4MP_SECTOR_ASIDE': FLAG,
    'X4MP_SECTOR_BACK': r'[012]',
    'X4MP_SECTOR_BESIDE': FLAG,
    'X4MP_ENGINES_OF_ALL': FLAG,
    'X4MP_ZONES_AWAITED': FLAG,
    'X4MP_HEARD_ORDER': FLAG,
    'X4MP_GIVES_ORDER': FLAG,
    'X4MP_ON_A_WAY': FLAG,
    'X4MP_DOCK_TURNS': FLAG,
    'X4MP_TUNNEL_ENDS': FLAG,
    'X4MP_ZONE_ANEW': FLAG,
    'X4MP_GATE_WAITS': FLAG,
    'X4MP_HANDED_NEAR': FLAG,
    'X4MP_SECTOR_CHECK_EACH': r'\d{1,4}',
    'X4MP_SECTOR_FAR_TURNS': r'[0-3]',
    'X4MP_SECTOR_CLICKS': FLAG,
    'X4MP_SECTOR_FIRST_MS': r'\d{1,4}',
    'X4MP_SECTOR_FLIES': '[012]',
    'X4MP_SECTOR_FLOW': r'\d{1,3}',
    'X4MP_SECTOR_FLOWN': FLAG,
    'X4MP_SECTOR_GO_ON': FLAG,   # a test's: a shared number too many on one PC costs its own step only
    'X4MP_LEAST_HULL': '[023]',   # the least hull we give a player's ship is none for X4's fighters (3, for tests: nor is any other's)
    'X4MP_SECTOR_HELPERS': '[0-3]',
    'X4MP_SECTOR_HOLD_S': r'\d{1,2}',
    'X4MP_SECTOR_HURRY_MS': r'\d{1,3}',
    'X4MP_SECTOR_LACKS': FLAG,
    'X4MP_SECTOR_WAIT': '[012]',
    'X4MP_SPEED_PACK': FLAG,   # the launcher's own: 0 takes the whole speed pack back (PACK_OFF, PACK_OWN)
    # No part of the simulation, but the host says it for every PC of its game: 0 while the crash of 25 December could come back
    # there, then nobody has to install anew.
    'X4MP_HUD_ON_FOOT': FLAG,   # X4's menus beside the picture for a player on foot, too
    'X4MP_PLACES_KEPT': '[012](?:/[012]){0,7}',   # the same places either way (path_transforms/places_kept)
    'X4MP_SECTOR_LEAN': r'[1-8]:\d{1,2}',   # a test's: this player gets fewer of the sectors nobody is near
    'X4MP_POSTS_BEGIN': FLAG,   # 0, the red game: whoever holds a post and has lost their script lies idle for good
    'X4MP_TEST_IDLE': FLAG,   # 1, a test's: every other person at a post loses the script before the repair looks
    'X4MP_SLOW_LINES': FLAG,   # 0, the red game: who has a slow line gets as many of the sectors nobody is near as anybody
    'X4MP_SECTOR_LESS': r'\d{1,3}c?',
    'X4MP_SECTOR_LEVELS': FLAG,
    'X4MP_SECTOR_ORE': FLAG,
    'X4MP_BROKEN_ORE': FLAG,
    'X4MP_PIECE_CODES': FLAG,   # 0: the pieces of sectors go without short codes for frequent bytes (one world either way)
    'X4MP_PIECE_ENDS': FLAG,
    'X4MP_FAR_PEOPLE': FLAG,
    'X4MP_CHAIR_HELD': FLAG,
    'X4MP_SECTOR_TARGETS': FLAG,
    'X4MP_SECTOR_HIT_HERE': FLAG,
    'X4MP_SECTOR_STOOD_LAUNCH': FLAG,
    'X4MP_SECTOR_HOW_HARD': FLAG,
    'X4MP_SECTOR_LONE': FLAG,
    'X4MP_SECTOR_LOOSE': FLAG,
    'X4MP_SECTOR_LOST': r'\d{1,4}',
    'X4MP_SECTOR_LOT': r'\d{1,4}',
    'X4MP_SECTOR_MEND': '[012]',
    'X4MP_SECTOR_NO_NOTES': FLAG,
    'X4MP_SECTOR_PARTS': r'\d{1,4}',
    'X4MP_SECTOR_PAUSED': '[012]',
    'X4MP_SECTOR_PLACES': FLAG,
    'X4MP_SECTOR_PUBLISHED': FLAG,
    'X4MP_SECTOR_QUICK': '[0-2]',
    'X4MP_SECTOR_ROOM': r'\d{1,3}',
    'X4MP_SECTOR_SCANS': FLAG,
    'X4MP_PLANS_ENDED': FLAG,    # 0, the red game: the floor plan of a thing that has ended makes everybody's wait
    'X4MP_PLANS_OPENED': FLAG,   # 0, the red game: a walking plan that stands aside as its sector opens is thrown away
    'X4MP_LANE_FIRST': FLAG,   # 0, the red game: the piece a PC's sectors wait for goes again later each time, like all others
    'X4MP_LANE_UNREAD': FLAG,   # 0, the red game: a sector's piece that came may be thrown out of a full store before its name came
    'X4MP_PLANS_REOPENED': FLAG, # 0, the red game: everybody's floors in a sector that had an owner do not wait for each other's
    'X4MP_SECTOR_SEATED': FLAG,
    'X4MP_SECTOR_SHOTS': FLAG,
    'X4MP_SECTOR_STRAYS': FLAG,   # 0, the red game: a piece without a region stays in the lists it is in on each PC
    'X4MP_VIEWS_APART': FLAG,   # 0, the red game: as one player's view begins or ceases to count, some PCs work the surroundings of the others out anew
    'X4MP_WAYS_BESIDE': FLAG,   # 0, the red game: beside somebody who goes on by one PC's word each PC's own floor says who finds a way
    'X4MP_HEARD_WIDE': FLAG,   # 0, the red game: a word very many scripts hear stops all others of that PC until its sector's turn
    'X4MP_MAPS_EVEN': FLAG,   # 0, the red game: a station all PCs look at gets a number only where its parts are found to be others
    'X4MP_DOORS_AHEAD': FLAG,   # 0, the red game: a door opens for a walker when X4 sees them at it, and they stand before it while it does
    'X4MP_DOORS_FREE': FLAG,   # 0, the red game: where player 1 is not aboard, a door's halves stand in the others' way up to half a second longer
    'X4MP_MENU_ONE': FLAG,   # 0, the red game: whether a menu leaves a player's hands on the controls each PC asks its own copy
    'X4MP_SECTOR_SOON': FLAG,
    'X4MP_SECTOR_STEERS': FLAG,
    'X4MP_SECTOR_TOLD': FLAG,
    'X4MP_SECTOR_WAITS': FLAG,
    'X4MP_SECTOR_WHEEL': FLAG,
    'X4MP_WHEEL_SHIPS': FLAG,
    'X4MP_PILOT_WAYS': FLAG,
    'X4MP_V3_REGISTER': '[0-2](?:/[0-2]){0,7}',   # one value, or one for each client
    'X4MP_WORDS': r'\d{1,4}',   # a test's: every so many steps the log has what each word of the scripts is answered
    'X4MP_V3_CARRY': '[0-2](?:/[0-2]){0,7}',   # the same for the steps in which a ship came or went (needs X4MP_V3_REGISTER)
    'X4MP_SCRIPT_CUTS': '[0-2](?:/[0-2]){0,7}',   # our own work around every script, done with less: the same answers, so each client may have its own
    'X4MP_SHAPE_DUE': '[0-2](?:/[0-2]){0,7}',   # a body's shape is looked at when its time has come: exact, so each client may have its own
    'X4MP_LANE_WAYS': '[0-2](?:/[0-2]){0,7}',   # what the job that lays a station's small traffic has found out once: exact, so each client may have its own
    'X4MP_WAY_POOLS': '[01](?:/[01]){0,7}',   # its search for a way links fewer nodes before it begins (needs X4MP_LANE_WAYS=2): exact, the same
    'X4MP_CLEAR_LINE': '[01](?:/[01]){0,7}',   # an octree's empty cell is not measured against the line (needs X4MP_LANE_WAYS): exact, the same
    'X4MP_DEAD_OBJECTS': '[0-9]',   # n: whoever is dead is nobody to a script n steps later, on every PC alike; 1: counted only
    'X4MP_DEAD_HELD': r'\d{1,4}(?:/\d{1,4}){0,7}',   # a test's: for how many steps each client holds the dead itself
    # the launcher's own three: the step rate and the sector loading a PC plans its input window and its relay with
    'X4LS_RATE_60HZ': FLAG,
    'X4LS_RATE_START_HZ': r'\d{2,3}',
    'X4LS_SPLIT_ATTENTION': '[0-2]|true|false|yes|no|on|off',
}

# What every game plays with when its host set nothing else: a part whose own default in the library is less. The host's
# list, its record and config.lua's line have it, so every X4 of the game gets it, the host's too. A row taken out here
# turns its part off without another library; one more row does so for a part the library has on ('X4MP_FIGHT_GUNS': '6'
# for the guns at rest).
DEFAULTS = {
    'X4MP_PILOT_PLACES': '2',   # each player's ship is where its own pilot's PC says (only with sector loading on)
    'X4MP_PILOT_DOCKS': '1',    # and in the dock its pilot's PC says
    'X4MP_V3_REGISTER': '2',    # a far ship is touched only when it is due
    'X4MP_V3_SCRIPTS': '2',     # AI scripts beside the pathing pass,
    'X4MP_V4_RADAR': '2',       # and beside the radar's search, with shared sectors too (0.7 ms a step)
    # (no row for X4MP_V3_CARRY: with shared sectors it let ships sleep on that had to wake, 1 Jan 2027, v3c_wrong)
    'X4MP_OWN_TRIM': '2',       # five small cuts in our own code:
    'X4MP_OWN_TRIM_PARTS': '61', # all but the attention walks (part 2), which gave other answers than X4 in a comparing game
    'X4MP_FIGHT_GUNS': '70',    # guns and bullets on every core (6), and guns with nothing to do left out (64): the library's own value too
    'X4MP_FIGHT_MOVE': '2',     # ships move on every core ('0': on one, as in X4)
    'X4MP_FIGHT_MOVE_STATIONS': '1', # stations of a fight's sector move on the helpers too
    'X4MP_REGIONS_DUE': '2',    # a region of space moves only in a step in which something of it is due
    'X4MP_V3_CUTS': '2',        # two hooks that cost more than they save stay out, a region moves without two walks for
    'X4MP_V3_PROBE': '2',       # nothing; two calls of our own probe made cheaper
    'X4MP_V3_CUTS_PARTS': '15', # all four parts: in a player's log the rows of a status step are made and written on the 58 steps
                                # behind it too ('11': in that one step, a jolt of some 10 ms in every 240)
    'X4MP_SHAPE_DUE': '2',      # a body's shape is looked at only when its time has come (exact)
    'X4MP_PATH_TIDY': '2',      # the two ends of a path search come out of X4's map at once, not by a walk over it (exact)
    'X4MP_LANE_WAYS': '2',      # a station's small traffic is laid without looking for the same way twice (exact)
    'X4MP_WAY_POOLS': '1',      # and the search for a way links 96 nodes, not 1,000, before it begins (exact)
    'X4MP_CLEAR_LINE': '1',     # and an octree's empty cell is not measured against the line (exact)
    # The speed pack (the owner, 1 Jan 2027: every ms counts): each too small or too new to be shown alone, measured as one.
    'X4MP_SCRIPT_CUTS': '2',    # what our own code does around every script and gun, with less work (exact)
    'X4MP_PIPE_VIEW': '2',      # a zone's things are written into the picture's copy by helpers (the picture's own business)
    'X4MP_SECTOR_WAIT': '1',    # an owner reads a sector that stands still while the frame waits for the relay's word
    'X4MP_ROUTES_BESIDE': '2',  # ships' routes round stations are worked out beside the menus and the picture
    'X4MP_PLACES_KEPT': '2',    # whom a ship must give way to is worked out once in a pass (a fleet of 500; the same answer)
    # Two parts of the pack wait here for the games that show them. A host or a server that sets one sends it to every PC.
    'X4MP_HUD_ON_FOOT': '0',    # X4's menus beside the picture for a player on foot, too ('1': on)
    'X4MP_QUICK_PLACE': '0',    # a safe place nothing reaches is found without X4's list ('2': on, '1' compares)
    'X4MP_AI_BUDGET': '0',      # a script runs in the step it is due, however many are (160 put the rest 1 to 16 steps off)
    'X4MP_SECTOR_OWNER': 'near@600',  # a sector is worked out by one PC, the player's who is alone near it, and told (SHARING),
    'X4MP_OWN_SNAP_WALK': '1',  # by a walk over what is in it,
    'X4MP_OWN_SNAP_CREATE': '1', # with what was made there,
    'X4MP_SECTOR_PARTS': '128', # so many objects in a step
    # No turn is compared but the last one before a hand-over, which always is: the look reads a whole sector in one step on
    # two PCs, up to 0.17 seconds measured (a test sets 10, or leaves it out: the library then compares every turn).
    'X4MP_SECTOR_CHECK_EACH': '0',
    'X4MP_SECTOR_QUICK': '1',   # what a mission's condition waits for there is told at once, not at the next turn
    'X4MP_SECTOR_LACKS': '1',   # a PC says which things of a turn it does not have, and the owner tells these whole again: a
                                # played game has no other look that would find them
    'X4MP_SECTOR_LESS': '46',   # the owners' own work the shorter way, same answers: 0.6 and 0.5 ms a step less (kit 0507, 14)
    'X4MP_SECTOR_HELPERS': '3', # ships and guns of an owned sector on X4's helper threads: 1.8 ms a step less (kit 0510)
    'X4MP_HIT_NAMES': '0',      # a hit is told whole: its short name is a place in the list of touches that every PC counts
                                # for itself, and in an owned sector only the owner's PC sees all of them
}
# The speed pack's one switch (the owner's test, 1 Jan 2027: the same save with the pack and without, by the same library).
# X4MP_SPEED_PACK=0 on the host's PC: what every PC of the game played with before the pack, each PC's own parts (PACK_OWN)
# too. A part that somebody has set by itself keeps its value.
PACK = 'X4MP_SPEED_PACK'
PACK_OFF = {'X4MP_V4_RADAR': '0', 'X4MP_SCRIPT_CUTS': '0', 'X4MP_PIPE_VIEW': '0', 'X4MP_SECTOR_WAIT': '0', 'X4MP_ROUTES_BESIDE': '0',
            'X4MP_HUD_ON_FOOT': '0', 'X4MP_QUICK_PLACE': '0', 'X4MP_PLACES_KEPT': '0'}
PACK_OWN = {'X4MP_JOB_WAKE': '0', 'X4MP_CORE_ISOLATION': '2'}
# A default that another switch must stand beside: without that value it does not count (the library would refuse to start).
BESIDE = {'X4MP_V4_RADAR': ('X4MP_V3_SCRIPTS', '2')}
# The defaults of the sectors shared out between the PCs. They go with the page's Dynamic Sector Loading (loadingchoice.py):
# a host who switched it off shares none. X4MP_SECTOR_OWNER=0 on the host's PC does the same whatever the page says.
SHARING = frozenset(('X4MP_SECTOR_OWNER', 'X4MP_OWN_SNAP_WALK', 'X4MP_OWN_SNAP_CREATE', 'X4MP_SECTOR_PARTS',
                     'X4MP_SECTOR_CHECK_EACH', 'X4MP_SECTOR_QUICK', 'X4MP_SECTOR_LACKS', 'X4MP_SECTOR_LESS',
                     'X4MP_SECTOR_HELPERS', 'X4MP_HIT_NAMES', 'X4MP_SECTOR_WAIT', 'X4MP_V4_RADAR'))
# What a game whose sectors are not shared plays with instead of a row above; the others of SHARING have the library's own value there.
UNSHARED = {'X4MP_V4_RADAR': '2'}   # scripts run beside the radar's search as well (compared on two PCs over 38,000 steps)
LOADING = 'X4MP_SPLIT_ATTENTION'

# What a PC decides for itself: it changes no result, or it names something of that PC.
OWN = frozenset((
    'X4MP_DEAD_ROWS',   # a test's: a row names who died in each step
    'X4MP_DEAD_TIME',   # a test's: how long the look-ups of X4MP_DEAD_OBJECTS take
    # display and sound (which thread draws, how often a panel is made, frames between steps)
    'X4MP_CAM_CULL', 'X4MP_HEAP_SEARCH', 'X4MP_HOLO_HUD_STRIDE', 'X4MP_HOLO_MAP_STRIDE', 'X4MP_OWN_UI', 'X4MP_PARTICLES_BESIDE', 'X4MP_PARTICLES_EARLY', 'X4MP_PICTURE', 'X4MP_PICTURE_OLD_FIRST', 'X4MP_PICTURE_RING',
    'X4MP_PICTURE_WINDOW', 'X4MP_PICTURE_WINDOW_HOLD', 'X4MP_PICTURE_WITH_FRAMES', 'X4MP_PIPE_ANIM', 'X4MP_PIPE_HUD', 'X4MP_FIRST_ROOMS',
    'X4MP_OWN_SHAKE', 'X4MP_SEAT_SHAKE', 'X4MP_SHAKE_BETWEEN', 'X4MP_SCAN_FAR', 'X4MP_GATE_SOUND',
    'X4MP_NAMES_KEPT', 'X4MP_TALK_MENUS',
    'X4MP_VISION_PICTURES',   # 0, the red game: a station only another company has found stands on this player's map without its name
    'X4MP_PIPE_HUD_SOUND', 'X4MP_PIPE_WAY', 'X4MP_PIPE_LINE_OUT', 'X4MP_PIPE_OUTLINE', 'X4MP_PIPE_SOUND', 'X4MP_PIPE_WALK', 'X4MP_PRESENT_PACE',
    'X4MP_RENDER_INTERVAL_MS', 'X4MP_UI_HALF', 'X4MP_UI_HANDOFF', 'X4MP_UI_RENDER_FAST', 'X4MP_UI_SCOPE', 'X4MP_HUD_HOLDER', 'X4MP_OWN_LOOK', 'X4MP_UI_THREAD',
    'X4MP_V3_FACTION_PICTURE', 'X4MP_V3_HUD', 'X4MP_V3_HUD_SET', 'X4MP_V4_MENU', 'X4MP_VIRTUAL_DESKTOP',
    'X4MP_VK_DISCARD', 'X4MP_HEADLESS_AUDIO_LOW',
    # X4's memory in pages of 2 MB (Linux): the same bytes at the same addresses, looked up faster
    'X4MP_BIG_PAGES', 'X4MP_BIG_PAGES_FILE', 'X4MP_BIG_PAGES_TEST',
    # cores and helper threads (a helper is always waited for)
    'X4MP_BACKGROUND_WORKERS', 'X4MP_CORE_ISOLATION', 'X4MP_FIGHT_GUNS_WORKERS', 'X4MP_FIGHT_MOVE_HELPERS', 'X4MP_GZ_THREADS',
    'X4MP_HELPER_POOL', 'X4MP_JOB_WAKE',
    'X4MP_LINUX_CACHE_PREFETCH', 'X4MP_LINUX_JOLT_YIELD', 'X4MP_LINUX_PARKED', 'X4MP_LINUX_PARKED_ANARK',
    'X4MP_SERVER_REST', 'X4MP_LINUX_PARKED_ANARK_SG', 'X4MP_LINUX_PARKED_MESH', 'X4MP_LINUX_PARKED_UI', 'X4MP_LINUX_PARKED_VIDEO',
    'X4MP_PATH_SLEEP',
    'X4MP_LINUX_PATH_HELPERS', 'X4MP_OCTREE_HELPERS', 'X4MP_PATH_HELPERS', 'X4MP_PIPE_HUD_CORES', 'X4MP_PIPE_WALK_HELPERS',
    'X4MP_PIPE_WALK_SHRINK', 'X4MP_AGENT',
    'X4MP_AGENT_CADENCE_MS', 'X4MP_AGENT_DISARM_FILE', 'X4MP_AGENT_LOG', 'X4MP_AGENT_SETTLE_MS', 'X4MP_SCHED',
    'X4MP_SCHED_MAX_CATCHUP', 'X4MP_SCHED_MAX_LAG_MS', 'X4MP_SCHED_MAX_RENDER_GAP_MS', 'X4MP_SCHED_STALL_MS',
    'X4MP_SCHED_WAIT_MS',
    # X4's memory in pages of 2 MB (Linux): the same bytes at the same addresses, looked up faster
    'X4MP_BIG_PAGES', 'X4MP_BIG_PAGES_FILE', 'X4MP_BIG_PAGES_LEAVE_MB', 'X4MP_BIG_PAGES_TEST',
    # what the native Linux X4 needs to get Windows' numbers: linuxplat sets it there, whatever the host runs
    'X4MP_CONTACT_BIAS', 'X4MP_EXACT_RECIPROCAL', 'X4MP_GATE_SO', 'X4MP_GRAVIDAR_OVERLAP', 'X4MP_PORTABLE_DECIMAL',
    'X4MP_SAMPLE_RECIP', 'X4MP_SPLINE_MEAN',
    # the same bits either way, only faster (portable_decimal.c, octree_store)
    'X4MP_DECIMAL_FAST', 'X4MP_OCTREE_STORE',
    # X4's list of octrees it has taken out is walked under its own lock (oos_stride/given_back.rs)
    'X4MP_GIVEN_BACK',
    # the same rocks and clouds either way (field_scan): places past a field's flat sides are skipped
    'X4MP_FIELD_ENDS',
    # the same numbers either way (perf/probe_helpers): job threads work a resource probe's scans out
    'X4MP_PROBE_HELPERS',
    # how this PC writes its own save (sector_owner/unbegun): nothing in the game that runs is changed by it
    'X4MP_SECTOR_BEGINS',
    # X4's own end, behind the last game (quit_shapes.rs)
    'X4MP_QUIT_SHAPES', 'X4MP_QUIT_SHAPES_TEST',
    # logs, measurements, comparisons (they only read), and delays a test puts into a helper
    'X4MP_JOIN_TRADE', 'X4MP_DODGE_TEST_HOLD',
    'X4MP_AB', 'X4MP_AB_OF', 'X4MP_BANK_VERIFY', 'X4MP_BOND_ASK', 'X4MP_MAP_LAYERS', 'X4MP_MAP_PROFILE', 'X4MP_MAP_PROFILE_FILE',
    'X4MP_FIGHT_GUNS_LOG', 'X4MP_FIRST_ANSWERS', 'X4MP_GRAVIDAR_SHADOW_VERIFY', 'X4MP_HIT_HOLD', 'X4MP_HIT_LOG',
    'X4MP_OCTREE_TEST_DELAY', 'X4MP_GIVEN_BACK_TEST', 'X4MP_FIGHT_MOVE_SOUND_TEST', 'X4MP_FIGHT_MOVE_BODY_TEST',
    'X4MP_SECTOR_SPEEDS_SOON', 'X4MP_SECTOR_SPEEDS_ROWS',
    'X4MP_TRAFFIC_SUM', 'X4MP_EVENT_TOUCH',
    'X4MP_JOIN_LOOK', 'X4MP_WROTE_OF', 'X4MP_SAVE_LANES', 'X4MP_STATION_SINCE',
    'X4MP_UPDATE_MARKS',   # what each full update of a ship's flight began with and left, as sums (memory alone)
    'X4MP_LOOK_RAYS',      # what the rays of a ship's look ahead met, in the lines of a parting (tests alone)
    'X4MP_WAYS_KEPT',      # what each way of a ship was worked out from, where sectors have owners (memory alone)
    'X4MP_OWN_PROBE', 'X4MP_PERF_LOG', 'X4MP_PICTURE_TRIPWIRE', 'X4MP_PIPE_COPY_FILE', 'X4MP_PIPE_EVENTS_ASSERT',
    'X4MP_PIPE_EVENTS_CLIENT', 'X4MP_PIPE_EVENTS_DRIVE', 'X4MP_PM_EXHAUSTIVE', 'X4MP_PM_STATS', 'X4MP_PORTABLE_MATH_LOG',
    'X4MP_PRES_CENSUS', 'X4MP_PRES_CENSUS_AT', 'X4MP_WORD_WATCH', 'X4MP_RID_WAVE_GEN', 'X4MP_BY_SECTOR', 'X4MP_SCRIPT_TIMES', 'X4MP_SECTOR_LEAKS', 'X4MP_SECTOR_SPENT', 'X4MP_SECTOR_UNDOCKS', 'X4MP_SECTOR_KEEPS_OUT', 'X4MP_SECTOR_WEIGH',
    'X4MP_SECTOR_WORDS', 'X4MP_SECTOR_WORDS_AT', 'X4MP_SECTOR_WORDS_LATER', 'X4MP_SECTOR_WORDS_OF', 'X4MP_SECTOR_WORDS_SPLIT', 'X4MP_WEBMAP_FILE', 'X4MP_SPIKE_FILE', 'X4MP_SPIKE_LOG',
    'X4MP_STEP_BREAKDOWN_FILE', 'X4MP_STEP_GAP', 'X4MP_TEST_FREE_GIB', 'X4MP_TEST_TURN_WAITS', 'X4MP_TEST_LONE_ZONE', 'X4MP_TEST_NAMELESS', 'X4MP_TEST_OLD_LOOK', 'X4MP_TEST_ANSWERS_GO', 'X4MP_TEST_SAYS_EARLY', 'X4MP_TEST_ROCKS_GO', 'X4MP_TEST_DRONE_CRATES', 'X4MP_TEST_MUTE_ROCKS', 'X4MP_TEST_CRYSTALS_GO', 'X4MP_TEST_ROCKS_AWAY', 'X4MP_TEST_NEAR_BARE', 'X4MP_TEST_PIECE_FORGETS', 'X4MP_TEST_LAYER_DIES', 'X4MP_LOOK_SHIPS', 'X4MP_TEST_JOIN_JITTER', 'X4MP_TEST_SCOPE', 'X4MP_TEST_START_AXIS', 'X4MP_TEST_UNDOCK_TORN', 'X4MP_TEST_WAYS_GAP', 'X4MP_TEST_STEERED_GAP', 'X4MP_TEST_LOAD_GAP', 'X4MP_TEST_ROAD_GAP', 'X4MP_TEST_VIEW_OVERLAP', 'X4MP_TEST_PICTURE_STAYS', 'X4MP_TOW_ASK', 'X4MP_LAYOUT_AGAIN', 'X4MP_TEST_LAYOUT_RACE', 'X4MP_TEST_SIGN_MEMORY', 'X4MP_UI_LOCKS', 'X4MP_TEST_STORE_TIE', 'X4MP_TEST_HIT_GAP',
    # what this PC's line carries up, in kbit/s: its own launcher measures it (linetest.py), and every PC is told (sector_owner/slow_lines)
    'X4MP_LINE_KBIT',
    # the player's place, and the launcher's own steps (files, network, reports, restarts, updates)
    'X4MP_SLOT', 'X4MP_ADMIT_BY_TOKEN', 'X4MP_ARM_CLOCK', 'X4MP_AUTO_OPEN', 'X4MP_AUTO_REPORTS', 'X4MP_AUTO_RESTART', 'X4MP_BASE_TEMPLATE',
    'X4MP_CONTINUE_APART', 'X4MP_CONTINUE_SIDECAR', 'X4MP_COPY_AUTOPILOT', 'X4MP_COPY_BESIDE_SCAN', 'X4MP_COPY_COUNTS', 'X4MP_COPY_FLIES', 'X4MP_COPY_NATIVE', 'X4MP_COPY_PLACE', 'X4MP_COPY_RUNS',
    'X4MP_DROPIN_DIRECT', 'X4MP_DROP_IN', 'X4MP_FILE_HELPER', 'X4MP_HOST_KEEP_OPEN', 'X4MP_HOST_KEEP_SESSIONS', 'X4MP_HOST_ONE_ORDER',
    'X4MP_HOST_PREPARE_LAST', 'X4MP_HOST_SAME_X4', 'X4MP_HOST_SAME_X4_KEEP', 'X4MP_HOTJOIN_RESYNC', 'X4MP_INPLACE',
    'X4MP_INPLACE_FREE_AFTER_MENU', 'X4MP_INPLACE_JOIN', 'X4MP_JOIN_RESYNC', 'X4MP_JOIN_SYNC_SAVE', 'X4MP_JOIN_WAY',
    'X4MP_LOBBY_FIRST',
    'X4MP_LOSS_COPIES', 'X4MP_LOST_DEVICE_RESTART', 'X4MP_MACHINE_INFO', 'X4MP_MASTER', 'X4MP_NET_FAST', 'X4MP_NO_DIRECT', 'X4MP_NO_TURN',
    # (PERMIT_PARTS and RATE_FINE are the relay's: it runs at the host and tells every PC the step rate it chose)
    'X4MP_PERMIT_PARTS', 'X4MP_RATE_FINE', 'X4MP_PREPARED_CHECK', 'X4MP_PREPARE_AHEAD', 'X4MP_PRE_UPLOAD', 'X4MP_PROGRESS', 'X4MP_PROGRESS_AGAIN',
    'X4MP_PROGRESS_FILE', 'X4MP_PROGRESS_KIND', 'X4MP_PROGRESS_STEP', 'X4MP_PROGRESS_T0', 'X4MP_PROGRESS_WAIT',
    'X4MP_PROGRESS_WINDOW', 'X4MP_RELAY_ONLY', 'X4MP_REPORT_AFTER_START', 'X4MP_REPORT_RATE', 'X4MP_RESYNC_NET', 'X4MP_RESYNC_ROWS',
    'X4MP_RESYNC_BY_ITSELF', 'X4MP_SAVE_PACK', 'X4MP_SCAN_FAST', 'X4MP_SCAN_SPANS', 'X4MP_SERVER_AWAKE', 'X4MP_SLOTS', 'X4MP_STARTS_ONCE',
    'X4MP_TURN_ENV', 'X4MP_UPDATE_CHECK', 'X4MP_VK_NULL_', 'X4MP_VLAN_ADDRESSES', 'X4MP_VLAN_PATH', 'X4MP_ZERO_RESTART',
))

# What every PC starts its own X4 with when its player set nothing: a PC's own business, so nobody sends it (config_lines).
OWN_DEFAULTS = {
    'X4MP_HEAP_SEARCH': '2',       # X4's search for free graphics memory, four places at a time (the same answer)
    'X4MP_HOLO_MAP_STRIDE': '0',   # the map is drawn as often as X4 draws it (the library's own value leaves pictures out)
    # (no row for X4MP_JOB_WAKE, one wake for one of X4's jobs: the library has it on under Wine and Proton alone; '0' off)
    'X4MP_NAMES_KEPT': '2',        # a material X4 has found by its name once is not searched for again (the open map; exact)
    'X4MP_PARTICLES_BESIDE': '2',  # one of X4's job threads moves the particles beside the menus and the sound
    'X4MP_V4_MENU': '2',           # an open menu's parts that stand still are not walked through in every picture
    # Every picture is drawn in one place, as up to 0.29.0.2. The library's own values draw one step in 25 to 32 early, on a
    # helper, where the player's own ship is not at its shown place; measured, that earns no time.
    'X4MP_PICTURE': '0', 'X4MP_PICTURE_WINDOW': '0',
    # X4's menus and HUD move on a helper beside the walk of the player's camera (4: 2 to 5 ms of a step), on foot too if
    # X4MP_HUD_ON_FOOT is 1: if not, on X4's own thread behind our own step there. 1 is that way all the time; 0 would
    # also put our step back inside X4's menus' move, where no release since 0.29.1 has had it.
    'X4MP_PIPE_HUD': '4',
    # An autosave is written by several threads: everybody stands still a third to half as long. The text of the save is
    # X4's to the byte, only its packing differs; '-' is X4's own way.
    'X4MP_SAVE_LANES': 'sorq',
}

NO_LIST = ('switches: no list from the host (an older launcher, or it could not be read): this PC keeps its own; if a part is '
           'switched off on one PC only, the games part')
BY_HAND = ('switches: x4ls join --arm-at gets no list from the host: this PC keeps its own, they must be the ones the host '
           'has')

_lock = threading.RLock()
_own = {}          # this PC's own values of what take() changed: {name: value, or None when it was not set}
_gone = set()      # unsorted names host_list() or take() took out: an X4 that runs already may still have them
_listed = False    # the game joined now came with a list


def unsorted(environ=None):
    """The X4MP_ names in the environment that are in neither list: they count as simulation."""
    env = os.environ if environ is None else environ
    return sorted(name for name in env if name.startswith(PREFIX) and name not in SIMULATION and name not in OWN)


def allowed(name, value):
    """Whether `value` is one that the simulation switch `name` allows."""
    return name in SIMULATION and isinstance(value, str) and re.fullmatch(SIMULATION[name], value) is not None


def _set(env, name):
    """A switch's value, None when it is unset or empty."""
    return (env.get(name) or '').strip() or None


def _split(env):
    """(the simulation switches set here with an allowed value, and DEFAULTS for the rest unless a host's list says what
    is set; the names set to anything else)."""
    here = {name: _set(env, name) for name in SIMULATION}
    good = {name: value for name, value in here.items() if value is not None and allowed(name, value)}
    bad = sorted(name for name, value in here.items() if value is not None and name not in good)
    if _listed:
        return good, bad
    every = {**DEFAULTS, **(PACK_OFF if good.get(PACK) == '0' else {}), **good}
    shares = good.get('X4MP_SECTOR_OWNER', '0' if every.get(LOADING) in ('0', '1') else '') != '0'
    if not shares:
        every = {**every, **UNSHARED, **good}
    alone = {name for name, (other, value) in BESIDE.items() if name not in good and every.get(other) != value}
    if not shares:
        alone |= SHARING - set(good) - set(UNSHARED)
    return {name: value for name, value in every.items() if name not in alone}, bad


def values(environ=None):
    """{name: value} of the simulation switches this PC's games run with now."""
    return _split(os.environ if environ is None else environ)[0]


def _words(switches):
    return ', '.join(f'{name}={value}' for name, value in sorted(switches.items())) or 'none set'


def release(environ=None):
    """This PC's own values back (it hosts or joins another game)."""
    global _listed
    env = os.environ if environ is None else environ
    with _lock:
        for name, value in _own.items():
            if value is None:
                env.pop(name, None)
            else:
                env[name] = value
        _own.clear()
        _listed = False


def own(name, environ=None):
    """This PC's own value of a switch ('' when unset), also while a joined host's stands in the environment."""
    env = os.environ if environ is None else environ
    with _lock:
        return ((_own[name] if name in _own else env.get(name)) or '').strip()


def listed():
    """Whether the game this PC joined last came with a list."""
    return _listed


def look(log, environ=None):
    """x4ls play: one row per kind of switch the players of this game would not get. Changes nothing."""
    env = os.environ if environ is None else environ
    _, bad = _split(env)
    if bad:
        log(f'switches: not a value of the switch, taken as unset: {", ".join(bad)}')
    names = unsorted(env)
    if names:
        log(f'switches: sorted nowhere (hostswitches.py), no joiner gets them: {", ".join(names)}')


def host_list(log=None, environ=None):
    """The host's list for its joiners: every simulation switch set on this PC. A value the switch does not allow and a
    name nobody sorted could not be told to the others, so nobody plays with them, this PC neither."""
    env = os.environ if environ is None else environ
    say = log or (lambda text: None)
    with _lock:
        release(env)
        good, bad = _split(env)
        names = unsorted(env)
        look(say, env)
        for name in (*bad, *names):
            env.pop(name, None)
        _gone.update(names)
        say(f'switches: every PC of this game plays with this PC\'s: {_words(good)}')
        return good


def take(data, log=None, environ=None):
    """A joiner takes the host's list (the recipe's 'switches'; None: no list came). Returns the names whose own
    value lost."""
    global _listed
    env = os.environ if environ is None else environ
    say = log or (lambda text: None)
    with _lock:
        release(env)
        if data is None:
            say(NO_LIST)
            return []
        if not isinstance(data, dict):
            say('switches: what the host sent is no list: this PC keeps its own')
            return []
        good = {name: value for name, value in data.items() if allowed(name, value)}
        dropped = [str(name) for name in data if name not in good]
        if dropped:   # its name only, cut and quoted: it is another PC's text
            say(f'switches: not taken from the host (no such switch, or not a value of it): '
                f'{", ".join(repr(name[:40]) for name in dropped[:8])}' + (f' and {len(dropped) - 8} more' if len(dropped) > 8 else ''))
        lost = []
        names = unsorted(env)
        for name in sorted({*SIMULATION, *names}):
            mine, theirs = _set(env, name), good.get(name)
            if mine == theirs:
                continue
            _own[name] = env.get(name)
            if theirs is None:
                env.pop(name, None)
            else:
                env[name] = theirs
            if mine or theirs not in (DEFAULTS.get(name), UNSHARED.get(name)):   # what this PC would have played with as a host is no loss
                lost.append(f'{name} (here {mine or "unset"}, host {theirs or "unset"})')
        _gone.update(names)
        _listed = True
        say(f'switches: this game plays with the host\'s: {_words(good)}'
            + (f'. This PC\'s own lose: {", ".join(lost)}' if lost else '. This PC\'s own are the same'))
        return [text.split(' ', 1)[0] for text in lost]


def share_none(environ=None):
    """The game about to start runs over a relay too old to carry the sectors' pieces (netplay.sectors_as_the_relay_can):
    every PC of it plays as with the page's Dynamic Sector Loading at Off. Each PC does this for itself, from the same start
    of the master, so after host_list() and take(). This PC's own values come back with release(). False: this game shared
    none anyway, and nothing is changed."""
    env = os.environ if environ is None else environ
    with _lock:
        plays = _split(env)[0]
        if plays.get('X4MP_SECTOR_OWNER', '0') == '0':
            return False
        for name in (LOADING, *SHARING):
            _own.setdefault(name, env.get(name))
            env.pop(name, None)
        env[LOADING] = '0'
        for name, value in UNSHARED.items():   # said out loud: who has the host's list plays with nothing that is not in it
            other, needs = BESIDE.get(name, (None, None))
            if plays.get(other) == needs:
                env[name] = value
        return True


def config_lines(environ=None):
    """config.lua's line: every simulation switch with its value in this game (false: unset), and this PC's own of
    OWN_DEFAULTS, for the probe."""
    env = os.environ if environ is None else environ
    with _lock:
        good, _ = _split(env)
        # a name nobody sorted is off here too; one that is no word is no switch of the library
        gone = {name for name in _gone if re.fullmatch(r'\w{1,100}', name, re.ASCII)}
        rows = [f'{name}="{good[name]}"' if name in good else f'{name}=false' for name in sorted({*SIMULATION, *gone})]
        for name, value in {**OWN_DEFAULTS, **(PACK_OWN if good.get(PACK) == '0' else {})}.items():
            mine = _set(env, name) or ''
            rows.append(f'{name}="{mine if re.fullmatch(r"[a-z0-9/-]{1,40}", mine) else value}"')
    return 'X4LAN_CONFIG.host_switches = {' + ','.join(rows) + '}\n'
