"""Per-player copies of stock plot scripts (the player headquarters plot first).

User decision, 16 Nov: in factions mode every player's faction gets its own headquarters from its own missions, as its own
station object, with its own research. X4 has one headquarters plot per game (md X4Ep1_Mentor_Subscriptions: the signal
leak, the anomaly, Boso Ta, the station made by create_station with a safe position, the research missions), one script
with one state. A start's story is given to one slot by claiming the script's static root cue for it
(native_gate_session_start.py story_patch; players/missions/mission_owners.h 'story'); an instance per player is not possible
(inside an instance a cue name of a branch not started yet is the static cue's). So a second player gets a second
script: a copy of the stock file under another script name, begun and claimed for that slot like a start's story.

A copy is the stock script (the base file with the stock extensions' patches of it applied, as X4 runs it) with three
changes: the script's name (<Script>_P<slot>), the root cue's conditions (its own signal instead of the game start's setup
cue: X4LAN_Story.Begin gives it inside the slot's scope), and the script's references to itself by md name; its other root
cues wait until the root cue has begun, and its debug force names are left to the stock script. A copy for a slot with its
own faction (factions mode: x4lan_player<slot>) also names that faction where the stock script names the player faction:
'faction.player' is a fixed faction in a script, not what a mission scope's player faction is (hq4, 16 Nov: the station
made by slot 2's copy, in slot 2's scope, was the plain player faction's), and 'player.headquarters' becomes that
faction's headquarters. So the station a slot's plot makes is that slot's faction's. References to
it from OTHER stock scripts stay the first script's: for those the plot's state is slot 1's (open: the plots that wait for
the headquarters).

The copy is Egosoft's text, so it is never in git, in an overlay or in a kit: overlays carry the recipe only
(md-copies.json: which file, which slot, and the SHA-256 of each source file and of the result), and every PC's launcher
makes the file from its own installed game (src/lockstep/launcher/gamedata.py's cache) when it composes a client, refusing
sources or a result that are not the session's.

A start's own story is copied the same way (plot id 'story'; the catalog names its file, native_gate_gamestarts.py
Catalog.story): a slot whose start is another slot's or the session base start's plays that start's story as its own
copy, e.g. GS_Terran1_P2, since the stock script is already the other player's (the base start's runs for slot 1 by
X4's module rule). Its root cue loses the module attribute (the session may have another base start) and its other
root cues that are tied to a start by module are left out (game-wide fixes of that start: in GS_Terran1 a relation
patch of old saves at every load, which the stock script runs once for the game when the base start is that start).
A copy never runs the gamestart's setup cues of md.Setup_Gamestarts (they are the game's, run once for the base start;
their world parts are the start's 'world_omitted'): it begins at its own signal instead.

Plots that continue a start's story (PLOTS[...]['follows']; follow_on) are copied for the slot that plays that start's
story, as one set with it (story_entries): each copy of the set names the slot's own scripts of the set where the stock
text names the stock ones ('links': the Terran cadet story GS_Terran1 reads the actors and the wingmate library of
Story_Yaki, and Story_Yaki waits for GS_Terran1's last step), and answers 'player.module' as the slot's start
('module'), the way 'faction.player' becomes the slot's faction: the stock Story_Yaki offers its first mission only
when the game's start is the Terran cadet start and the player is in a Terran sector, and the game's start is the
session base start, player 1's.

Each copy looks after the steps it waits in ('watch', entries made since 3 Dec; step_watch, library_steps). Many steps
of a story wait in a library of md.LIB_Generic (ApproachObject_Handler: "fly within 2 km of the wreck") that keeps the
objects it was given, in the save too, and notices a loss only by an event (event_object_destroyed). Two ways such an
object goes without the step noticing:
- the player's own object (the library's default player.entity). A continued game (src/lockstep/launcher/milestone.py)
  loads one player object only, X4's own (slot 1's); slots 2..N get new ones at the take, so a step of slot k's copy
  that waited at the save watches an object that is gone (3 Dec, 0.25.2, three players on the cadet start continued
  from a save: player 3's md.GS_Terran1_P3.Ch2_2_Approach_TraderWreck_Ref failed at the load with "Component 0x0 does
  not exist any more", then "Property lookup failed: $ApproachObject.sector" every 2 s, and player 3's story never went
  past "fly to the wreck"; the game before the continue had no such error). The wreck itself is each copy's own
  ($TraderWreck of its own Ch2_Setup_Wreck), and kept.
- another object (a target, a station of the world, one another script holds too) that went before the step's
  listener was made, or without an event: the step waits for ever, where the library itself, at its start or its load
  patch, takes its failure path for "an object that is no longer valid".
So the copy carries one more cue under its root cue (WATCH_CUE; its frames are the slot's as every cue under the root
cue is, by the root cue's claim in a new game and by the script's name in a continued one), checked every few seconds in
the frame of the slot's player once the probe has named it (global.$X4LAN_Players, native_gate_player_groups): a
running step whose player object is gone, or is another player's (watch form 2: a frame of the copy that ran before the
slot's take in a continued game ran as player 1's), gets the player's current one (row PLAYER_REPOINT); a running step
whose other
object has been gone for LOST_CHECKS checks takes the library's own failure path, its failure cue signalled and the
step cancelled, so the story's own failure handling follows as for player 1 (row STEP_LOST; a step without a failure
cue is only named). Only static steps can be named so (a library step under an instantiating cue is left out). Entries
without the field (sessions made before) are copied as before, so their copies keep their hashes; x4ls continue gives
them the field when this PC's game data makes the same copy (watched).

What a copy holds of objects it did not make, and which of them the watch looks after, is held_objects() (a lint: the
tests compare the real stories' list with a known one, so a new unguarded hold fails; `held OVERLAY --gamedata DIR`
prints a session's). A copy makes its own objects (each player's wreck is the copy's own); what it holds besides are
the player's objects and the world's (stations, gates, ships it finds), which every player's script shares as player 1's
stock script would.
"""
import collections
import copy
import hashlib
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

RECIPE = 'md-copies.json'
RECIPE_FORMAT = 'X4LAN_MD_COPIES_1'
NAME = re.compile(r'[A-Za-z][A-Za-z0-9_]*')
STOCK_EXTENSIONS = ('ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02', 'ego_dlc_pirate', 'ego_dlc_split', 'ego_dlc_terran',
                    'ego_dlc_timelines')   # the catalog's order (src/lockstep/launcher/gamedata.py)
# The plots a slot can run as its own copy: id -> the stock script (its extension's cache folder, file, script and root cue).
PLOTS = {
    'hq': {'extension': 'base', 'file': 'x4ep1_mentor_subscription.xml', 'script': 'X4Ep1_Mentor_Subscriptions', 'cue': 'Start',
           'what': 'the player headquarters plot (signal leak, anomaly, Boso Ta, the station, research)',
           # the stock script's own debug cues, what the diagnostic native_gate_plot_debug signals in the first script for
           # slot 1 and in a slot's copy: the one that makes the station (create_station, owner faction.player, safepos),
           # then the one that begins the plot's research phase (the code of the d-th cue is 1000*(d-1) higher), then
           # the script's shortcut to the phase in which the player flies to the station and it becomes theirs
           'debug': ('Debug_Create_HQ', 'Debug_Unlock_Research', 'SHORTCUT_Claiming_The_HQ')},
    # The same plot for a player who begins with the headquarters (a start that comes with one): the stock script has its
    # own path for that, taken by the game's custom starts with the headquarters story done. Its root cue reads the
    # start's story state into a variable; the copy sets that variable ('set'), so the copy's first step finds or makes
    # the slot's faction's headquarters at a safe position, with the mentor and research unlocked, and never begins
    # the signal leak. Player 1 has no copy (the stock script is its plot, begun with the game): 'first' names the
    # stock script's own cues that bring it there: signalled at once, signalled as their own frame after that, and the
    # phase that is over then (the script itself handles that phase's cancelling).
    'hq_ready': {'extension': 'base', 'file': 'x4ep1_mentor_subscription.xml', 'script': 'X4Ep1_Mentor_Subscriptions', 'cue': 'Start',
                 'what': 'the player headquarters plot begun with the headquarters there (the mentor, research unlocked)',
                 'set': {'$story_hq_boso': 'true'},
                 'first': {'instantly': ('Debug_Create_HQ_With_Boso',), 'signal': ('Debug_Unlock_Research',),
                           'cancel': ('Phase_SignalLeak',)},
                 'debug': ('Debug_Create_HQ', 'Debug_Unlock_Research', 'SHORTCUT_Claiming_The_HQ')},
    # The Terran story after the Terran cadet start's story (ego_dlc_terran): the stock script begins with every game in
    # the main galaxy and is activated by the cadet story's last step (for the cadet) or by Terran relations (for
    # anyone else); the cadet story reads its actors and its wingmate library. A slot that plays the cadet story gets it
    # as its own copy by default (x4ls new-session --story K; --omit K=yaki leaves it out).
    'yaki': {'extension': 'ego_dlc_terran', 'file': 'story_yaki.xml', 'script': 'Story_Yaki', 'cue': 'Start',
             'what': "the Terran story after the Terran cadet start's (Mission Command, the Yaki, the wingmate)",
             'follows': 'x4ep1_gamestart_terran1',
             # the stock script's own step that activates the story (what the cadet story's end signals there), for a
             # diagnosis without playing the cadet story through: its offer comes at the player's next Terran sector;
             # then its own wingmate setup (the wingmate made or brought to the player's ship, protecting it), for the
             # wingmate's tests (native_gate_player_escort.xml; script ops escort_look, escort_target, escort_colour); then
             # its own cover ability step (the cover ability for player.ship, the Yaki's, as the story's Ch22 gives it:
             # md.Cover.RegisterCoverAbility on the player's entity), for the cover's tests (players/slots/cover_slots.h;
             # script ops cover_look, cover_ui, cover_button, cover_key, cover_blow)
             'debug': ('Activate_Story', 'DEBUG_Setup_Wingmate', 'DEBUG_New_Cover_Ability')},
    # "The Envoy" (ego_dlc_mini_02): the whole story of the start x4ep1_gamestart_dlc_mini_02, whose own start script
    # only sets it up. Its step GS_Case begins the story for that start alone (module=, copy_text). A friend who took the
    # start got the start script's copy and no mission (22 Dec: missions=0 -> 0). --omit K=envoy leaves it out.
    'envoy': {'extension': 'ego_dlc_mini_02', 'file': 'story_unbihexium.xml', 'script': 'Story_Unbihexium', 'cue': 'Start',
              'what': "the Envoy Pack's story, which its own start begins with", 'follows': 'x4ep1_gamestart_dlc_mini_02'},
    # The Terran way to the headquarters (ego_dlc_terran), begun by the last step of a Terran start's story: X4 runs it only
    # when the GAME's start is one its first cue names ('asks_start', starts_asked: read from the script, no list of ours).
    # In own companies each player whose start it names has it as its own copy, one set with that start's story and the
    # headquarters plot it ends in (way_entries). Its station is made for that player before the copy begins and given to it
    # by name ('given'; native_gate_session_start.py story_md): X4 puts the station into the world for a Terran game only,
    # and a second player's must not be the first one's.
    'terran_way': {'extension': 'ego_dlc_terran', 'file': 'story_hq_discovery.xml', 'script': 'Story_HQ_Discovery', 'cue': 'Start',
                   'what': "the Terran way to the headquarters (after a Terran start's story)",
                   # the game's own short cut (a custom start that skips the first chapters) is player 1's, never a copy's
                   'set': {'$HasCustomGamestartSkip': 'false'}, 'asks_start': True, 'given': '$HQ'},
}
TERRAN_WAY = 'terran_way'
WAY_BEGINS = 'Ch1_Intro_Fly_To_Scientist'   # its step that gives the order to fly to the ship
WAY_HANDS_TO = 'Phase_Terranborn'   # the headquarters plot's step the Terran way's last line hands the station to
# Where both ways to a headquarters end: one point of one sector (HQ_POINT). X4 has one player: the usual way sets its station
# exactly there, without looking for a free place, and the Terran way jumps to a free place beside it. Two players' stations
# would stand inside each other, so each slot's copies have a point of their own ('apart': metres along x). The usual way
# writes the point once and reads it by name in every step (the flight goal, the satellites, the experiment); its Boron form
# asks for a free place near a point of its own, by the names of HQ_PLACES: all of them move together.
HQ_POINT = 'position.[128km, 0m, 198km]'
HQ_PLACES = ('$HQPosition', '$ExpectedHQPosition')
HQ_APART = -20000
POSITION = re.compile(r'position\.\[([^,\[\]]+), ([^,\[\]]+), ([^,\[\]]+)\]')
# The station of slot k's Terran way: a table in every save, md.$X4LAN_WayStation.{k} (story_md makes it).
WAY_STATION = 'md.$X4LAN_WayStation'
WAY_COPIES = 'md.$X4LAN_WayCopies'   # {player's number: true}: who has the way as a copy in one shared company
# The headquarters plot of a slot whose start comes with the headquarters (ON BY DEFAULT in own companies, 19 Dec: player
# 2's headquarters had no office and no mentor, the owner's game): X4's own root cue reads the start's story states into
# these variables (gamestart.storystate, the game's start: player 1's), and its first step takes the headquarters path
# for a start that sets one of them (the faction's headquarters found or made, its research module named, Boso Ta's lab
# and the player office made on it as persistent interiors, Boso placed in his lab, research unlocked). A slot's copy sets
# them from its own start's states (hq_sets), so its first step is what X4 does for player 1 on that start.
HQ = 'hq'
# What X4's setup of a Terran game tells the headquarters plot before it begins (md/setup_gamestarts.xml of the Terran DLC):
# the usual way (the signal leak) then never starts, the plot waits for the Terran way's end. A slot's copy is told the same
# by the story MD ('before'), when that slot has the Terran way.
HQ_TERRAN = '$TerranVariant'
HQ_STATES = {'$story_hq_boso': 'story_hq_boso', '$story_hq_dal': 'story_hq_dal'}
# Globals of the player's own characters the plot writes or signals: a slot's copy has its own (<name>_P<slot>), so player
# 1's stories keep player 1's characters. md.$PersistentCharacters.$BosoTa: the plot's mentor (the diplomacy, the research
# stories and the ship manager talk to that Boso Ta and ask whether he is in player.headquarters); $DalBusta: the
# diplomat of player 1's diplomacy story, whom the plot tells of a new lab (signal 'new_hq_interior': he would move into
# the other player's headquarters; the owner's game has him). $SuppressSignalLeakGeneration: X4's one switch for the
# ordinary signal leaks, off while the usual way looks for its own; a copy turns its own word on and off and leaves the
# game's alone, so one player who says no to Boso Ta takes the ordinary leaks from nobody.
HQ_OWN = ('md.$PersistentCharacters.$BosoTa', 'md.$PersistentCharacters.$DalBusta',
          'md.Signal_Leaks.Manager.$SuppressSignalLeakGeneration')
# ONE SHARED COMPANY (field 'shares'): every player, player 1 too, has the usual way to a headquarters as a copy of their own,
# and the company gets every station that is played for. X4's own script sleeps until the first of them comes to the end of the
# raid (share_way): there that player's copy hands its station over and X4's script goes on with it, so Boso Ta, the first talk,
# research and every later story that waits for one of its steps are X4's own. The next player's copy goes on by itself.
# The copy answers player.module with a word no start has: X4 leaves the usual way out for some starts, here every player has it.
SHARED_MODULE = 'x4lan_usual'
SHARED_FLAG = '$X4LAN_Copies'   # in X4's script: this game's players have copies (native_gate_session_start.py story_md)
SHARES_WAY = 'way'   # an entry's 'shares' for a player of one company who has the Terran way as their own copy too (True: without it)
SHARED_SEAM = 'Boron_Arrives'   # the step in which Boso Ta comes to the station
# X4's listeners that a copy in one company must not have: the vaults and 'research is unlocked' are the company's (X4's own
# script hears them), and a research begun at the first station is no news for a copy whose station is still to come. X4 tells
# every research of the company to every script: each hears its own station's alone (RESEARCH_TOLD), X4's own too in such a game.
SHARED_LEFT = ('Datavaults', 'Patch_UnlockResearch')
SHARED_RESEARCH = ('Research_Entry_Selected', 'Research_Added')
RESEARCH_TOLD = 'event_player_production_'   # started, cancelled, finished; the first word is the station's research room
SET_NAME = re.compile(r'\$[A-Za-z_][A-Za-z0-9_]*')
SET_VALUES = ('true', 'false')
OWN_NAME = re.compile(r'(md(\.[A-Za-z_][A-Za-z0-9_]*)*|global)\.\$[A-Za-z_][A-Za-z0-9_]*(\.\$[A-Za-z_][A-Za-z0-9_]*)*')
STORY = 'story'   # the plot id of a start's own story played as a slot's copy (the catalog's start script)
STORY_FILE = re.compile(r'gs_[a-z0-9_]+\.xml')
START = re.compile(r'[a-z][a-z0-9_]*')   # a gamestart id
TURNS = 999   # how often one place may begin anew in a game (suffix)
MODULE = re.compile(r'(?<![A-Za-z0-9_$.])player\.module(?![A-Za-z0-9_])')
STARTS_ASKED = re.compile(r"(?<![A-Za-z0-9_$.])player\.module\s*==\s*'([a-z][a-z0-9_]*)'")
HEADER = ("<!-- Made on this PC by tools/dev/native_gate_plot_copies.py from the installed game's own files for one session: "
          "never in git, an overlay or a kit. -->\n")
# The stock libraries a story waits in that keep watching objects given to them (md.LIB_Generic, 9.00), with those
# objects: {library ref: {parameter: (default, reset)}}. Default player.entity: the player's own object unless the step
# names another. reset, for the player's object made new: False, the library reads the object at every check
# (ApproachObject_Handler's ApproachObject_Success_V4, every 2 s), so the new object is enough; True, it waits for an
# event on the object (a sector change), whose listener was made on the old one, so the step begins again (reset_cue).
# WAIT_FAILURE: the libraries with a failure cue (FailureSignalCue), which they signal when their object is destroyed
# (ApproachObject_Handler also for "an object is no longer valid", at its start and its load patch); ApproachLocation_
# Handler has none. LIB_Generic's one-shot finders with a player.entity default (FindNearest*, SectorDifficultyBalance,
# RequestEntityDoNotScan) keep nothing and are not here.
WAIT_LIBRARIES = {'md.LIB_Generic.ApproachObject_Handler': {'ApproachObject': ('player.entity', False), 'ApproachTarget': (None, False)},
                  'md.LIB_Generic.ApproachLocation_Handler': {'ApproachObject': ('player.entity', True)},
                  'md.LIB_Generic.ReachedSector': {'TargetObject': ('player.entity', True)},
                  'md.LIB_Generic.LeftSector': {'TargetObject': ('player.entity', True)},
                  'md.LIB_Generic.ReachedSameSector': {'TargetObject': (None, True), 'TargetObject2': ('player.entity', True)}}
WAIT_FAILURE = frozenset({'md.LIB_Generic.ApproachObject_Handler', 'md.LIB_Generic.ReachedSector', 'md.LIB_Generic.LeftSector',
                          'md.LIB_Generic.ReachedSameSector'})
# The entries' 'watch' form (step_watch). 1 (3 Dec): a step's player object gone is the slot's current one. 2 (3 Dec,
# later): also a step that holds another player's object (a frame of the slot's copy before the slot's take ran as player
# 1's: the continue of the 0.25.2 game from its save "Mars", player 2's "fly to the wreck" began at tick 2 and watched
# player 1, saved so). 3 (10 Dec): also the copy's own listeners on the player's objects (listen_cues; PLAYER_RELISTEN).
# An entry keeps the form it was made with (its copies' hashes); a continue makes it again in WATCH.
# Form 4 woke the periodic watch at its next check. Form 5 listened on a player's
# UI source. Form 6 listens on the galaxy so a reload cannot change the source.
# Form 7 keeps the same instance until its slot's named player exists again.
# Older entries still generate the exact text their recipe hashed.
WATCH = 7
WATCH_FORMS = (1, 2, 3, 4, 5, 6, 7)
WATCH_CUE = 'X4LAN_StepWatch'
JOIN_WATCH_CUE = 'X4LAN_JoinPlayerWatch'
JOIN_READY_CUE = 'X4LAN_JoinPlayerReady'
WATCH_INTERVAL = '3s'
LOST_CHECKS = 3              # checks in a row a step's other object is gone before the step takes its failure path (~9 s)


class PlotError(ValueError):
    pass


def suffix(slot, turn=None):
    """What a slot's own names end with: _P<slot>, and in a place that began anew with a start of its own (a player who took one
    when a running game was loaded again) _T<turn>_P<slot>. X4 keeps a script's steps in the save by the script's name: under the
    name of the copies the place had before, the new player's story would go on where the last player's stood."""
    return f'_T{int(turn)}_P{int(slot)}' if turn else f'_P{int(slot)}'


def turn_form(value):
    """A 'turn' field as an entry may hold it (None: the place's first copies, as entries were made before 31 Dec)."""
    return value is None or (type(value) is int and 1 <= value <= TURNS)


def copy_name(script, slot, turn=None):
    return script + suffix(slot, turn)


def target(plot_id, slot):
    return f'md/x4lan_plot_{plot_id}_p{int(slot)}.xml'


def sha256_text(text):
    return hashlib.sha256(text.encode('utf-8')).hexdigest()


def stock_tree(root, plot):
    """The stock script as X4 runs it on this PC: the base file with every stock extension's patch of it applied in the
    catalog's order (the pirate DLC patches the headquarters plot). Returns (tree, [[extension, sha256 of its file]])."""
    import native_gate_gamestarts as gamestarts
    path = Path(root) / plot['extension'] / 'md' / plot['file']
    if not path.is_file():
        raise PlotError(f'{path}: the game file is not in the unpacked game data')
    data = path.read_bytes()
    sources = [[plot['extension'], hashlib.sha256(data).hexdigest()]]
    try:
        tree = ET.fromstring(data)
    except ET.ParseError as error:
        raise PlotError(f'{path}: not XML ({error})') from None
    for extension in STOCK_EXTENSIONS if plot['extension'] == 'base' else ():
        patch = Path(root) / extension / 'md' / plot['file']
        if not patch.is_file():
            continue
        data = patch.read_bytes()
        try:
            diff = ET.fromstring(data)
        except ET.ParseError as error:
            raise PlotError(f'{patch}: not XML ({error})') from None
        if diff.tag != 'diff':
            raise PlotError(f'{patch}: an extension replaces {plot["file"]} instead of patching it')
        try:
            gamestarts.apply_diff(tree, diff, str(patch))
        except gamestarts.CatalogError as error:
            raise PlotError(str(error)) from None
        sources.append([extension, hashlib.sha256(data).hexdigest()])
    return tree, sources


FACTION = re.compile(r'x4lan_player[0-9]+')
# What a story's end gives the player's company in a script of its own that runs once for the game and names player 1's
# company: {script: (the cue the story signals there, ((the faction that grants it, the licence), ...))}. A copy for a
# company of its own gives them itself, behind the signal (The Envoy: without them its player finished the story and could
# not buy the ship's blueprints).
END_LICENCES = {'Story_Unbihexium': ('md.Setup_DLC_Mini_02.Activate_Envoy',
                                     (('ministry', 'envoy_access'), ('argon', 'envoy_access')))}


def outside_strings(value, change):
    """value with change() applied to its parts outside MD's single-quoted string literals (a name inside a debug text
    stays text)."""
    parts = value.split("'")
    return "'".join(change(part) if i % 2 == 0 else part for i, part in enumerate(parts))


def check_links(links, script, slot, turn=None):
    """An entry's links: {stock script: the slot's copy of it}, other scripts of the slot's copy set only."""
    if links is None:
        return {}
    if not (isinstance(links, dict) and all(isinstance(k, str) and NAME.fullmatch(k) and k != script and
                                            v == copy_name(k, slot, turn) for k, v in links.items())):
        raise PlotError(f'{script}: links {links!r} name no copies of slot {slot}')
    return dict(sorted(links.items()))


def watch_form(value):
    """A 'watch' field as an entry may hold it: absent (None) or one of WATCH_FORMS, an int."""
    return value is None or (type(value) is int and value in WATCH_FORMS)


def own_form(value):
    """A 'keep' field as an entry may hold it: a list of globals (OWN_NAME) without repeats."""
    return (isinstance(value, list) and bool(value) and len(set(value)) == len(value) and
            all(isinstance(n, str) and OWN_NAME.fullmatch(n) for n in value))


def before_form(value):
    """A 'before' field as an entry may hold it: a list of root cue variables without repeats."""
    return (isinstance(value, list) and bool(value) and len(set(value)) == len(value) and
            all(isinstance(n, str) and SET_NAME.fullmatch(n) for n in value))


def set_form(value):
    """A 'set' field as an entry may hold it: {root cue variable: 'true' or 'false'} (a start's story states)."""
    return (isinstance(value, dict) and bool(value) and
            all(isinstance(k, str) and SET_NAME.fullmatch(k) and v in SET_VALUES for k, v in value.items()))


def entry_sets(e, plot):
    """The variables a copy's root cue sets: the plot's own 'set', then the entry's (a slot's start's story states)."""
    if not e.get('set'):
        return plot.get('set')
    return dict(plot.get('set') or {}, **e['set'])


Step = collections.namedtuple('Step', 'cue param player reset failure')


def step_cues(tree):
    """({library step cue: why it cannot be named from the root cue, or None}, the parent map) of a script's cues that
    wait in WAIT_LIBRARIES. Why: 'in_library' or 'instantiated' (its name is a template's, not the running step's),
    'name' (the script uses the name twice)."""
    parent = {child: up for up in tree.iter() for child in up}
    counts = collections.Counter(c.get('name') for c in tree.iter('cue'))
    out = {}
    for c in tree.iter('cue'):
        if (c.get('ref') or '') not in WAIT_LIBRARIES:
            continue
        name, up, why = c.get('name') or '', c, None
        while up is not None and why is None:
            if up.tag == 'library':
                why = 'in_library'
            elif up.tag == 'cue' and up.get('instantiate') == 'true':
                why = 'instantiated'
            up = parent.get(up)
        if why is None and not (NAME.fullmatch(name) and counts[name] == 1):
            why = 'name'
        out[c] = why
    return out, parent


def library_steps(tree):
    """The steps of a script that wait in WAIT_LIBRARIES with the objects they watch, in document order:
    ([Step(ref cue name, parameter, player, reset, failure)], [(ref cue name, why it is left out)]). player: the
    parameter is the player's own object (left to its player.entity default, or given so); reset: the step begins again
    when that object is made new; failure: the library has a failure cue (WAIT_FAILURE). A parameter given as null, or
    without a default and not given, watches nothing."""
    steps, left = [], []
    for c, why in step_cues(tree)[0].items():
        name = c.get('name') or ''
        if why:
            left.append((name, why))
            continue
        given = {p.get('name'): (p.get('value') or '').strip() for p in c.findall('param')}
        for param, (default, reset) in WAIT_LIBRARIES[c.get('ref')].items():
            value = given.get(param, default)
            if not value or value == 'null':
                continue
            player = value == 'player.entity'
            steps.append(Step(name, param, player, reset and player, c.get('ref') in WAIT_FAILURE))
    return steps, left


# A listener of the player's own objects in a copy's cue (listen_cues): an event element whose attribute names one of them.
# 'player.entity' and the like are slot k's only inside slot k's frames; X4 makes a waiting cue's listeners when the cue
# begins to wait, and again for every waiting cue at a game LOAD, outside every slot's scope: as player 1 on every client.
PLAYER_OBJECT = re.compile(r'(?<![A-Za-z0-9_$.])player\.(entity|ship|occupiedship|controlled|computer|primaryship)(?![A-Za-z0-9_])')
LISTEN = collections.namedtuple('Listen', 'cue events')


def listen_cues(tree, root):
    """The copy's cues that listen on the player's own objects (an event_* element of their conditions names one,
    PLAYER_OBJECT), built from the copy's own text: ([Listen(cue name, number of such listeners)], [(cue name, why it is
    left out)]) in document order. The watch re-arms the first list (reset_cue of a cue still waiting: its listeners made
    again in the slot's frame); a cue that cannot be re-armed so is left out with its reason: 'in_library' or
    'instantiated' (under a library or an instantiating cue: its name is a template's), 'instantiate' (it makes instances:
    a reset would end them), 'timed' (checkinterval / checktime: a reset restarts its checks), 'name' (the script uses the
    name twice), 'root' (the copy's root cue: its own signal). The tests compare the real stories' left-out lists with
    known ones, so a story file that gains a listener the watch cannot re-arm fails there."""
    parent = {child: up for up in tree.iter() for child in up}
    counts = collections.Counter(c.get('name') for c in tree.iter('cue'))
    out, left = [], []
    for c in tree.iter('cue'):
        conditions = c.find('conditions')
        if conditions is None:
            continue
        events = sum(1 for e in conditions.iter() if e.tag.startswith('event_') and
                     any(PLAYER_OBJECT.search(v) for v in e.attrib.values()))
        if not events:
            continue
        name, why, up = c.get('name') or '', None, parent.get(c)
        if c is root:
            why = 'root'
        elif c.get('instantiate') == 'true':
            why = 'instantiate'
        elif c.get('checkinterval') or c.get('checktime'):
            why = 'timed'
        while up is not None and why is None:
            if up.tag == 'library':
                why = 'in_library'
            elif up.tag == 'cue' and up.get('instantiate') == 'true':
                why = 'instantiated'
            up = parent.get(up)
        if why is None and not (NAME.fullmatch(name) and counts[name] == 1):
            why = 'name'
        if why:
            left.append((name, why))
        else:
            out.append(LISTEN(name, events))
    return out, left


def step_watch(steps, slot, script, form=WATCH, root=None, listens=()):
    """The cue a copy for `slot` carries under its root cue (WATCH_CUE), checked every WATCH_INTERVAL. It acts only in a
    frame that runs as the slot's player, once the probe has named that player (global.$X4LAN_Players, the slot relays'
    test): never as another player, never before the take. For each running step of `steps` (library_steps) whose
    watched object no longer exists:
    - the player's own object (a continued game made it new), or (form 2) another player's object (a frame of the copy
      before the slot's take ran as player 1's, live 3 Dec: player 2's "fly to the wreck" began at tick 2 of a continued
      game and watched player 1, who flew elsewhere, and kept it in the next save): the step watches the slot's current
      one at once; a step
      that waits for an event on it begins again (the stock scripts' own way of renewing a running library: gm_scan.xml's
      patch of FlyTo_Ref sets the ref cue's variable, then resets it). Row PLAYER_REPOINT.
    - another object: counted in the step's $X4LAN_Lost_<parameter>; at LOST_CHECKS checks in a row the step takes the
      library's own path for an object that is no longer valid (ApproachObject_Handler's, at its start and its load
      patch): its failure cue signalled, the step cancelled, and the story's own failure handling follows, as for player
      1 when the object is destroyed. A step without a failure cue is left as it is. Row STEP_LOST, once per loss; the
      count is dropped when the object or the step is back (the story renewed it) or the step ended.
    Form 3, `listens` (listen_cues: the copy's own cues that listen on the player's objects): when the slot's player is
    not the one the copy's listeners were last made for (the root cue's $X4LAN_Listening: none yet, or the object of the
    game before a load, which a continue makes new), every one of them that is still WAITING is reset, so X4 makes its
    listeners again in this frame, as the slot's player (a load makes them as player 1's: the owner's game of 10 Dec,
    player 2's wingmate left when player 1 flew into a non-Terran sector). A cue that already ran, runs, or has not
    begun to wait is left as it is. The watch runs in the same step on every client (the copy's frames are the slot's on
    all of them), so the resets do too. Row PLAYER_RELISTEN."""
    k = int(slot)
    cue = ET.Element('cue', {'name': WATCH_CUE, 'instantiate': 'true', 'checkinterval': WATCH_INTERVAL})
    conditions = ET.SubElement(cue, 'conditions')
    ET.SubElement(conditions, 'check_value', {'value': f'player.entity.exists and @global.$X4LAN_Players.{{{k}}} == player.entity'})
    wake = ET.SubElement(conditions, 'check_any')
    actions = ET.SubElement(cue, 'actions')
    # Only the pending join instance can repair a player. Continue counting
    # other objects on the usual interval, even if they share the same watch.
    def player_check(condition):
        if form >= 7:
            return f'not {root}.$X4LAN_JoinPending? and ({condition})'
        return condition
    # A join save omits the other players. Their objects are rebuilt with the same IDs,
    # but a loaded MD variable can now be null on the joiner alone. The watch instance
    # itself takes a shared ID. Wake once on both sides at the next scheduled check,
    # leaving the individual repairs conditional on the actual references as before.
    if form == 4 and (listens or any(s.player for s in steps)):
        if not root or not NAME.fullmatch(root):
            raise PlotError(f'{script}: a join watch needs its root cue')
        epoch = 'global.$X4LAN_PlotJoin'
        checked = f'{root}.$X4LAN_PlotChecked'
        due = f'{epoch}? and @{checked} != {epoch}'
        ET.SubElement(wake, 'check_value', {'value': due})
        check = ET.SubElement(actions, 'do_if', {'value': due})
        ET.SubElement(check, 'set_value', {'name': checked, 'exact': epoch})
    if listens:
        if not (form >= 3 and root and NAME.fullmatch(root)):
            raise PlotError(f'{script}: listeners re-armed in watch form {form!r} under root {root!r}')
        listening = f'{root}.$X4LAN_Listening'
        stale = player_check(f'@{listening} != player.entity')
        ET.SubElement(wake, 'check_value', {'value': stale})
        act = ET.SubElement(actions, 'do_if', {'value': stale})
        ET.SubElement(act, 'debug_text', {'text': f"'[X4LAN] PLAYER_RELISTEN slot={k} script={script} cues={len(listens)} "
                                                  f"was=%s now=%s time=%s'.[@{listening}, player.entity, player.age]"})
        ET.SubElement(act, 'set_value', {'name': listening, 'exact': 'player.entity'})
        for c in listens:
            ET.SubElement(ET.SubElement(act, 'do_if', {'value': f'{c.cue}.state == cuestate.waiting'}), 'reset_cue', {'cue': c.cue})
    for s in steps:
        name, param = s.cue, s.param
        gone = f'{name}.state == cuestate.complete and not @{name}.${param}.exists'
        row = f"'[X4LAN] %s slot={k} script={script} cue={name} param={param} "
        if s.player:
            moved = gone if form == 1 else player_check(player_moved(name, param))
            ET.SubElement(wake, 'check_value', {'value': moved})
            act = ET.SubElement(actions, 'do_if', {'value': moved})
            ET.SubElement(act, 'debug_text', {'text': (row % 'PLAYER_REPOINT') + f"was=%s now=%s time=%s'.[@{name}.${param}, "
                                                                                 "player.entity, player.age]"})
            ET.SubElement(act, 'set_value', {'name': f'{name}.${param}', 'exact': 'player.entity'})
            if s.reset:
                ET.SubElement(act, 'reset_cue', {'cue': name})
            continue
        count = f'{name}.$X4LAN_Lost_{param}'
        counting = f'({gone}) and (not @{count} or @{count} lt {LOST_CHECKS})'
        back = f'not ({gone}) and @{count}'
        ET.SubElement(wake, 'check_value', {'value': counting})
        ET.SubElement(wake, 'check_value', {'value': back})
        act = ET.SubElement(actions, 'do_if', {'value': counting})
        ET.SubElement(ET.SubElement(act, 'do_if', {'value': f'@{count}'}), 'set_value', {'name': count, 'exact': f'{count} + 1'})
        ET.SubElement(ET.SubElement(act, 'do_else'), 'set_value', {'name': count, 'exact': '1'})
        lost = ET.SubElement(act, 'do_if', {'value': f'{count} == {LOST_CHECKS}'})
        failure = f'@{name}.$FailureSignalCue' if s.failure else 'null'
        ET.SubElement(lost, 'debug_text', {'text': (row % 'STEP_LOST') + f"object=%s failure=%s time=%s'.[@{name}.${param}, "
                                                                          f"{failure}, player.age]"})
        if s.failure:
            fail = ET.SubElement(lost, 'do_if', {'value': f'@{name}.$FailureSignalCue'})
            ET.SubElement(fail, 'signal_cue', {'cue': f'{name}.$FailureSignalCue'})
            ET.SubElement(fail, 'cancel_cue', {'cue': name})
        ET.SubElement(ET.SubElement(actions, 'do_if', {'value': back}), 'remove_value', {'name': count})
    return cue


def join_player_watch(steps, slot, script, root, listens, form=WATCH):
    """Take one instance on the shared event, independent of the copy's next eligible timer.

    A reloaded copy can miss several player checks even with its slot named again. The
    instance itself consumes a shared ID, so the player guard belongs inside the actions.
    Only references to players need this pass. Advancing a lost-object counter here
    would shorten a story step's normal grace period.
    """
    players = [s for s in steps if s.player]
    if not (players or listens):
        return None
    cue = ET.Element('cue', {'name': JOIN_WATCH_CUE, 'instantiate': 'true'})
    conditions = ET.SubElement(cue, 'conditions')
    if form == 5:
        ET.SubElement(conditions, 'event_ui_triggered', {'screen': "'X4LAN_NativeGate'", 'control': "'JoinPlotWatch'"})
    else:
        # The host arms this copy in the slot's scope. A load can arm the same
        # listener on player 1 instead. The galaxy is the same in either scope.
        ET.SubElement(conditions, 'event_object_signalled', {'object': 'player.galaxy', 'param': "'x4lan_join_plot_watch'"})
    actions = ET.SubElement(cue, 'actions')
    named = f'@event.param{3 if form == 5 else 2}.{{{int(slot)}}}'
    row = f"'[X4LAN] PLAYER_JOIN_WATCH slot={int(slot)} script={script} "
    if form == 5:
        row += f"named=%s current=%s time=%s'.[{named}, player.entity, player.age]"
    else:
        row += (f"named=%s current=%s valid=%s same=%s held=%s time=%s'.[{named}, player.entity, "
                f"player.entity.exists, {named} == player.entity, @{root}.$X4LAN_Listening, player.age]")
    ET.SubElement(actions, 'debug_text', {'text': row})
    if form >= 7:
        # A loaded player can already have the correct ID while .exists is
        # still false. A static child waits inside the instance both clients
        # took together. An older child must leave a newer join's work alone.
        pending = f'{root}.$X4LAN_JoinPending'
        same = ET.SubElement(actions, 'do_if', {'value': f'{named} == player.entity'})
        ET.SubElement(same, 'set_value', {'name': pending, 'exact': 'this'})
        child = ET.SubElement(ET.SubElement(cue, 'cues'), 'cue', {'name': JOIN_READY_CUE, 'checkinterval': '0.1s'})
        belongs = f'@{pending} == parent'
        valid = f'player.entity.exists and @global.$X4LAN_Players.{{{int(slot)}}} == player.entity'
        ET.SubElement(ET.SubElement(child, 'conditions'), 'check_value',
                      {'value': f'not ({belongs}) or ({valid})'})
        ready = ET.SubElement(ET.SubElement(child, 'actions'), 'do_if', {'value': belongs})
        ET.SubElement(ready, 'remove_value', {'name': pending})
        ET.SubElement(ready, 'debug_text', {'text': f"'[X4LAN] PLAYER_JOIN_READY slot={int(slot)} script={script} "
                                                  "current=%s time=%s'.[player.entity, player.age]"})
    else:
        ready = ET.SubElement(actions, 'do_if', {'value': f'player.entity.exists and {named} == player.entity'})
    # Reuse the same conditional repairs as the periodic watch. A correct listener stays armed.
    ready.extend(step_watch(players, slot, script, 3, root, listens).find('actions'))
    return cue


def player_moved(name, param):
    """Form 2's test of a running step's player object: gone, or another player's (an entity of the session's players,
    global.$X4LAN_Players, that is not this frame's player: the watch runs only as the slot's own)."""
    held = f'@{name}.${param}'
    return (f'{name}.state == cuestate.complete and (not {held}.exists or ({held} != player.entity and '
            f'@global.$X4LAN_Players.indexof.{{{held}}}))')


Held = collections.namedtuple('Held', 'kind cue what origin guard')
VARIABLE = re.compile(r'@?(\$[A-Za-z_][A-Za-z0-9_]*)')


def held_objects(tree, copied=()):
    """What a script or copy holds of objects, in document order: [Held(kind, cue, what, origin, guard)] (a lint).
    kind: 'step' (an object a WAIT_LIBRARIES step watches), 'listener' (event_object_destroyed's object or group),
    'destroy' (destroy_object, destroy_group), 'script' (a value naming a script of `copied` by its stock name: the
    stock names of the scripts the slot plays as copies, so another player's). origin: 'own' (made by the script:
    create_*, or a group it fills with its own), 'player' (the player's object), 'event', 'found' (find_* in the script:
    the world's), 'shared' (another script's value or a global), 'other' (a value from elsewhere: a library's result, an
    expression). guard: 'watch' when step_watch looks after it (a static step), else ''."""
    own, found = set(), set()
    for el in tree.iter():
        names = {VARIABLE.match(el.get(a) or '') for a in ('name', 'groupname')} - {None}
        if el.tag.startswith('create_'):
            own |= {m.group(1) for m in names}
        elif el.tag.startswith('find_'):
            found |= {m.group(1) for m in names}
    for _ in range(4):   # a group filled with its own objects, parts found in its own objects (the engines of its trader)
        for el in tree.iter():
            into = VARIABLE.match(el.get('groupname') or el.get('name') or '')
            source = [VARIABLE.match(el.get(a) or '') for a in (('object',) if el.tag == 'add_to_group' else
                                                                ('object', 'space') if el.tag.startswith('find_') else ())]
            if into and any(m and m.group(1) in own for m in source):
                own.add(into.group(1))
    found -= own
    copied = set(copied)

    def origin(what):
        x = (what or '').strip().lstrip('@')
        m = re.match(r'md\.([A-Za-z0-9_]+)\.', x)
        if x.startswith('player.'):
            return 'player'
        if x.startswith('event.'):
            return 'event'
        if m:
            return 'script' if m.group(1) in copied else 'shared'
        if x.startswith('global.'):
            return 'shared'
        m = VARIABLE.fullmatch(x.split('.')[0]) if x.startswith('$') else None
        if m:
            return 'own' if m.group(1) in own else 'found' if m.group(1) in found else 'other'
        return 'other'

    steps, parent = step_cues(tree)
    rows = []
    for el in tree.iter():
        up = parent.get(el)
        while up is not None and up.tag != 'cue':
            up = parent.get(up)
        cue = (el if el.tag == 'cue' else up)
        where = cue.get('name') if cue is not None else ''
        if el in steps:
            given = {p.get('name'): (p.get('value') or '').strip() for p in el.findall('param')}
            for param, (default, _) in WAIT_LIBRARIES[el.get('ref')].items():
                value = given.get(param, default)
                if value and value != 'null':
                    rows.append(Held('step', f'{where}.{param}', value, origin(value), '' if steps[el] else 'watch'))
        elif el.tag == 'event_object_destroyed':
            what = el.get('object') or el.get('group')
            rows.append(Held('listener', where, what, origin(what), ''))
        elif el.tag in ('destroy_object', 'destroy_group'):
            what = el.get('object') or el.get('group')
            rows.append(Held('destroy', where, what, origin(what), ''))
        for value in el.attrib.values():
            for m in re.finditer(r'md\.([A-Za-z0-9_]+)\.', value or ''):
                if m.group(1) in copied:
                    rows.append(Held('script', where, m.group(0), 'script', ''))
    return rows


def unguarded(rows):
    """The holds of held_objects() nothing looks after: an object the copy did not make (or another player's script)
    that a step, a listener or a destroy holds without the watch."""
    return [r for r in rows if not r.guard and r.origin not in ('own', 'event')]


def starts_asked(tree, cue):
    """The starts the root cue's conditions name in a test of the game's start (player.module == '<id>'), sorted."""
    found = set()
    for root in tree.findall('cues/cue'):
        if root.get('name') == cue and root.find('conditions') is not None:
            for e in root.find('conditions').iter():
                found.update(m.group(1) for m in STARTS_ASKED.finditer(e.get('value') or ''))
    return sorted(found)


def way_starts(root):
    """The starts X4's Terran way to the headquarters begins with, as this PC's game data says it; [] without the DLC."""
    plot = PLOTS[TERRAN_WAY]
    if root is None or not (Path(root) / plot['extension'] / 'md' / plot['file']).is_file():
        return []
    return starts_asked(stock_tree(root, plot)[0], plot['cue'])


def way_station(root):
    """The Terran way's station as X4's own script makes it where the world has none (the root cue's create_station), read
    from this PC's game data: {'macro', 'plan', 'owner', 'sector', 'position': [x, y, z]} (names only, no expression)."""
    plot = PLOTS[TERRAN_WAY]
    [cue] = [c for c in stock_tree(root, plot)[0].findall('cues/cue') if c.get('name') == plot['cue']]
    actions = cue.find('actions')
    made = [e for e in actions.iter('create_station') if e.get('name') == plot['given']]
    if len(made) != 1 or made[0].find('safepos') is None:
        raise PlotError(f"{plot['script']}: its root cue does not make the station {plot['given']} once at a safe position")
    sectors = {e.get('name'): e.get('macro') for e in actions.iter('find_sector')}
    try:
        out = {'macro': made[0].get('macro').removeprefix('macro.'), 'plan': made[0].get('constructionplan').strip("'"),
               'owner': made[0].get('owner').removeprefix('faction.'),
               'sector': sectors[made[0].get('sector')].removeprefix('macro.'),
               'position': [float(made[0].find('safepos').get(axis, '0')) for axis in 'xyz']}
    except (AttributeError, KeyError, ValueError) as error:
        raise PlotError(f"{plot['script']}: its station in another form ({error!r})") from None
    return check_way_station(out)


def check_way_station(station):
    names = [station.get(key) for key in ('macro', 'plan', 'owner', 'sector')] if isinstance(station, dict) else [None]
    place = station.get('position') if isinstance(station, dict) else None
    if not (all(isinstance(n, str) and NAME.fullmatch(n) for n in names) and isinstance(place, list) and len(place) == 3 and
            all(isinstance(v, (int, float)) and not isinstance(v, bool) and abs(v) < 1e7 for v in place)):
        raise PlotError(f'not a station of the Terran way: {station!r}')
    return station


def give_object(root, name, slot):
    """The root cue's search for the world's one object `name` becomes slot `slot`'s own (WAY_STATION)."""
    actions = root.find('actions')
    found = [(up, i) for up in (actions.iter() if actions is not None else ()) for i, e in enumerate(up)
             if e.tag == 'find_station' and e.get('name') == name]
    if len(found) != 1:
        raise PlotError(f"the root cue looks for {name} {len(found)} times, not once")
    up, i = found[0]
    tail = up[i].tail
    up[i] = ET.Element('set_value', {'name': name, 'exact': f'{WAY_STATION}.{{{int(slot)}}}'})
    up[i].tail = tail


def look_late(tree, root, name, slot):
    """What the root cue asks of the station `name` in the step it is made in: its dock, and its manager, whom X4 takes away.
    X4's own station has stood since the world was made; the one made for this player was a building site without either
    (v3-slots, 27 Dec: 'Invalid space' at the search, then and 226 s later; way_actions makes it operational now), so the ship
    at the way's end was put nowhere. Both are done where the dock is used."""
    ups = {e: up for up in root.find('actions').iter() for e in up}
    docks = [e for e in ups if e.tag == 'find_dockingbay' and e.get('object') == name and e.get('name')]
    managers = [e for e in ups if e.tag == 'destroy_object' and e.get('object') == f'{name}.tradenpc']
    for dock in docks:
        uses = [(up, e) for up in tree.iter() for e in up if e.tag == 'spawn_docked' and e.get('dock') == dock.get('name')]
        if not uses:   # no ship is put there: X4's step stays where it is
            return
        ups[dock].remove(dock)
        for up, use in uses:
            late = ET.Element('do_if', {'value': f"not @{dock.get('name')}.exists"})
            late.append(copy.deepcopy(dock))
            for manager in managers:
                gone = ET.SubElement(late, 'do_if', {'value': f"@{manager.get('object')}"})
                gone.append(copy.deepcopy(manager))
            ET.SubElement(late, 'debug_text', {'text': f"'[X4LAN] WAY_DOCK slot={int(slot)} station=%s dock=%s time=%s'."
                                                       f"[@{name}.idcode, @{dock.get('name')}.exists, player.age]"})
            up.insert(list(up).index(use), late)
    if docks:
        for manager in managers:
            ups[manager].remove(manager)


def hq_apart(slot):
    """How far slot `slot`'s own ways to a headquarters end from player 1's (HQ_POINT), in metres along x."""
    return HQ_APART * (int(slot) - 1)


def apart_form(value):
    """An 'apart' field as an entry may hold it: whole metres, not 0, inside the sector X4 uses."""
    return type(value) is int and 0 < abs(value) <= 300000


def move_point(tree, script, apart):
    """The point where a way ends, moved by `apart` metres along x: every place the script writes for it in numbers (the
    value of one of HQ_PLACES, whatever a mod made of it, or HQ_POINT itself). Refused when the script writes none."""
    found = 0
    for e in tree.iter():
        named = (e.tag == 'set_value' and e.get('name') in HQ_PLACES) or (e.tag == 'get_safe_pos' and e.get('result') in HQ_PLACES)
        for key in ('exact', 'value'):
            point = POSITION.fullmatch(e.get(key) or '')
            if point and (named or e.get(key) == HQ_POINT):
                e.set(key, f"position.[{point[1]} {'-' if apart < 0 else '+'} {abs(apart)}m, {point[2]}, {point[3]}]")
                found += 1
    if not found:
        raise PlotError(f'{script}: names no place of its own for the headquarters')


def shared_free(stock, cue):
    """One shared company: whether X4's own headquarters script still sleeps for the first player home (no station, nobody's, no
    mission of its own), as an MD expression."""
    return (f'@{stock}.{cue}.{SHARED_FLAG} and @{stock}.X4LAN_Arrival.state == cuestate.waiting and not @{stock}.{cue}.$HQ.exists '
            f'and not @{stock}.{cue}.$X4LAN_HolderSlot and not @{stock}.{cue}.$BoronMet and not @{stock}.{cue}.$MissionCue.hasmission '
            f'and @{stock}.Phase_Boron_Player_Enters_Heretics_End.state != cuestate.complete')


def shared_give(stock, cue, slot):
    """X4's own headquarters script becomes this slot's player's, whole (X4LAN_StoryTake: the step for which the gate gives a story
    nobody owns to the player whose copy signals it); player 1 needs none."""
    return '' if slot == 1 else (f'<set_value name="{stock}.{cue}.$X4LAN_HolderSlot" exact="global.$X4LAN_Players.indexof.{{player.entity}}"/>'
                                 f'<signal_cue_instantly cue="{stock}.X4LAN_StoryTake"/>')


def way_given(slot):
    """Whether slot `slot`'s own Terran start's story has given its player the order to the ship, as an MD expression: that step
    is done, or cancelled with the chapter it ended (as native_gate_hq_story_players.xml asks it)."""
    mine = '' if slot == 1 else f'_P{slot}'
    steps = (f'md.Story_Yaki{mine}.Ch9_1_Conversation_HQ_Mission_Handover_Finished', f'md.GS_Terran2{mine}.Ch3_Complete')
    return '(' + ' or '.join(f'@{step}.state == cuestate.{state}' for step in steps for state in ('complete', 'cancelled')) + ')'


def way_wanted(slot):
    """A game saved before every player of one company had the Terran way as a copy: whether slot `slot` still gets one, as an MD
    expression the running game answers (the launcher does not guess). Not who has X4's own script; not who has a station, or
    whose copy of the usual way has ended; and who was put on the usual way after their own story had sent them to a ship that
    was another's stays on it: two ways would end in two stations of one player. Player 1 has X4's own script unless somebody took it."""
    taker, mine = f"@md.{PLOTS[TERRAN_WAY]['script']}.Start.$X4LAN_Taker", f"md.{copy_name(PLOTS[HQ]['script'], slot)}.{PLOTS[HQ]['cue']}"
    return ((f'{taker} ge 2' if slot == 1 else f'not ({taker} == {slot})') +
            f' and not @{mine}.$HQ.exists and @{mine}.state != cuestate.cancelled and (@{mine}.{HQ_TERRAN} or not {way_given(slot)})')


def share_way_end(tree, script, cue, slot, carried=False, turn=None):
    """A Terran way's copy of one shared company: its last line hands the station to the headquarters plot. The first player home
    gives it to X4's own script, which sleeps for it (shared_free), as share_way does at the usual way's end: research and every
    later story of the company hang on that one. The next one keeps it in the copy of their own; when that is no longer free (a
    game saved before there were such copies, in which this player had begun the usual way) the station is the company's all the same.
    carried: a copy such a game gets when it goes on (carried_entries): the story before it may have given its order already."""
    plot = PLOTS[HQ]
    stock, mine = 'md.' + plot['script'], f"md.{copy_name(plot['script'], slot, turn)}.{WAY_HANDS_TO}"
    last = [(up, e) for up in tree.iter() for e in up if e.tag == 'signal_cue_instantly' and e.get('cue') == mine]
    if len(last) != 1 or not last[0][1].get('param'):
        raise PlotError(f'{script}: hands the station over {len(last)} times, not once')
    up, line = last[0]
    param = line.get('param')
    free = f"{shared_free(stock, plot['cue'])} and @{stock}.{WAY_HANDS_TO}.state == cuestate.waiting"
    new = ET.fromstring(f'''<actions>
<set_value name="$X4LAN_Goes" exact="{free}"/>
<debug_text text="'[X4LAN] HQ_HANDOVER slot={slot} form=own to_stock=%s station=%s player=%s time=%s'.[$X4LAN_Goes, $HQ, player.entity, player.age]"/>
<do_if value="$X4LAN_Goes">{shared_give(stock, plot['cue'], slot)}<signal_cue_instantly cue="{stock}.{WAY_HANDS_TO}" param="{param}"/></do_if>
<do_elseif value="{mine}.state == cuestate.waiting"><signal_cue_instantly cue="{mine}" param="{param}"/></do_elseif>
</actions>''')
    at = list(up).index(line)
    up.remove(line)
    for i, e in enumerate(new):
        up.insert(at + i, e)
    if carried:
        # X4 opens the step that gives the order only behind Activate_Story, so that one is asked for first; and a step's delay
        # counts from the moment its parent's conditions held, not from the parent's actions: 5 s behind them is 15 s.
        below = next(c for c in tree.find('cues').findall('cue') if c.get('name') == cue).find('cues')
        missing = {'Activate_Story', WAY_BEGINS} - {c.get('name') for c in below.iter('cue')}
        if missing:
            raise PlotError(f"{script}: no step {', '.join(sorted(missing))}")
        below.append(ET.fromstring(f'''<cue name="X4LAN_Given" checkinterval="1s">
 <conditions><check_value value="{way_given(slot)}"/></conditions>
 <delay exact="10s"/>
 <actions>
  <debug_text text="'[X4LAN] WAY_GIVEN slot={slot} waits=%s player=%s time=%s'.[Activate_Story.state == cuestate.waiting, player.entity, player.age]"/>
  <do_if value="Activate_Story.state == cuestate.waiting"><signal_cue cue="Activate_Story"/></do_if>
 </actions>
 <cues>
  <cue name="X4LAN_Given_Fly">
   <delay exact="15s"/>
   <actions>
    <debug_text text="'[X4LAN] WAY_ORDER slot={slot} waits=%s player=%s time=%s'.[{WAY_BEGINS}.state == cuestate.waiting, player.entity, player.age]"/>
    <do_if value="{WAY_BEGINS}.state == cuestate.waiting"><signal_cue cue="{WAY_BEGINS}"/></do_if>
   </actions>
  </cue>
 </cues>
</cue>'''))


def share_way(tree, script, cue, slot, wakes=True, carried=False):
    """The headquarters plot's copy of one shared company (SHARED_*): where Boso Ta comes to the station, the copy asks whether
    X4's own script still sleeps (no station, nobody's, no mission of its own). It does: that script gets the station and
    what the way before it has set, goes to this slot's player (X4LAN_StoryTake, the step for which the gate gives a story
    nobody owns to a player, whole; player 1 needs none) and plays Boso Ta's coming itself (X4LAN_Arrival in
    native_gate_hq_usual_way.xml); the copy plays the raid to its end and leaves when that script opens its own mission, or
    at once when that script went to this player by another way, or was theirs already in a game saved before there were copies
    (X4LAN_Leave): one station for each player. It does not sleep: the copy goes on by itself, as X4 wrote it.
    The copy keeps its station's name on its player's object (X4LAN_OwnStation), as X4's own script does for the player it runs
    for: that player's research page puts it first. A late guest's load makes the objects of players 2..8 anew on that PC alone,
    so at the word that names them every PC takes the name off and asks again (X4LAN_OwnStationJoin).
    wakes False: this player has the Terran way as their own copy too, so another player's Terran way is nothing to them; only a
    player without one begins the usual way when that one is somebody else's (X4LAN_Wake). carried: a game saved before may have
    begun the usual way for them already: it stops again, as X4LAN_Sleep stops X4's own script, when their own ship is theirs to
    fly to, as long as the leak is not found."""
    stock = 'md.' + script
    root = next(c for c in tree.find('cues').findall('cue') if c.get('name') == cue)
    below = root.find('cues')
    tops = {c.get('name'): c for c in below.findall('cue')}
    missing = [name for name in (SHARED_SEAM, 'Phase_Escape', 'Phase_SignalLeak', 'UnlockResearch', *SHARED_LEFT, *SHARED_RESEARCH) if name not in tops]
    callers = [e for e in tree.iter('signal_cue_instantly') if e.get('cue') == SHARED_SEAM]
    if missing or not callers or any(name.startswith('X4LAN_') for name in tops):
        raise PlotError(f"{script}: not the headquarters plot we know ({', '.join(missing) or 'the step ' + SHARED_SEAM})")
    for name in SHARED_LEFT:
        below.remove(tops[name])
    for name in SHARED_RESEARCH:
        ET.SubElement(tops[name].find('conditions'), 'check_value', {'value': 'UnlockResearch.state == cuestate.complete'})
    for step in tree.iter('cue'):
        waits = step.find('conditions')
        if waits is not None and any(e.tag.startswith(RESEARCH_TOLD) for e in waits.iter()):
            own = f'md.{tree.get("name")}.{cue}.$HQ'   # no station yet while its player is still on the way
            ET.SubElement(waits, 'check_value', {'value': f'@{own}.exists and @event.param.container == {own}'})
    for e in callers:
        e.set('cue', 'X4LAN_Arrive')
    give, free = shared_give(stock, cue, slot), shared_free(stock, cue)
    taken = 'md.Story_HQ_Discovery'
    added = ET.fromstring(f'''<cues>
<cue name="X4LAN_Arrive">
 <conditions><event_cue_signalled/></conditions>
 <actions>
  <set_value name="$X4LAN_Goes" exact="{free}"/>
  <debug_text text="'[X4LAN] HQ_ARRIVE slot={slot} to_stock=%s station=%s player=%s time=%s'.[$X4LAN_Goes, $HQ, player.entity, player.age]"/>
  <do_if value="$X4LAN_Goes">
   {give}
   <signal_cue_instantly cue="{stock}.X4LAN_Arrival" param="table[$slot = {slot}, $wait = event.param, $hq = $HQ, $position = $HQPosition, $attack = @$AttackStart, $module = @$ResearchModule, $office = @$OfficeRoom, $corridor = @$OfficeCorridor, $interior = @$OfficeInterior]"/>
  </do_if>
  <do_else><signal_cue_instantly cue="{SHARED_SEAM}" param="event.param"/></do_else>
 </actions>
</cue>
<cue name="X4LAN_Leave" checkinterval="1s">
 <conditions><check_value value="@{stock}.{cue}.$X4LAN_Holder == {slot}"/></conditions>
 <actions>
  <debug_text text="'[X4LAN] HQ_COPY_LEAVES slot={slot} mission=%s station=%s time=%s'.[$MissionCue.hasmission, @$HQ, player.age]"/>
  <do_if value="@$SplitStation.exists">
   <run_actions ref="md.LIB_Generic.RequestObjectVulnerability">
    <param name="Object" value="$SplitStation"/>
    <param name="RequesterCue" value="Phase_Escape"/>
   </run_actions>
  </do_if>
  <do_if value="@$Leaks.count gt 0"><destroy_group group="$Leaks"/></do_if>
  <do_if value="@$SignalLeakActors.count gt 0">
   <do_all exact="$SignalLeakActors.count" counter="$X4LAN_I"><destroy_object object="$SignalLeakActors.{{$X4LAN_I}}"/></do_all>
  </do_if>
  <do_if value="@$MissionCue.hasoffer"><remove_offer cue="$MissionCue"/></do_if>
  <do_if value="$MissionCue.hasmission"><remove_mission cue="$MissionCue"/></do_if>
  <cancel_cue cue="{cue}"/>
 </actions>
</cue>
<cue name="X4LAN_Wake" checkinterval="10s">
 <conditions>
  <check_value value="@{HQ_TERRAN} and not @$HQ.exists and Phase_SignalLeak.state == cuestate.waiting"/>
  <check_value value="@{taken}.Ch1_Intro_At_Scientist.state == cuestate.complete and (if @{taken}.Start.$X4LAN_Taker then {taken}.Start.$X4LAN_Taker else (if @{stock}.{cue}.$X4LAN_Holder then {stock}.{cue}.$X4LAN_Holder else 1)) != {slot}"/>
 </conditions>
 <actions>
  <debug_text text="'[X4LAN] HQ_COPY_WAKES slot={slot} time=%s'.[player.age]"/>
  <set_value name="{HQ_TERRAN}" exact="false"/>
  <signal_cue cue="Phase_SignalLeak"/>
 </actions>
</cue>
<cue name="X4LAN_OwnStation" checkinterval="5s">
 <conditions>
  <check_value value="player.entity.exists and @global.$X4LAN_Players.{{{slot}}} == player.entity"/>
  <check_value value="@$HQ.exists and not @player.entity.$X4LAN_HQ.exists"/>
 </conditions>
 <actions>
  <set_value name="player.entity.$X4LAN_HQ" exact="$HQ"/>
  <debug_text text="'[X4LAN] HQ_OWN slot={slot} player=%s station=%s time=%s'.[player.entity, $HQ, player.age]"/>
 </actions>
 <cues>
  <cue name="X4LAN_OwnStation_Again"><delay exact="1s"/><actions><reset_cue cue="X4LAN_OwnStation"/></actions></cue>
 </cues>
</cue>
<cue name="X4LAN_OwnStationJoin">
 <conditions>
  <event_object_signalled object="player.galaxy" param="'x4lan_join_plot_watch'"/>
  <check_value value="@event.param2.{{1}} and player.entity != event.param2.{{1}} and @event.param2.{{{slot}}} == player.entity"/>
 </conditions>
 <actions>
  <do_if value="player.entity.$X4LAN_HQ?"><remove_value name="player.entity.$X4LAN_HQ"/></do_if>
 </actions>
 <cues>
  <cue name="X4LAN_OwnStationJoin_Again"><delay exact="1s"/><actions><reset_cue cue="X4LAN_OwnStationJoin"/></actions></cue>
 </cues>
</cue>
</cues>''')
    below.extend(e for e in added if wakes or e.get('name') != 'X4LAN_Wake')
    if carried:
        below.append(ET.fromstring(f'''<cue name="X4LAN_Back" checkinterval="5s">
 <conditions>
  <check_value value="@md.{copy_name(PLOTS[TERRAN_WAY]['script'], slot)}.{WAY_BEGINS}.state == cuestate.complete"/>
  <check_value value="not @{HQ_TERRAN} and not @$HQ.exists and not @$BoronMet and (not @$CurrentPhase or $CurrentPhase == Phase_SignalLeak)
   and @Phase_SignalLeak_Unlocked.state != cuestate.complete and not @$MissionCue.hasmission and not @$MissionCue.hasoffer"/>
 </conditions>
 <actions>
  <debug_text text="'[X4LAN] HQ_COPY_BACK slot={slot} phase=%s time=%s'.[Phase_SignalLeak.state, player.age]"/>
  <do_if value="@$Leaks.count gt 0"><destroy_group group="$Leaks"/></do_if>
  <do_if value="@$SignalLeakActors.count gt 0">
   <do_all exact="$SignalLeakActors.count" counter="$X4LAN_I"><destroy_object object="$SignalLeakActors.{{$X4LAN_I}}"/></do_all>
   <clear_list list="$SignalLeakActors"/>
   <remove_value name="$X4LAN_I"/>
  </do_if>
  <cancel_cue cue="Phase_SignalLeak"/>
  <set_value name="{HQ_TERRAN}" exact="true"/>
 </actions>
</cue>'''))


def end_licences(tree, faction, signal, licences):
    """END_LICENCES: behind every signal to that cue the company of the copy's slot gets the licences too."""
    for parent in tree.iter():
        for at, action in reversed(list(enumerate(parent))):
            if action.tag == 'signal_cue' and action.get('cue') == signal:
                for grantor, licence in reversed(licences):
                    parent.insert(at + 1, ET.Element('add_licence', {'faction': 'faction.' + faction,
                                                                     'licencefaction': 'faction.' + grantor, 'type': licence}))


def copy_text(tree, script, cue, slot, faction=None, sets=None, module=None, links=None, watch=None, keep=None, given=None,
              apart=None, shares=None, carried=None, turn=None):
    """The copy of a stock script (its patched tree; changed in place) for one slot, as text; refuses another shape.
    faction: the slot's own faction (factions mode), written where the stock script names the player faction.
    sets: {variable: value} the copy's root cue sets instead of what the stock root cue sets them to (a plot's 'set').
    module: the slot's start: the copy's 'player.module' is that start's id (a test of the game's start answered as the
    slot's). links: {stock script: the slot's copy}: the other scripts of the slot's copy set, named so in the copy.
    watch: one of WATCH_FORMS: the copy looks after the steps it waits in (step_watch, in that form); None: as copies
    were made before 3 Dec. keep: globals (OWN_NAME) the copy keeps as its slot's (<name>_P<slot>) where the stock script
    writes and reads them (HQ_OWN); None: as copies were made before 19 Dec. given: a variable the root cue looks for in
    the world and the copy is given instead (a plot's 'given', give_object). apart: metres along x between this copy's
    headquarters and player 1's (move_point); None: at the same point, as copies were made before 27 Dec. shares: a copy of
    one shared company (True: share_way, and only such a copy is ever player 1's; SHARES_WAY: the two of a player who has the
    Terran way as a copy too, that way's end by share_way_end; carried: in a game saved before there were such copies, where player
    1 may need them too). turn: which of the place's sets of copies this is (suffix)."""
    if faction is not None and not FACTION.fullmatch(faction):
        raise PlotError(f'copy for faction {faction!r}')
    if not (NAME.fullmatch(script or '') and NAME.fullmatch(cue or '') and type(slot) is int and (1 if shares is True or (shares and carried) else 2) <= slot <= 8):
        raise PlotError(f'copy of {script!r}.{cue!r} for slot {slot!r}')
    if module is not None and not (isinstance(module, str) and START.fullmatch(module)):
        raise PlotError(f'copy answering player.module as {module!r}')
    if not watch_form(watch):
        raise PlotError(f'copy with watch form {watch!r}')
    if keep is not None and not own_form(keep):
        raise PlotError(f'copy keeping {keep!r} as its own')
    if sets is not None and not all(isinstance(k, str) and SET_NAME.fullmatch(k) and isinstance(v, str) for k, v in sets.items()):
        raise PlotError(f'copy setting {sets!r}')
    if apart is not None and not apart_form(apart):
        raise PlotError(f'copy {apart!r} metres apart')
    if shares and faction is not None:
        raise PlotError('copy of one shared company for a company of its own')
    if not turn_form(turn) or (turn and carried):
        raise PlotError(f'copy of turn {turn!r}')
    links = check_links(links, script, slot, turn)
    cues = tree.find('cues')
    if tree.tag != 'mdscript' or tree.get('name') != script or cues is None:
        raise PlotError(f'not the MD script {script}')
    roots = [c for c in cues.findall('cue') if c.get('name') == cue]
    if len(roots) != 1 or roots[0].get('instantiate') == 'true' or roots[0].find('conditions') is None:
        raise PlotError(f'{script}: needs exactly one static root cue {cue} with conditions')
    new = copy_name(script, slot, turn)
    own = re.compile(r'\bmd\.' + re.escape(script) + r'(?![A-Za-z0-9_])')
    player_faction = re.compile(r'(?<![A-Za-z0-9_$.])faction\.player(?![A-Za-z0-9_])')
    headquarters = re.compile(r'(?<![A-Za-z0-9_$.])player\.headquarters(?![A-Za-z0-9_])')

    linked = [(re.compile(r'\bmd\.' + re.escape(stock) + r'(?![A-Za-z0-9_])'), 'md.' + mine) for stock, mine in links.items()]
    # A kept global is the slot's own (<name>_P<slot>): written as it is, read with '@' (a copy reads one it never wrote,
    # the diplomat of a player without one: the stock reads assume player 1's table entry, 19 Dec run hqF1's lookup error).
    kept = [(re.compile(r'(?<![A-Za-z0-9_$.@])@?' + re.escape(name) + r'(?![A-Za-z0-9_])'), name + suffix(slot, turn)) for name in keep or ()]

    def rewrite(value, target=False):
        value = own.sub('md.' + new, value)
        for pattern, name in linked:
            value = pattern.sub(name, value)
        if faction:
            value = player_faction.sub('faction.' + faction, value)
            value = headquarters.sub(f'faction.{faction}.headquarters', value)
        if module:
            value = outside_strings(value, lambda part: MODULE.sub(f"'{module}'", part))
        for pattern, name in kept:
            value = outside_strings(value, lambda part, pattern=pattern, name=name: pattern.sub(name if target else '@' + name, part))
        return value
    for element in tree.iter():
        for key, value in list(element.attrib.items()):
            if 'md.' in value or 'player' in value or 'global.' in value:
                element.set(key, rewrite(value, key == 'name'))
        if element.text and ('md.' in element.text or 'player' in element.text or 'global.' in element.text):
            element.text = rewrite(element.text)
    actions = roots[0].find('actions')
    for name, value in sorted((sets or {}).items()):
        found = [a for a in (list(actions) if actions is not None else []) if a.tag == 'set_value' and a.get('name') == name]
        if len(found) != 1 or 'exact' not in found[0].attrib:
            raise PlotError(f'{script}: the root cue {cue} does not set {name} once')
        found[0].set('exact', value)
    if given:
        give_object(roots[0], given, slot)
        look_late(tree, roots[0], given, slot)
    if apart:
        move_point(tree, script, apart)
    # The head as our own generated MD has it (the schema attributes written plainly).
    tree.attrib.clear()
    tree.attrib.update({'name': new, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance', 'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    conditions = roots[0].find('conditions')
    for child in list(conditions):
        conditions.remove(child)
    ET.SubElement(conditions, 'event_cue_signalled')
    # A start's script runs only in a game of that start (module=): the copy runs in a session of any base start, begun
    # by its signal. The script's other root cues tied to a start are that start's game-wide work (GS_Terran1: a relation
    # fix of old saves at every load), the stock script's when the base start is that start: the copy has none.
    roots[0].attrib.pop('module', None)
    for other in cues.findall('cue'):
        if other is not roots[0] and 'module' in other.attrib:
            cues.remove(other)
    # A step further in that X4 runs for the slot's start alone (Story_Unbihexium's GS_Case) is this copy's to run: the
    # game's start, which X4 compares with, is the session base start.
    for inner in roots[0].iter('cue'):
        if module and inner.get('module') == module:
            del inner.attrib['module']
    # The script's other root cues (its patches at a game load, its listeners) take for granted that the root cue has run,
    # as it has in the stock script from the game's first frame: here they wait until the copy has begun (hq1, 16 Nov: the
    # copy's Patch_Userdata ran at the load, before its begin, and read a table the root cue had not made yet).
    for other in cues.findall('cue'):
        if other is not roots[0] and other.find('conditions') is not None:
            ET.SubElement(other.find('conditions'), 'check_value', {'value': f'{cue}.state != cuestate.waiting'})
    # Debug force names are one per game: the stock script keeps them (X4 warns about every second use of a name).
    for parent in tree.iter():
        for force in parent.findall('force'):
            parent.remove(force)
    if shares and script == PLOTS[TERRAN_WAY]['script']:
        share_way_end(tree, script, cue, slot, carried, turn)
    elif shares:
        share_way(tree, script, cue, slot, shares != SHARES_WAY, carried)
    if faction and script in END_LICENCES:
        end_licences(tree, faction, *END_LICENCES[script])
    # The steps it waits in are looked after (step_watch; under the root cue, so its frames are the slot's). Nothing to
    # watch: the copy is as before.
    steps = library_steps(tree)[0] if watch else []
    listens = listen_cues(tree, roots[0])[0] if watch and watch >= 3 else []
    if steps or listens:
        if any(c.get('name') == WATCH_CUE for c in tree.iter('cue')):
            raise PlotError(f'{script}: has a cue {WATCH_CUE} of its own')
        below = roots[0].find('cues')
        if below is None:
            below = ET.SubElement(roots[0], 'cues')
        if watch >= 5:
            event = join_player_watch(steps, slot, new, cue, listens, watch)
            if event is not None:
                for added in event.iter('cue'):
                    if any(c.get('name') == added.get('name') for c in tree.iter('cue')):
                        raise PlotError(f"{script}: has a cue {added.get('name')} of its own")
                below.append(event)
        below.append(step_watch(steps, slot, new, watch, cue, listens))
    return '<?xml version="1.0" encoding="utf-8"?>\n' + HEADER + ET.tostring(tree, encoding='unicode') + '\n'


def plot_of(e):
    """The stock script an entry copies (extension, file, script, cue, and its plot's other fields), or None: a plot of
    PLOTS, or a start's own story (id 'story'), whose start script the entry names (a gs_*.xml of a stock extension)."""
    if not isinstance(e, dict):
        return None
    if e.get('id') != STORY:
        return PLOTS.get(e.get('id'))
    ok = ((e.get('extension') == 'base' or e.get('extension') in STOCK_EXTENSIONS) and isinstance(e.get('file'), str) and
          STORY_FILE.fullmatch(e['file']) and isinstance(e.get('script'), str) and NAME.fullmatch(e['script']) and
          isinstance(e.get('cue'), str) and NAME.fullmatch(e['cue']))
    return {k: e[k] for k in ('extension', 'file', 'script', 'cue')} if ok else None


def _entry(plot_id, plot, slot, root, faction=None, module=None, links=None, sets=None, keep=None, before=None, apart=None, shares=None,
           carried=None, turn=None):
    tree, sources = stock_tree(root, plot)
    if plot.get('asks_start') and module not in starts_asked(tree, plot['cue']):
        raise PlotError(f'{plot_id}: {module!r} is not a start this story begins with')
    out = {'id': plot_id, 'slot': int(slot), 'extension': plot['extension'], 'file': plot['file'], 'script': plot['script'],
           'cue': plot['cue'], 'copy': copy_name(plot['script'], slot, turn), 'target': target(plot_id, slot), 'sources': sources,
           'faction': faction}
    if module is not None:   # entries without these fields (made before 24 Nov) are copied as they were
        out['module'] = module
    if links:
        out['links'] = check_links(links, plot['script'], int(slot), turn)
    if sets:   # entries without these two (made before 19 Dec) are copied as they were
        if not set_form(sets):
            raise PlotError(f'{plot_id}: set {sets!r}')
        out['set'] = dict(sorted(sets.items()))
    if keep:
        if not own_form(list(keep)):
            raise PlotError(f'{plot_id}: keep {keep!r}')
        out['keep'] = list(keep)
    if before:   # root cue variables the story MD sets true before it begins the copy (not in the copy's text)
        if not before_form(list(before)):
            raise PlotError(f'{plot_id}: before {before!r}')
        out['before'] = list(before)
    if apart is not None:   # entries without it (made before 27 Dec) are copied as they were
        out['apart'] = apart
    if shares:   # a copy of one shared company (share_way); entries without it are copied as they were
        out['shares'] = shares
    if carried:   # one a game saved before gets when it goes on (carried_entries)
        out['carried'] = True
    if turn:   # the place began anew (suffix); entries without it are the place's first copies
        out['turn'] = turn
    out['watch'] = WATCH   # entries without it (made before 3 Dec) are copied as they were
    out['sha256'] = sha256_text(copy_text(tree, out['script'], out['cue'], out['slot'], faction, entry_sets(out, plot), module,
                                          links, WATCH, out.get('keep'), plot.get('given'), out.get('apart'), out.get('shares'), out.get('carried'),
                                          turn))
    return out


def entry(plot_id, slot, root, faction=None, module=None, links=None, sets=None, keep=None, before=None, apart=None, shares=None, turn=None):
    """The recipe entry of plot `plot_id` for `slot`, made from this PC's unpacked game data (root: gamedata's cache).
    faction: the slot's own faction in factions mode; module and links: see copy_text; sets: {root cue variable: 'true'
    or 'false'} over the plot's own 'set'; keep: globals the copy keeps as its slot's (copy_text); before: root cue
    variables the story MD sets true before it begins the copy; apart, shares, turn: see copy_text."""
    plot = PLOTS.get(plot_id)
    if plot is None:
        raise PlotError(f'unknown plot {plot_id!r} (known: {", ".join(sorted(PLOTS))})')
    if plot.get('follows') and module != plot['follows']:
        raise PlotError(f"plot {plot_id} continues the story of {plot['follows']}: it is copied with that story (story_entries)")
    return _entry(plot_id, plot, slot, root, faction, module, links, sets, keep, before, apart, shares, turn=turn)


def hq_start(states):
    """Whether a start with these story states (gamestarts Catalog.story_states) comes with the headquarters: X4's own
    headquarters plot then begins at its headquarters path for the player of that start (HQ_STATES)."""
    return any(bool((states or {}).get(ref)) for ref in HQ_STATES.values())


def hq_sets(states):
    """The headquarters plot's root cue variables as the start's story states set them for its player (HQ_STATES)."""
    return {var: 'true' if (states or {}).get(ref) else 'false' for var, ref in sorted(HQ_STATES.items())}


def hq_entry(slot, root, faction, start, states, turn=None):
    """The headquarters plot as slot `slot`'s own copy for a player whose start (`start`, its story states `states`) comes
    with the headquarters (hq_start), in own companies (faction: the slot's own): the copy answers player.module as that
    start, sets the start's story states (hq_sets), names the slot's faction and its headquarters where the stock script
    names the player's, and keeps its mentor as its own (HQ_OWN). Its first step finds the slot's company's headquarters
    (made by the session's start copies, or made then at the plot's own safe place when the slot has none), makes the
    research module's name, Boso Ta's lab and the player office on it, places its own Boso Ta there and unlocks research,
    as the stock script does for player 1 on that start. PlotError when the start does not come with one."""
    if not hq_start(states):
        raise PlotError(f'start {start!r} does not come with the headquarters (story states {states!r})')
    return entry(HQ, slot, root, faction, start, None, hq_sets(states), HQ_OWN, turn=turn)


def own_hq_entry(slot, root, faction, start, states, terran=False, turn=None):
    """The headquarters plot as slot `slot`'s own copy for ANY start, in own companies: every company has X4's usual way to
    its own headquarters, as player 1's has (hq_entry: the same, for a start that comes with one). None when this game data
    has no such script. terran: the copy is told that this player comes the Terran way: it starts nothing and waits for that
    way's end to hand it the station."""
    plot = PLOTS[HQ]
    if not (Path(root) / plot['extension'] / 'md' / plot['file']).is_file():
        return None
    return entry(HQ, slot, root, faction, start, None, hq_sets(states), HQ_OWN, (HQ_TERRAN,) if terran else None, hq_apart(slot), turn=turn)


def shared_hq_entry(slot, root, terran=False, turn=None):
    """The headquarters plot as slot `slot`'s own copy in one shared company, player 1's (slot 1) too: X4's usual way for every
    player, whatever the start is, each at a point of its own (hq_apart), and share_way at its end. None when this game data has
    no such script. terran: this player's start has the Terran way: the copy waits, as X4 has it, until that way (one in a game)
    is another player's."""
    plot = PLOTS[HQ]
    if not (Path(root) / plot['extension'] / 'md' / plot['file']).is_file():
        return None
    return entry(HQ, slot, root, None, SHARED_MODULE, None, hq_sets({}), HQ_OWN, (HQ_TERRAN,) if terran else None, hq_apart(slot) or None, True,
                 turn)


def follow_on(start):
    """The plots that continue the story of `start` (PLOTS[...]['follows']), in id order."""
    return sorted(pid for pid, plot in PLOTS.items() if plot.get('follows') == start)


def story_entries(story, start, slot, root, faction=None, follow=(), way=None, shared=False, turn=None):
    """The entries of a slot that plays the story of `start` (story: the catalog's start script) as its own copy, and the
    plots of `follow` that continue it (follow_on), as one set: every copy names the slot's own scripts of the set
    where the stock text names the stock ones (Story_Yaki_P2 waits for GS_Terran1_P2's last step, GS_Terran1_P2 reads
    Story_Yaki_P2's actors), and answers player.module as `start`. The story first, then the plots in the given order
    (the order the story MD begins them in, within one frame). way (a start of way_starts): that start's
    story states; the set then ends with the headquarters plot, told that this player comes the Terran way, and with that
    way itself, so its end hands the station to this player's own headquarters plot. shared: in one shared company: the two
    in the form of share_way and share_way_end (the first player home gives the station to X4's own script). turn: see copy_text."""
    plot = plot_of(dict(story or {}, id=STORY))
    if plot is None or not START.fullmatch(start or ''):
        raise PlotError(f'not a start script of {start!r}: {story!r}')
    unknown = [pid for pid in follow if pid not in follow_on(start)]
    if unknown:
        raise PlotError(f'{", ".join(unknown)}: no plot that continues the story of {start}')
    names = {plot['script']: copy_name(plot['script'], slot, turn)}
    ways = [] if way is None else [HQ, TERRAN_WAY]
    names.update({PLOTS[pid]['script']: copy_name(PLOTS[pid]['script'], slot, turn) for pid in [*follow, *ways]})
    if len(names) != 1 + len(follow) + len(ways):
        raise PlotError(f'slot {slot}: two copies of one script')

    def links(script):
        return {s: n for s, n in names.items() if s != script}
    return ([_entry(STORY, plot, slot, root, faction, start, links(plot['script']), turn=turn)] +
            [_entry(pid, PLOTS[pid], slot, root, faction, start, links(PLOTS[pid]['script']), turn=turn) for pid in follow] +
            [_entry(pid, PLOTS[pid], slot, root, faction, SHARED_MODULE if shared and pid == HQ else start, links(PLOTS[pid]['script']),
                    *((hq_sets({} if shared else way), HQ_OWN, (HQ_TERRAN,)) if pid == HQ else ()), apart=hq_apart(slot),
                    shares=SHARES_WAY if shared else None, turn=turn) for pid in ways])


def carried_entries(old, slot, start, root):
    """A game of one shared company saved before every player had the Terran way as their own: the entries of a slot with a start
    of way_starts (`old`: as the save names them; player 1's: 'own_plots') with that way behind them: the same copies, whose
    steps the save holds, each leading to the slot's own next one now, and the new one last. The running game says whether it
    begins (way_wanted). None for a slot whose copy of the headquarters plot is not the one that waits for that way. The old ones
    must be this launcher's to make (generate), else PlotError."""
    waits = [e for e in old if e.get('id') == HQ and e.get('shares') is True and HQ_TERRAN in (e.get('before') or ())]
    if len(waits) != 1 or any(e.get('id') == TERRAN_WAY for e in old):
        return None
    generate(old, root)
    names = {e['script']: e['copy'] for e in old}
    names[PLOTS[TERRAN_WAY]['script']] = copy_name(PLOTS[TERRAN_WAY]['script'], slot)

    def again(plot_id, plot, e):
        way = plot_id in (HQ, TERRAN_WAY)
        return _entry(plot_id, plot, slot, root, None, e.get('module'), {s: n for s, n in names.items() if s != plot['script']}, e.get('set'),
                      e.get('keep'), e.get('before'), e.get('apart'), SHARES_WAY if way else e.get('shares'), True if way else None)
    return ([again(e['id'], plot_of(e), e) for e in old] +
            [again(TERRAN_WAY, PLOTS[TERRAN_WAY], {'module': start, 'apart': hq_apart(slot) or None})])


def alone_entry(e, root):
    """The headquarters plot's copy `e` of a slot whose other copies end (the place begins anew, the headquarters stays its company's):
    the same copy under its own name, whose steps the save holds, naming the stock scripts where it named the slot's others, as the
    copy of a start without a story does (own_hq_entry)."""
    if not e.get('links'):
        return e
    return _entry(e['id'], plot_of(e), e['slot'], root, e.get('faction'), e.get('module'), None, e.get('set'), e.get('keep'), e.get('before'),
                  e.get('apart'), e.get('shares'), e.get('carried'), e.get('turn'))


def kept_copies(slots):
    """The names of the copies a place keeps from before its player began anew (its company's headquarters): of another turn than the
    place's own. They go on from the save at every load, also while nobody sits in that place yet."""
    return {e['copy'] for slot in (slots or {}).values() for e in slot.get('plots') or () if e.get('turn') != slot.get('turn')}


def later_names(plots):
    """{a copy's first name: the name it has} of the copies made for a place that began anew. Our static scripts ask a player's copy by
    its first name (diplomacy's embassy, research, who brought the Terran station home): name_later gives them these."""
    return {copy_name(e['script'], e['slot']): e['copy'] for group in (plots or {}).values() for e in group if e.get('turn')}


def name_later(out, files, plots):
    """In the overlay folder `out`: those of `files` that ask a copy by its first name get the name it has; returns them. Each is written
    anew, never into the file it may share with another overlay (a hard link)."""
    names, changed = later_names(plots), []
    if not names:
        return changed
    asked = re.compile(rb'(?<!\w)(?:' + b'|'.join(re.escape(n.encode()) for n in sorted(names)) + rb')(?!\w)')
    for name in sorted(set(files)):
        path = Path(out) / name
        if not path.is_file():
            continue
        text = path.read_bytes()
        put = asked.sub(lambda m: names[m.group().decode()].encode(), text)
        if put != text:
            path.unlink()
            path.write_bytes(put)
            changed.append(name)
    return changed


FIRST_STEPS = ('instantly', 'signal', 'cancel')


def first_entry(plot_id, root):
    """Plot `plot_id` for player 1, whose plot is the stock script: the script's own cues that bring it to the plot's
    result (PLOTS[...]['first']), checked against this PC's game data. No game text: cue names only."""
    plot = PLOTS.get(plot_id)
    if plot is None or not plot.get('first'):
        known = ', '.join(sorted(k for k, v in PLOTS.items() if v.get('first')))
        raise PlotError(f"plot {plot_id!r} has no form for player 1, whose plot is the stock script (known: {known})")
    tree, _ = stock_tree(root, plot)
    names = {c.get('name') for c in tree.iter('cue')}
    missing = sorted(n for step in FIRST_STEPS for n in plot['first'].get(step, ()) if n not in names)
    if tree.get('name') != plot['script'] or missing:
        raise PlotError(f"{plot['file']}: not the script {plot['script']} with the cues {missing or ''}")
    return dict({'id': plot_id, 'script': plot['script']}, **{step: list(plot['first'].get(step, ())) for step in FIRST_STEPS})


def first_plots(data):
    """The checked 'first_plots' of a spec or a session: player 1's plots begun with their result, in the given order."""
    entries = (data or {}).get('first_plots') or []
    for e in entries:
        plot = PLOTS.get(e.get('id')) if isinstance(e, dict) else None
        if not (plot and plot.get('first') and e.get('script') == plot['script'] and
                all(e.get(step) == list(plot['first'].get(step, ())) for step in FIRST_STEPS)):
            raise PlotError(f'not a first plot entry: {e!r}')
    if len({e['script'] for e in entries}) != len(entries):
        raise PlotError('player 1: two plots of one script')
    return list(entries)


def check_entry(e):
    plot = plot_of(e)
    shares = isinstance(e, dict) and e.get('shares')
    ok = (plot is not None and type(e.get('slot')) is int and (1 if shares is True or (shares and e.get('carried')) else 2) <= e['slot'] <= 8 and
          e.get('carried') in (None, True) and (not e.get('carried') or shares == SHARES_WAY) and
          (shares is None or shares is True or shares == SHARES_WAY) and
          (not shares or ((e['id'] == HQ or (e['id'] == TERRAN_WAY and shares == SHARES_WAY)) and e.get('faction') is None)) and
          all(e.get(k) == plot[k] for k in ('extension', 'file', 'script', 'cue')) and
          turn_form(e.get('turn')) and not (e.get('turn') and (e.get('carried') or e['slot'] == 1)) and
          e.get('copy') == copy_name(plot['script'], e['slot'], e.get('turn')) and e.get('target') == target(e['id'], e['slot']) and
          e.get('faction') in (None, f"x4lan_player{e['slot']}") and
          (e.get('module') is None or (isinstance(e['module'], str) and START.fullmatch(e['module']))) and
          (not plot.get('follows') or e.get('module') == plot['follows']) and
          (e['id'] != STORY or e.get('module') is not None) and watch_form(e.get('watch')) and
          (e.get('set') is None or set_form(e['set'])) and (e.get('keep') is None or own_form(e['keep'])) and
          (e.get('before') is None or before_form(e['before'])) and
          (e.get('apart') is None or apart_form(e['apart'])) and (not plot.get('asks_start') or e.get('module') is not None) and
          re.fullmatch(r'[0-9a-f]{64}', e.get('sha256') or '') and isinstance(e.get('sources'), list) and e['sources'] and
          all(isinstance(x, list) and len(x) == 2 and isinstance(x[0], str) and (x[0] == 'base' or x[0] in STOCK_EXTENSIONS) and
              re.fullmatch(r'[0-9a-f]{64}', x[1] or '') for x in e['sources']))
    if ok:
        try:
            check_links(e.get('links'), plot['script'], e['slot'], e.get('turn'))
        except PlotError:
            ok = False
    if not ok:
        raise PlotError(f'not a plot copy entry: {e!r}')
    return e


def slot_plots(slots):
    """{slot: [entries]} of a spec's or a session's slots that run their own plot copies, in slot order."""
    found = {}
    for k, slot in sorted((slots or {}).items(), key=lambda item: int(item[0])):
        entries = [check_entry(e) for e in (slot.get('plots') or [])]
        if any(e['slot'] != int(k) for e in entries) or len({e['script'] for e in entries}) != len(entries):
            raise PlotError(f'slot {k}: its plot copies name another slot or one script twice')
        stories = [e for e in entries if e['id'] == STORY]
        if len(stories) > 1 or (stories and slot.get('story')):
            raise PlotError(f"slot {k}: its start's story both as the stock script and as a copy, or two of them")
        mine = {e['script'] for e in entries}
        if any(set(e.get('links') or {}) - mine for e in entries):
            raise PlotError(f'slot {k}: a copy links a script the slot has no copy of')
        if entries:
            found[int(k)] = entries
    return found


def all_plots(data):
    """{slot: [entries]} of a spec or a session, player 1's own copies too ('own_plots': one shared company, shared_hq_entry; he
    has no entry among the slots)."""
    found = slot_plots((data or {}).get('slots'))
    mine = [check_entry(e) for e in (data or {}).get('own_plots') or []]
    if any(e['slot'] != 1 or not e.get('shares') for e in mine) or len({e['script'] for e in mine}) != len(mine):
        raise PlotError(f'not copies of player 1: {mine!r}')
    return {1: mine, **found} if mine else found


def recipe_text(plots):
    """md-copies.json of an overlay: the entries of every slot (no game text)."""
    entries = [e for _, group in sorted(plots.items()) for e in group]
    return json.dumps({'format': RECIPE_FORMAT, 'copies': entries}, indent=1, sort_keys=True) + '\n'


def read_recipe(overlay):
    path = Path(overlay) / RECIPE
    if not path.is_file():
        return []
    data = json.loads(path.read_text(encoding='utf-8'))
    if not (isinstance(data, dict) and data.get('format') == RECIPE_FORMAT and isinstance(data.get('copies'), list)):
        raise PlotError(f'{path}: not a plot copy recipe')
    return [check_entry(e) for e in data['copies']]


def generate(entries, root):
    """{target path inside the extension: text} of the copies, made from this PC's game data; refuses game files or a
    result that are not the ones the session's recipe names (another game version, another set of DLCs, a mod that changes
    the plot, another launcher version)."""
    files = {}
    for e in entries:
        check_entry(e)
        plot = plot_of(e)
        tree, sources = stock_tree(root, plot)
        if sources != e['sources']:
            raise PlotError(f"{e['file']}: this PC's game files are not the session's (another game version or set of DLCs: "
                            f"{[x[0] for x in sources]} here, {[x[0] for x in e['sources']]} in the session)")
        made = copy_text(tree, e['script'], e['cue'], e['slot'], e.get('faction'), entry_sets(e, plot), e.get('module'), e.get('links'),
                         e.get('watch'), e.get('keep'), plot.get('given'), e.get('apart'), e.get('shares'), e.get('carried'), e.get('turn'))
        if sha256_text(made) != e['sha256']:
            raise PlotError(f"{e['file']}: the copy made on this PC is not the session's (another launcher version)")
        files[e['target']] = made
    return files


def watched(e, root):
    """An entry made before (no 'watch', or an older form of it) as it is made now, for a game continued from a save of
    its session (src/lockstep/launcher/milestone.py): the same copy with the cue that looks after its waiting steps
    (step_watch, form WATCH), and that copy's hash. Only when this PC's game data makes the entry's own copy (its
    sources, and its hash as it was made); else PlotError, and the continue keeps the entry as it was. An entry in form
    WATCH comes back unchanged."""
    check_entry(e)
    if e.get('watch') == WATCH:
        return e
    plot = plot_of(e)
    tree, sources = stock_tree(root, plot)
    if sources != e['sources']:
        raise PlotError(f"{e['file']}: this PC's game files are not the session's")
    args = (e['script'], e['cue'], e['slot'], e.get('faction'), entry_sets(e, plot), e.get('module'), e.get('links'))
    more = (e.get('keep'), plot.get('given'), e.get('apart'), e.get('shares'), e.get('carried'), e.get('turn'))
    if sha256_text(copy_text(tree, *args, e.get('watch'), *more)) != e['sha256']:
        raise PlotError(f"{e['file']}: the session's copy was made by another launcher version")
    tree, _ = stock_tree(root, plot)
    out = dict(e, watch=WATCH)
    out['sha256'] = sha256_text(copy_text(tree, *args, WATCH, *more))
    return out


def write(files, extension_dir):
    """Write generate()'s files into a composed client extension (never over a file)."""
    for name, text in sorted(files.items()):
        path = Path(extension_dir) / name
        if path.exists():
            raise PlotError(f'{path} exists; a plot copy never replaces a file')
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode('utf-8'))
    return sorted(files)


def held_report(entries, root):
    """held_objects() of a session's copies (entries: its recipe), as lines: copy, kind, cue, object, origin, guard; the
    unguarded ones marked '!'."""
    files = generate(entries, root)
    copied = {e['script'] for e in entries}
    lines = []
    for e in entries:
        tree = ET.fromstring(files[e['target']].split('-->', 1)[1])
        rows = held_objects(tree, copied)
        loose = set(unguarded(rows))
        lines += [f"{'!' if r in loose else ' '} {e['copy']} {r.kind} {r.cue} {r.what} {r.origin} {r.guard or '-'}" for r in rows]
    return lines


def main(argv=None):
    import argparse
    ap = argparse.ArgumentParser(description='Story copies per player (made by the launcher on each PC).')
    sub = ap.add_subparsers(dest='command', required=True)
    held = sub.add_parser('held', help="what a session's copies hold of objects, and which the step watch looks after "
                                       "('!': nothing does)")
    held.add_argument('overlay', type=Path, help="the session's play overlay (its md-copies.json)")
    held.add_argument('--gamedata', type=Path, required=True, help="this PC's unpacked game data (the launcher's cache)")
    args = ap.parse_args(argv)
    try:
        print('\n'.join(held_report(read_recipe(args.overlay), args.gamedata)))
    except PlotError as error:
        raise SystemExit(f'plot copies: {error}') from None


if __name__ == '__main__':
    main()
