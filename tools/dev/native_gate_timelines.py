"""Timelines rewards per player (native_gate_timelines, ON BY DEFAULT): our own MD for X4's main-game Timelines rewards.

X4 9.00 gives the main game rewards for Timelines scenarios a profile has finished (userdata.xml keys
<scenario>_best_rating, src/lockstep/launcher/timelines.py): an abandoned ship per scenario in a fixed sector
(md Story_Research_Abandoned_Ships: claim it and get 5 paint mods, the ship's research and its blueprints), a lockbox for
the Khaak battle, and sectors that open (md Setup_DLC_Timelines: President's End, the M0 sectors, the epilogue). Those
are static cues of one game for one profile. In a session nobody's profile reaches X4 (the gate's userdata view keeps
the Timelines keys out of the canonical store, session/userdata.h), so X4's own cues never fire; this gives every
player what X4 would give that player in single player:

- the player's own launcher reads its own ratings (timelines.py) and the probe (native_gate_timelines.lua) tells the
  session at the start, or after a join's handover: SignalObject(galaxy, 'x4lan_timelines', id, {slot*100 +
  faction, A, B, epoch}) (A, B: the twelve ratings as decimal digits) through the UI replay's events family, so every client runs it at one tick;
- X4LAN_Timelines (shared) keeps the records per identity (id: the chat name's key, or the slot for a player without a
  name) and opens X4's own world unlocks with force_cue when ANY player's table has them (no copied actions);
- X4LAN_TimelinesP<k> (slot k's by its name: gate.mpp_first, so its frames run as player k on every client, across a
  continue and a hot join) spawns player k's own ABANDONED copy of each reward it is entitled to (ownerless, at a safe
  position near X4's place, held at 33..66 % hull as X4 holds it), watches only its own copies and, when one goes to
  player k's faction, gives player k's rewards: 5 paint mods to player k, the limited blueprint key of a racer, the
  research (visible once player k's faction has its headquarters' research) and the blueprints when it is researched.
  Its notifications are shown on client k only (presentation/ui/menus/md_presentation.h: an owned frame's show_notification).

Who gets a copy's rewards: the copy's own player, when the copy goes to that player's faction. X4's cue is
event_object_changed_owner owner=faction.player: the reward comes when the player's faction gets the ship, whoever
boarded it. Coop: one faction, so any player's claim of player k's copy rewards player k (the ship is the company's
either way). Factions: another company that takes player k's copy gets the ship and no reward, as an NPC capture in
X4; player k is rewarded if its company takes the copy later.

No duplicates: a record per identity remembers the copies made (and claimed, researched); a re-announce (a continued
game, a hot join) spawns only what that identity has no copy of and watches its copies again from its slot's script.
Two players with the same identity in one session (the same chat name): the second gets its own records under
$d<slot><epoch> (epoch: the session's token digest), never the first one's.

Two copies in one place: every entitled player has its own, and all of them were asked for at X4's one place, so X4 put
them 25 m to 1.3 km apart (players, 24 Dec: 'two abandoned Xenon H in one spot'). Slot k's stands (k-1) * APART beside it.
A session begun from a single-player save: X4's own script made its ship there before the session came (its cue is
complete; so it is after a custom start with the Timelines story done), and keeps its claim and its reward. Slot 1's record takes that reward over as X4's
('x4', nothing made and nothing watched), once in a game, so a ship already made or claimed never comes twice.

The data below names X4's macros, sectors, wares and text ids, nothing of Egosoft's script text. Generated into every
overlay (ship(out)); the tests read it.
"""
from pathlib import Path


SLOTS = tuple(range(1, 9))
# The wire's order of the ratings (src/lockstep/launcher/timelines.py KEYS, native_gate_timelines.lua M.KEYS).
KEYS = ('protect_object', 'dragonfyre', 'race_1', 'race_2', 'race_3', 'escort_1', 'waveattack_antigone', 'tharkas_cascade',
        'khaak_boss_battle', 'presidents_end_1', 'm0_boss_battle', 'hub_a6s4')
FACTIONS = 16           # x4lan_player1..16 (src/lockstep/base/libraries/factions.xml); 0 is the player faction
PAINT_MODS = 5          # what X4 puts into the player's inventory on a claim
APART = 4000            # m between two slots' copies of one reward, along the sector's x axis
# X4's own cues that make these rewards in single player: complete only where X4 made them (its conditions read the
# player's profile, which no session gives it).
STOCK_SHIPS, STOCK_CACHE = 'md.Story_Research_Abandoned_Ships', 'md.Setup_DLC_Timelines.Khaak_Boss_Battle_Reward'
STOCK = dict(cutlass='Cutlass_Setup', odachi='Odachi_Setup', sapporo='Sapporo_Setup', elite_sport='Elite_Sport_Setup',
             kestrel_sport='Kestrel_Sport_Setup', theseus_sport='Theseus_Sport_Setup', xenon_f='XenonF_Setup',
             xenon_b='XenonB_Setup', xenon_h='XenonH_Setup')

# The ships (story_research_abandoned_ships.xml, X4 9.00): id, rating key, sector macro, X4's place (m), ship macro,
# loadout ('level' with the loadout faction and level, or 'ref' with a named loadout), paint mod, limited blueprint key,
# research ware (None: no research), blueprints.
SHIPS = (
    dict(id='cutlass', key='protect_object', sector='cluster_31_sector001_macro', pos=(-170000, 10000, -280000),
         macro='ship_ter_s_fighter_04_a_macro', loadout=('level', 'terran', '0.5'), paint='paintmod_0130', limited=None,
         research='research_ship_ter_s_fighter_01',
         blueprints=('ship_ter_s_fighter_04_a', 'shield_ter_s_virtual_01_mk1', 'engine_ter_s_virtual_01_mk1',
                     'weapon_ter_s_laser_02_mk1')),
    dict(id='odachi', key='dragonfyre', sector='cluster_48_sector001_macro', pos=(60000, -32000, 275000),
         macro='ship_ter_m_corvette_02_a_macro', loadout=('level', 'terran', '0.7'), paint='paintmod_0161', limited=None,
         research='research_ship_ter_m_corvette_01',
         blueprints=('ship_ter_m_corvette_02_a', 'shield_ter_m_virtual_01_mk1', 'shield_ter_m_virtual_01_mk2',
                     'shield_ter_m_virtual_01_mk3', 'engine_ter_m_virtual_01_mk1', 'weapon_ter_m_laser_02_mk1',
                     'turret_ter_m_laser_03_mk1')),
    dict(id='sapporo', key='dragonfyre', sector='cluster_715_sector001_macro', pos=(-75797, 1571, -178854),
         macro='ship_ter_l_flagship_01_a_macro', loadout=('ref', 'timelines_sandbox_ter_l'), paint='paintmod_0184',
         limited=None, research='research_ship_ter_l_flagship_01', guard='ship_kha_l_destroyer_01_a_macro',
         blueprints=('ship_ter_l_flagship_01_a', 'shield_ter_l_standard_02_mk1', 'shield_ter_l_standard_02_mk2',
                     'shield_ter_l_standard_02_mk3', 'shield_ter_m_standard_04_mk1', 'shield_ter_m_standard_04_mk2',
                     'shield_ter_m_standard_04_mk3', 'engine_ter_l_allround_02_mk1', 'turret_ter_m_laser_04_mk1',
                     'weapon_ter_l_flagship_01_mk1', 'missile_flagship_heavy_mk1', 'missile_flagship_light_mk1')),
    dict(id='elite_sport', key='race_1', sector='cluster_713_sector001_macro', pos=(65000, 5000, 175000),
         macro='ship_arg_s_racer_01_a_macro', loadout=('ref', 'scenario_race_elite'), paint='paintmod_0188',
         limited='limited_blueprint_ship_arg_s_racer_01_a', research='research_ship_arg_s_racing_01',
         blueprints=('ship_arg_s_racer_01_a', 'engine_arg_s_racer_01_mk1', 'shield_arg_s_racer_01_mk1')),
    dict(id='kestrel_sport', key='race_3', sector='cluster_714_sector001_macro', pos=(-376443, 0, -111843),
         macro='ship_tel_s_racer_01_a_macro', loadout=('ref', 'scenario_race_kestrel'), paint='paintmod_0144',
         limited='limited_blueprint_ship_tel_s_racer_01_a', research='research_ship_tel_s_racing_01',
         blueprints=('ship_tel_s_racer_01_a', 'engine_tel_s_racer_01_mk1', 'shield_tel_s_racer_01_mk1')),
    dict(id='theseus_sport', key='race_2', sector='cluster_710_sector001_macro', pos=(378925, 1111, -20853),
         macro='ship_par_s_racer_01_a_macro', loadout=('ref', 'scenario_race_theseus'), paint='paintmod_0172',
         limited='limited_blueprint_ship_par_s_racer_01_a', research='research_ship_par_s_racing_01',
         blueprints=('ship_par_s_racer_01_a', 'engine_par_s_racer_01_mk1', 'shield_par_s_racer_01_mk1')),
    dict(id='xenon_f', key='escort_1', sector='cluster_04_sector001_macro', pos=(-60000, -15000, 115000),
         macro='ship_xen_s_heavyfighter_01_a_macro', loadout=('level', 'xenon', None), paint='paintmod_0153', limited=None,
         research=None, blueprints=()),
    dict(id='xenon_b', key='waveattack_antigone', sector='cluster_28_sector001_macro', pos=(-160000, 42000, 175000),
         macro='ship_xen_m_corvette_01_a_macro', loadout=('level', 'xenon', None), paint='paintmod_0158', limited=None,
         research=None, blueprints=()),
    dict(id='xenon_h', key='tharkas_cascade', sector='cluster_32_sector001_macro', pos=(-105000, 0, -78000),
         macro='ship_xen_l_terraformer_01_a_macro', loadout=('level', 'xenon', None), paint='paintmod_0150', limited=None,
         research=None, blueprints=()),
)
# The Khaak battle's cache (setup_dlc_timelines.xml Khaak_Boss_Battle_Reward): a wreck and a lockbox in Black Hole Sun IV.
CACHE = dict(id='khaak_cache', key='khaak_boss_battle', sector='cluster_06_sector002_macro', pos=(-66000, 0, -110000),
             wreck='env_debris_debris_l_02_container_macro', lockbox='sm_gen_lockbox_special_01_macro',
             cargo=(('inv_seminar_piloting_4', 2), ('inv_seminar_management_4', 2), ('inv_kyondevice_03', 1)))
# X4's own world unlocks (md.Setup_DLC_Timelines), forced once when any player's table has the key at the rating:
# (name, the cue, keys, minimum rating). The racing trophy is a trophy in the headquarters' office (the shared one).
WORLD = (('presidents_end', 'Timelines_States', 'PresidentsEnd_Unlock', ('presidents_end_1',), 1),
         ('m0_sectors', 'Timelines_States', 'M0Battle_Unlock', ('m0_boss_battle',), 1),
         ('epilogue', 'Timelines_States', 'Epilogue_Unlock', ('hub_a6s4',), 1),
         ('racing_trophy', None, 'Setup_Racing_Trophy', ('race_1', 'race_2', 'race_3'), 5))
# X4's texts (pages 30005, 30600): the claim mail's title and text ($RESEARCH$ = the ship's name), the cache's, and the
# unlock list's heading and its ship / sector / cache line heads.
TEXT_CLAIM_TITLE, TEXT_CLAIM, TEXT_CACHE_TITLE, TEXT_CACHE = '{30005,14200}', '{30005,14210}', '{30005,14400}', '{30005,14410}'
TEXT_UNLOCKS, TEXT_SHIP, TEXT_SECTOR, TEXT_ITEM = '{30600,1301}', '{30600,1113}', '{30600,1114}', '{30600,1115}'
NOTICE_LINES = 8   # X4 shows no more lines in one notification and writes an error (a player with every reward has ten and a title)


def digit(key):
    """The MD expression of a rating in the announce's list: [slot*100+faction, A, B, epoch]; A holds the first six
    ratings as decimal digits (the first the highest), B the last six."""
    i = KEYS.index(key)
    value, power = ('$P.{2}', 5 - i) if i < 6 else ('$P.{3}', 11 - i)
    if power == 0:
        return f'(({value})i - (({value}) / 10)i * 10)'
    return f'((({value}) / {10 ** power})i - (({value}) / {10 ** (power + 1)})i * 10)'


def rating(key, rec='$Rec'):
    """A record's rating of key (the record keeps the ratings as a list in KEYS order)."""
    return f'@{rec}.$r.{{{KEYS.index(key) + 1}}}'


def rid(reward_id):
    """A reward's key in the records' tables ('$cutlass': a table key MD also reads as $Rec.$ships.$cutlass)."""
    return f"'${reward_id}'"


def header(name, comment):
    return (f'<?xml version="1.0" encoding="utf-8"?>\n<!-- {comment} -->\n'
            f'<mdscript name="{name}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" '
            f'xsi:noNamespaceSchemaLocation="md.xsd">\n <cues>\n')


FOOTER = ' </cues>\n</mdscript>\n'


def row(text, args, indent):
    """A debug row: '[X4LAN] <text>' with the args (MD expressions) for its %s."""
    return f'{" " * indent}<debug_text text="\'[X4LAN] {text}\'.[{args}]" filter="general"/>'


def research_open(k):
    """MD: slot k's (2..N) own headquarters research is open. With its own copy of the headquarters plot
    (native_gate_plot_copies.py: X4Ep1_Mentor_Subscriptions_P<k>, made by x4ls new-session --plot) that copy's research
    unlock; without one (a hosted session: nobody makes a copy there) the game's research unlock, the stock plot's: it
    is what opens slot k's research menu too (X4's CanResearch asks the one player entity the stock plot unlocks). The
    owner's 19 Dec request (research rewards of a Timelines ship): before this, a slot without a copy never had its
    research open here, and its claimed ship's research never showed in its list."""
    own = f'@md.X4Ep1_Mentor_Subscriptions_P{k}.UnlockResearch'
    # (one shared company in which every player has a copy: research is the one of X4's own script, plot_copies.share_way)
    return (f'({own}.state == cuestate.complete or ((not {own} or @md.X4Ep1_Mentor_Subscriptions.Start.$X4LAN_Copies) and '
            'md.X4Ep1_Mentor_Subscriptions.UnlockResearch.state == cuestate.complete))')


def faction_chain(var, src, indent):
    pad = ' ' * indent
    rows = [f'{pad}<set_value name="{var}" exact="faction.player"/>']
    for f in range(1, FACTIONS + 1):
        rows.append(f'{pad}<do_if value="{src} == {f}"><set_value name="{var}" exact="faction.x4lan_player{f}"/></do_if>')
    return '\n'.join(rows)


def world_unlock(name, cue, keys, least):
    path = f'md.Setup_DLC_Timelines.{cue}'
    have = ' or '.join(f'$r.{{{KEYS.index(k) + 1}}} ge {least}' for k in keys)
    return f"""         <do_if value="({have}) and not State.$World.{{'${name}'}}?">
          <do_if value="@{path}.state == cuestate.waiting">
           <force_cue cue="{path}"/>
           <set_value name="State.$World.{{'${name}'}}" exact="$Slot"/>
{row(f'TIMELINES_WORLD unlock={name} by=%s id=%s time=%s', '$Slot, $Id, player.age', 11)}
          </do_if>
          <do_elseif value="@{path}.state == cuestate.complete">
           <set_value name="State.$World.{{'${name}'}}" exact="0"/>
{row(f'TIMELINES_WORLD unlock={name} by=x4 id=%s time=%s', '$Id, player.age', 11)}
          </do_elseif>
          <do_else>
{row(f'TIMELINES_WORLD unlock={name} absent id=%s time=%s', '$Id, player.age', 11)}
          </do_else>
         </do_if>"""


def shared_md():
    """md/x4lan_timelines.xml: the records per identity and the world unlocks."""
    world = '\n'.join(world_unlock(name, cue, keys, least) for name, _parent, cue, keys, least in WORLD)
    begin = '\n'.join(f'         <do_if value="$Slot == {k}"><signal_cue_instantly cue="md.X4LAN_TimelinesP{k}.Begin" '
                      f'param="$Id"/></do_if>' for k in SLOTS)
    ratings = '\n'.join(f'       <append_to_list name="$r" exact="{digit(k)}"/>' for k in KEYS)
    return header('X4LAN_Timelines', "Timelines rewards per player (tools/dev/native_gate_timelines.py): the records "
                  "per identity and X4's own world unlocks. Our own text.") + f"""  <cue name="State" namespace="this" mapeditor="false">
   <actions>
    <set_value name="$Records" exact="table[]"/>
    <set_value name="$Holders" exact="table[]"/>
    <set_value name="$Epoch" exact="''"/>
    <set_value name="$World" exact="table[]"/>
   </actions>
   <cues>
    <!-- A player's announce: its own Timelines progress, sent by its own client (native_gate_timelines.lua) through the
         UI replay's events family, so every client runs it at the same tick: event.param2 the identity, event.param3
         [slot*100 + faction (0 the player faction, n x4lan_player<n>), A, B, the session's epoch]: A and B hold the
         ratings in KEYS order as six decimal digits each (0..9), the first rating the highest digit of A. -->
    <cue name="Announce" instantiate="true" namespace="this">
     <conditions>
      <event_object_signalled object="player.galaxy" param="'x4lan_timelines'"/>
     </conditions>
     <actions>
      <set_value name="$Id" exact="event.param2"/>
      <set_value name="$P" exact="event.param3"/>
      <set_value name="$Valid" exact="(typeof $Id).isstring and typeof $P == datatype.list and @$P.count == 4"/>
      <do_if value="$Valid">
       <set_value name="$Valid" exact="(typeof $P.{{1}}).isnumeric and (typeof $P.{{2}}).isnumeric and (typeof $P.{{3}}).isnumeric and (typeof $P.{{4}}).isstring"/>
      </do_if>
      <create_list name="$r"/>
      <do_if value="$Valid">
       <set_value name="$Slot" exact="(($P.{{1}}) / 100)i"/>
       <set_value name="$Faction" exact="($P.{{1}})i - $Slot * 100"/>
       <set_value name="$Valid" exact="$Slot ge 1 and $Slot le {len(SLOTS)} and $Faction ge 0 and $Faction le {FACTIONS} and $P.{{2}} ge 0 and $P.{{2}} le 999999 and $P.{{3}} ge 0 and $P.{{3}} le 999999"/>
      </do_if>
      <do_if value="$Valid">
{ratings}
      </do_if>
      <do_if value="not $Valid">
{row('TIMELINES_ANNOUNCE refused id=%s param=%s time=%s', '$Id, $P, player.age', 7)}
      </do_if>
      <do_else>
       <!-- One session (its epoch: a digest of its token) holds an identity for one slot: another slot with the same
            identity (two players with one chat name) gets records of its own, never the first one's. -->
       <!-- MD table keys of text start with '$': the records are kept under '$' + the identity. -->
       <set_value name="$Id" exact="'$' + $Id"/>
       <do_if value="$P.{{4}} != State.$Epoch">
        <set_value name="State.$Epoch" exact="$P.{{4}}"/>
        <set_value name="State.$Holders" exact="table[]"/>
       </do_if>
       <do_if value="State.$Holders.{{$Id}}? and State.$Holders.{{$Id}} != $Slot">
{row('TIMELINES_ANNOUNCE duplicate id=%s slot=%s holder=%s time=%s', '$Id, $Slot, State.$Holders.{$Id}, player.age', 8)}
        <set_value name="$Id" exact="'$d' + $Slot + $P.{{4}}"/>
       </do_if>
       <set_value name="State.$Holders.{{$Id}}" exact="$Slot"/>
       <do_if value="not State.$Records.{{$Id}}?">
        <set_value name="State.$Records.{{$Id}}" exact="table[$ships = table[], $claimed = table[], $researched = table[], $guarded = table[]]"/>
       </do_if>
       <set_value name="$Rec" exact="State.$Records.{{$Id}}"/>
       <set_value name="$Rec.$r" exact="$r"/>
       <set_value name="$Rec.$slot" exact="$Slot"/>
       <set_value name="$Rec.$faction" exact="$Faction"/>
{row('TIMELINES_ANNOUNCE slot=%s id=%s faction=%s ratings=%s time=%s', '$Slot, $Id, $Faction, $r, player.age', 7)}
       <do_if value="true">
{world}
{begin}
       </do_if>
      </do_else>
     </actions>
    </cue>
    <!-- Test only (native_gate_timelines_test_claim; every client raises it at the same tick): slot k's copy of a reward
         goes to slot k's faction, as a claim would, so P<k>'s claim rule and rewards run. -->
    <cue name="TestClaim" instantiate="true" namespace="this">
     <conditions>
      <event_ui_triggered screen="'X4LAN_Timelines'" control="'TestClaim'"/>
     </conditions>
     <actions>
      <set_value name="$Done" exact="false"/>
      <do_for_each name="$Id" valuename="$Rec" in="State.$Records">
       <do_if value="not $Done and $Rec.$slot == @event.param3.$slot and @$Rec.$ships.{{@event.param3.$reward}}.exists">
        <set_value name="$Ship" exact="$Rec.$ships.{{event.param3.$reward}}"/>
{faction_chain('$F', '$Rec.$faction', 8)}
        <set_owner object="$Ship" faction="$F"/>
        <set_value name="$Done" exact="true"/>
{row('TIMELINES_TEST_CLAIM slot=%s id=%s reward=%s ship=%s owner=%s time=%s', '$Rec.$slot, $Id, event.param3.$reward, $Ship.idcode, $Ship.owner, player.age', 8)}
       </do_if>
      </do_for_each>
      <do_if value="not $Done">
{row('TIMELINES_TEST_CLAIM refused param=%s time=%s', 'event.param3, player.age', 7)}
      </do_if>
     </actions>
    </cue>
   </cues>
  </cue>
""" + FOOTER


def stock_cue(reward_id):
    """X4's own cue that makes this reward in single player."""
    return STOCK_CACHE if reward_id == CACHE['id'] else f'{STOCK_SHIPS}.{STOCK[reward_id]}'


def stock_kept(k):
    """Actions of P1.Begin, before its copies: a reward X4's own script has made in this game stays X4's (a session begun
    from a single-player save). The first slot 1 record takes it over, as made, claimed and researched."""
    if k != 1:
        return ''
    state = 'md.X4LAN_Timelines.State.$Stock'
    rows = [f'      <do_if value="not {state}?"><set_value name="{state}" exact="table[]"/></do_if>']
    for reward in [s['id'] for s in SHIPS] + [CACHE['id']]:
        rows.append(f"""      <do_if value="@{stock_cue(reward)}.state == cuestate.complete and not {state}.{{{rid(reward)}}}?">
       <set_value name="{state}.{{{rid(reward)}}}" exact="$Id"/>
       <do_if value="not $Rec.$ships.{{{rid(reward)}}}?">
        <set_value name="$Rec.$ships.{{{rid(reward)}}}" exact="'x4'"/>
        <set_value name="$Rec.$claimed.{{{rid(reward)}}}" exact="player.age"/>
        <set_value name="$Rec.$researched.{{{rid(reward)}}}" exact="player.age"/>
{row(f"TIMELINES_KEPT slot={k} id=%s reward={reward} by=x4 time=%s", '$Id, player.age', 8)}
       </do_if>
      </do_if>""")
    return '\n'.join(rows) + '\n'


def ship_spawn(s, k):
    """Actions of P<k>.Begin that make slot k's copy of ship s, once per identity (X4's Create_Abandoned_Ship: ownerless,
    without a pilot, its paint, a safe position near X4's place, a random yaw and roll, held at 33..66 % hull)."""
    x, y, z = s['pos']
    x += (k - 1) * APART
    if s['loadout'][0] == 'ref':
        loadout = f'<loadout ref="\'{s["loadout"][1]}\'"/>'
    else:
        level = s['loadout'][2] if s['loadout'][2] is not None else 'null'
        loadout = f'<loadout><level faction="faction.{s["loadout"][1]}" exact="{level}"/></loadout>'
    return f"""      <do_if value="{rating(s['key'])} ge 1 and not $Rec.$ships.{{{rid(s['id'])}}}?">
       <find_sector name="$Sector" macro="macro.{s['sector']}"/>
       <do_if value="@$Sector.exists and @macro.{s['macro']}">
        <get_safe_pos sector="$Sector" x="{x}m" y="{y}m" z="{z}m" result="$Pos"/>
        <create_ship name="$Ship" macro="macro.{s['macro']}" sector="$Sector">
         <owner exact="faction.ownerless"/>
         {loadout}
         <paint ware="ware.{s['paint']}"/>
         <pilot actor="null"/>
         <safepos value="$Pos"/>
         <rotation yaw="[-90deg,90deg].randominrange" roll="[-8deg,8deg].randominrange"/>
        </create_ship>
        <do_if value="@$Ship.exists">
         <set_value name="$Hull" min="33" max="66"/>
         <set_object_hull object="$Ship" exact="$Hull"/>
         <run_actions ref="md.LIB_Generic.RequestObjectInvincibility">
          <param name="Object" value="$Ship"/>
          <param name="RequesterCue" value="Slot"/>
          <param name="MinHull" value="$Hull"/>
          <param name="AllowCapturable" value="true"/>
         </run_actions>
         <add_to_group groupname="global.$IgnoredAbandonedShips" object="$Ship"/>
         <set_value name="$Rec.$ships.{{{rid(s['id'])}}}" exact="$Ship"/>
         <append_to_list name="$New" exact="{TEXT_SHIP} + ' ' + $Ship.name + ' (' + $Sector.knownname + ')'"/>
{row(f"TIMELINES_SPAWN slot=%s id=%s reward={s['id']} ship=%s sector=%s pos=%s time=%s", '$Slot, $Id, $Ship.idcode, $Sector.macro.id, $Ship.position, player.age', 9)}
        </do_if>
       </do_if>
       <do_else>
{row(f"TIMELINES_SPAWN slot=%s id=%s reward={s['id']} absent time=%s", '$Slot, $Id, player.age', 8)}
       </do_else>
      </do_if>"""


def cache_spawn(c, k):
    """The Khaak battle's cache for slot k (X4's Khaak_Boss_Battle_Reward: a wreck and a held lockbox with its wares)."""
    x, y, z = c['pos']
    x += (k - 1) * APART
    cargo = '\n'.join(f'         <add_cargo object="$Box" ware="ware.{w}" exact="{n}"/>' for w, n in c['cargo'])
    return f"""      <do_if value="{rating(c['key'])} ge 1 and not $Rec.$ships.{{{rid(c['id'])}}}?">
       <find_sector name="$Sector" macro="macro.{c['sector']}"/>
       <do_if value="@$Sector.exists">
        <get_safe_pos sector="$Sector" x="{x}m" y="{y}m" z="{z}m" radius="300m" result="$Pos"/>
        <create_object name="$Wreck" macro="macro.{c['wreck']}" sector="$Sector" owner="faction.ownerless" spinning="false">
         <position value="$Pos"/>
         <rotation yaw="0deg" pitch="0deg" roll="0deg"/>
        </create_object>
        <create_lockbox name="$Box" macro="macro.{c['lockbox']}" sector="$Sector" owner="faction.ownerless">
         <safepos value="$Pos" max="300m"/>
        </create_lockbox>
        <do_if value="@$Box.exists">
         <set_object_min_hull object="$Box" exact="100"/>
{cargo}
         <set_value name="$Rec.$ships.{{{rid(c['id'])}}}" exact="$Box"/>
         <append_to_list name="$New" exact="{TEXT_ITEM} + ' ' + $Sector.knownname"/>
{row(f"TIMELINES_SPAWN slot=%s id=%s reward={c['id']} ship=%s sector=%s pos=%s time=%s", '$Slot, $Id, $Box, $Sector.macro.id, $Box.position, player.age', 9)}
        </do_if>
       </do_if>
      </do_if>"""


def claim_actions():
    """P<k>.Claimed: the claimed reward's own actions (one branch per ship). The mail 'Ship database transferred' belongs
    to a ship that opens a research, as in X4: a Xenon ship's claim says nothing."""
    rows = []
    for s in SHIPS:
        limited = f'\n          <set_userdata name="\'{s["limited"]}\'" value="1" signed="true"/>' if s['limited'] else ''
        research = f'\n          <signal_cue_instantly cue="Research" param="$Reward"/>' if s['research'] else ''
        mail = f"""
          <substitute_text text="$Text" source="{TEXT_CLAIM}">
           <replace string="'$RESEARCH$'" with="event.object.name"/>
          </substitute_text>
          <show_notification text="[{TEXT_CLAIM_TITLE}, $Text]" sound="notification_generic"/>""" if s['research'] else ''
        rows.append(f"""         <do_if value="$Reward == {rid(s['id'])}">{limited}
          <add_inventory entity="player.entity" ware="ware.{s['paint']}" exact="{PAINT_MODS}"/>{research}{mail}
         </do_if>""")
    return '\n'.join(rows)


def research_select():
    rows = []
    for s in SHIPS:
        if not s['research']:
            continue
        bp = ', '.join(f'ware.{w}' for w in s['blueprints'])
        rows.append(f"""        <do_if value="$Reward == {rid(s['id'])}">
         <set_value name="$Item" exact="'{s['research']}'"/>
         <set_value name="$Ware" exact="ware.{s['research']}"/>
         <set_value name="$Blueprints" exact="[{bp}]"/>
        </do_if>""")
    return '\n'.join(rows)


def guard_ids():
    return [s['id'] for s in SHIPS if s.get('guard')]


def guard_select():
    return '\n'.join(f"""        <do_if value="$Reward == {rid(s['id'])}"><set_value name="$GuardMacro" exact="macro.{s['guard']}"/></do_if>"""
                     for s in SHIPS if s.get('guard'))


def slot_md(k):
    """md/x4lan_timelines_p<k>.xml: player k's copies, their claims and rewards. Every frame of it is slot k's (the probe
    names the script with gate.mpp_first('X4LAN_TimelinesP<k>', k) before the first tick)."""
    release = '\n'.join(f'      <signal_cue_instantly cue="md.X4LAN_TimelinesP{j}.Release" param="$Id"/>' for j in SLOTS if j != k)
    spawns = stock_kept(k) + '\n'.join(ship_spawn(s, k) for s in SHIPS) + '\n' + cache_spawn(CACHE, k)
    # Player k's faction's headquarters research: the shared one (coop, and player 1's in factions mode), else player k's
    # own (research_open: its own copy of the headquarters plot, or the game's research when it has none).
    hq = 'md.X4Ep1_Mentor_Subscriptions.UnlockResearch.state == cuestate.complete and Begin.$Faction == faction.player'
    if k > 1:
        hq = f'({hq}) or {research_open(k)}'
    guards = ' or '.join(f'$Reward == {rid(g)}' for g in guard_ids()) or 'false'
    return header(f'X4LAN_TimelinesP{k}', f"Player {k}'s Timelines rewards (tools/dev/native_gate_timelines.py slot_md). "
                  f"Its frames are slot {k}'s by the script's name: player.entity is player {k}, and its notifications "
                  f"show on client {k} only. Our own text.") + f"""  <cue name="Slot" namespace="this" mapeditor="false">
   <actions>
    <set_value name="$Watching" exact="table[]"/>
   </actions>
   <cues>
    <!-- Another slot's script began this identity's watch (a continued game or a join moved the player): let go here. -->
    <cue name="Release" instantiate="true" namespace="this">
     <conditions>
      <event_cue_signalled/>
     </conditions>
     <actions>
      <do_if value="Slot.$Watching.{{event.param}}?">
       <do_if value="@Slot.$Watching.{{event.param}}.exists">
        <cancel_cue cue="Slot.$Watching.{{event.param}}"/>
{row(f'TIMELINES_RELEASE slot={k} id=%s time=%s', 'event.param, player.age', 8)}
       </do_if>
       <remove_value name="Slot.$Watching.{{event.param}}"/>
      </do_if>
     </actions>
    </cue>
    <!-- X4LAN_Timelines.Announce for slot {k}: make what this identity lacks, then watch its copies. -->
    <cue name="Begin" instantiate="true" namespace="this">
     <conditions>
      <event_cue_signalled/>
     </conditions>
     <actions>
      <set_value name="$Id" exact="event.param"/>
      <set_value name="$Slot" exact="{k}"/>
      <set_value name="$Rec" exact="md.X4LAN_Timelines.State.$Records.{{$Id}}"/>
{release}
      <do_if value="@Slot.$Watching.{{$Id}}.exists">
       <cancel_cue cue="Slot.$Watching.{{$Id}}"/>
      </do_if>
      <set_value name="Slot.$Watching.{{$Id}}" exact="this"/>
{faction_chain('$Faction', '$Rec.$faction', 6)}
      <create_list name="$New"/>
{spawns}
      <create_group groupname="$Unclaimed"/>
      <create_group groupname="$Boxes"/>
      <do_for_each name="$Reward" valuename="$Thing" in="$Rec.$ships">
       <do_if value="@$Thing.exists and not $Rec.$claimed.{{$Reward}}?">
        <do_if value="$Reward == {rid(CACHE['id'])}"><add_to_group groupname="$Boxes" object="$Thing"/></do_if>
        <do_else><add_to_group groupname="$Unclaimed" object="$Thing"/></do_else>
       </do_if>
      </do_for_each>
{row(f'TIMELINES_BEGIN slot={k} id=%s new=%s watched=%s boxes=%s faction=%s time=%s', '$Id, $New.count, $Unclaimed.count, $Boxes.count, $Faction, player.age', 6)}
      <do_if value="$New.count gt 0">
       <set_value name="$Lines" exact="[{TEXT_UNLOCKS}]"/>
       <do_for_each name="$Line" in="$New">
        <append_to_list name="$Lines" exact="$Line"/>
        <do_if value="$Lines.count == {NOTICE_LINES}">
         <show_notification text="$Lines" sound="notification_generic"/>
         <set_value name="$Lines" exact="[{TEXT_UNLOCKS}]"/>
        </do_if>
       </do_for_each>
       <do_if value="$Lines.count gt 1"><show_notification text="$Lines" sound="notification_generic"/></do_if>
      </do_if>
     </actions>
     <cues>
      <!-- X4's claim rule: the copy goes to this player's faction (coop: the shared one; factions: its own company). -->
      <cue name="Claimed" instantiate="true">
       <conditions>
        <event_object_changed_owner group="$Unclaimed" owner="$Faction"/>
       </conditions>
       <actions>
        <set_value name="$Reward" exact="null"/>
        <do_for_each name="$Key" valuename="$Thing" in="$Rec.$ships">
         <do_if value="$Thing == event.object"><set_value name="$Reward" exact="$Key"/></do_if>
        </do_for_each>
        <remove_from_group group="$Unclaimed" object="event.object"/>
        <do_if value="$Reward != null and not $Rec.$claimed.{{$Reward}}?">
         <set_value name="$Rec.$claimed.{{$Reward}}" exact="player.age"/>
         <run_actions ref="md.LIB_Generic.RequestObjectVulnerability">
          <param name="Object" value="event.object"/>
          <param name="RequesterCue" value="Slot"/>
         </run_actions>
{claim_actions()}
{row(f'TIMELINES_CLAIM slot={k} id=%s reward=%s ship=%s owner=%s player=%s time=%s', '$Id, $Reward, event.object.idcode, event.object.owner, player.entity, player.age', 9)}
        </do_if>
       </actions>
      </cue>
      <cue name="CacheTaken" instantiate="true">
       <conditions>
        <event_object_dropped_objects group="$Boxes"/>
       </conditions>
       <actions>
        <remove_from_group group="$Boxes" object="event.object"/>
        <set_value name="$Rec.$claimed.{{{rid(CACHE['id'])}}}" exact="player.age"/>
        <set_object_min_hull object="event.object" exact="0"/>
        <show_notification text="[{TEXT_CACHE_TITLE}, {TEXT_CACHE}]" sound="notification_generic"/>
{row(f"TIMELINES_CLAIM slot={k} id=%s reward={CACHE['id']} ship=%s player=%s time=%s", '$Id, event.object, player.entity, player.age', 8)}
       </actions>
      </cue>
      <!-- A claimed ship's research for this player's faction: shown once that faction's headquarters research is
           unlocked, its blueprints added once it is researched. -->
      <cue name="Research" instantiate="true" namespace="this">
       <conditions>
        <event_cue_signalled/>
       </conditions>
       <actions>
        <set_value name="$Reward" exact="event.param"/>
        <set_value name="$Item" exact="null"/>
{research_select()}
        <do_if value="$Item == null">
         <cancel_cue cue="this"/>
        </do_if>
       </actions>
       <cues>
        <cue name="ResearchShown" checkinterval="10s">
         <conditions>
          <check_value value="{hq}"/>
         </conditions>
         <actions>
          <add_encyclopedia_entry type="researchables" item="$Item"/>
{row(f'TIMELINES_RESEARCH slot={k} id=%s reward=%s shown time=%s', 'Begin.$Id, $Reward, player.age', 10)}
         </actions>
         <cues>
          <cue name="ResearchDone" checkinterval="10s">
           <conditions>
            <check_value value="$Ware.research.unlocked"/>
           </conditions>
           <actions>
            <add_blueprints wares="$Blueprints"/>
            <set_value name="Begin.$Rec.$researched.{{$Reward}}" exact="player.age"/>
{row(f'TIMELINES_RESEARCH slot={k} id=%s reward=%s done time=%s', 'Begin.$Id, $Reward, player.age', 12)}
           </actions>
          </cue>
         </cues>
        </cue>
       </cues>
      </cue>
      <!-- X4's guard of a copy (the Sapporo's Khaak destroyer): made when the copy first comes into a live view. -->
      <cue name="GuardWatch" instantiate="true" namespace="this">
       <conditions>
        <event_cue_signalled/>
       </conditions>
       <actions>
        <set_value name="$Reward" exact="event.param"/>
        <set_value name="$Copy" exact="Begin.$Rec.$ships.{{$Reward}}"/>
        <set_value name="$GuardMacro" exact="null"/>
{guard_select()}
       </actions>
       <cues>
        <cue name="GuardSpawn">
         <conditions>
          <event_object_entered_live_view object="$Copy"/>
         </conditions>
         <actions>
          <do_if value="not Begin.$Rec.$guarded.{{$Reward}}? and not Begin.$Rec.$claimed.{{$Reward}}? and $GuardMacro">
           <set_value name="Begin.$Rec.$guarded.{{$Reward}}" exact="player.age"/>
           <create_ship name="$Guard" macro="$GuardMacro" sector="$Copy.sector">
            <owner exact="faction.khaak"/>
            <pilot>
             <select faction="faction.khaak" tags="tag.aipilot"/>
            </pilot>
            <drop ref="ship_large_khaak"/>
            <safepos object="$Copy" max="5km"/>
           </create_ship>
           <create_order id="'ProtectPosition'" object="$Guard" default="true">
            <param name="destination" value="[$Copy.sector, $Copy.position]"/>
           </create_order>
{row(f'TIMELINES_GUARD slot={k} id=%s reward=%s guard=%s time=%s', 'Begin.$Id, $Reward, @$Guard.idcode, player.age', 11)}
          </do_if>
         </actions>
        </cue>
       </cues>
      </cue>
      <!-- After Begin's sub-cues listen: the research of copies claimed before (a continued game, a join) and the guards. -->
      <cue name="Resume">
       <delay exact="1s"/>
       <actions>
        <do_for_each name="$Reward" valuename="$Thing" in="$Rec.$ships">
         <do_if value="$Rec.$claimed.{{$Reward}}? and not $Rec.$researched.{{$Reward}}?">
          <signal_cue_instantly cue="Research" param="$Reward"/>
         </do_if>
         <do_elseif value="({guards}) and @$Thing.exists and not $Rec.$claimed.{{$Reward}}? and not $Rec.$guarded.{{$Reward}}?">
          <signal_cue_instantly cue="GuardWatch" param="$Reward"/>
         </do_elseif>
        </do_for_each>
       </actions>
      </cue>
     </cues>
    </cue>
   </cues>
  </cue>
""" + FOOTER


def files():
    """{overlay path: text} of every MD file of the feature."""
    out = {'md/x4lan_timelines.xml': shared_md()}
    out.update({f'md/x4lan_timelines_p{k}.xml': slot_md(k) for k in SLOTS})
    return out


def ship(out):
    for name, text in files().items():
        path = Path(out) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')


if __name__ == '__main__':
    import sys
    ship(sys.argv[1] if len(sys.argv) > 1 else '.')


class Records:
    """A Python reference of the MD's bookkeeping (X4LAN_Timelines.Announce and P<k>.Begin), for the tests: announce()
    answers which rewards a player's copies are made for now; world() which of X4's unlocks were forced."""

    def __init__(self):
        self.records, self.holders, self.epoch, self.forced = {}, {}, '', {}

    def announce(self, slot, ident, ratings, epoch, faction=0):
        if not 1 <= slot <= len(SLOTS) or len(ratings) != len(KEYS) or not all(0 <= int(r) <= 9 for r in ratings):
            return None, []
        if epoch != self.epoch:                      # a new session: nobody holds an identity in it yet
            self.epoch, self.holders = epoch, {}
        ident = '$' + ident                          # MD table keys of text start with '$'
        if self.holders.get(ident, slot) != slot:    # another slot of this session holds it (the same chat name)
            ident = f'$d{slot}{epoch}'
        self.holders[ident] = slot
        rec = self.records.setdefault(ident, {'ships': {}, 'claimed': {}, 'researched': {}})
        rec.update(r=list(ratings), slot=slot, faction=faction)
        for name, _parent, cue, keys, least in WORLD:
            if name not in self.forced and any(ratings[KEYS.index(k)] >= least for k in keys):
                self.forced[name] = slot
        made = []
        for reward in [s['id'] for s in SHIPS] + [CACHE['id']]:
            key = next(s['key'] for s in SHIPS + (CACHE,) if s['id'] == reward)
            if ratings[KEYS.index(key)] >= 1 and reward not in rec['ships']:
                rec['ships'][reward] = (ident, slot)
                made.append(reward)
        return ident, made

    def claim(self, ident, reward):
        rec = self.records[ident]
        if reward in rec['ships'] and reward not in rec['claimed']:
            rec['claimed'][reward] = True
            return True
        return False
