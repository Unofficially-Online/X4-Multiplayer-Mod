"""Research a player earns, per company (ON with the session defaults: every overlay ships it; our own MD).

The owner, 19 Dec 2026: "make sure the research list also dynamically gets new researches when they are usually
unlocked ie timelines ships etc". X4 shows a research in the headquarters' research menu only when it is one of the
player's known 'researchables'. X4 adds one to that list during play in these ways (X4 9.00 scripts, read locally):

| way | X4's script (what does it) | who earns it | with own companies |
|---|---|---|---|
| a start's known list | the game start | the start's player | the kit (S.slot_known: X4's player's list without S.EARNED_RESEARCH) |
| headquarters research open | Story_Research_Embassy (+300 s): research_diplomacy_network | the player whose HQ research opened | here: slot k's, research_open(k) + 300 s |
| a quantum data shard picked up | Story_Research_Xen_Equipment: research_equipment_xenon | the player who picked it up | here: slot k's once player k held one |
| a claimed ship | Story_Research_Cypher: research_ship_gen_m_corvette_02 | the player whose company claimed it | here: slot k's company owns one |
| a Timelines ship claimed | Story_Research_Abandoned_Ships (never runs in a session) | that player | X4LAN_TimelinesP<k> (native_gate_timelines.py) |
| the headquarters plot | X4Ep1_Mentor_Subscriptions: warp_hq_01/02, seta | the plot's player | the plot's: slot k's copy (x4ls --plot) in slot k's scope; none in hosted sessions |
| story missions | welfare 1/2, the Erlking, the Fan, diplomacy agents | that story's player | the story's (player 1's stock script; a slot's own copy in its scope) |
| a world crisis | the Xenon crisis: research_xenon_crisis_01/02 | the game | every company: S.slot_known why=sync copies X4's player's unearned ones; Forget takes back what X4 takes back (WORLD) |

Each research of the first ways (UNLOCKS) is given here as X4 gives it, in slot k's own script X4LAN_ResearchP<k>
(k = 2..8; slot 1 is X4's player, the stock scripts are its): the script is slot k's by its name (the probe names it
with gate.mpp_first('X4LAN_ResearchP<k>', k) before the first tick), so its frames run in slot k's scope, where the
universe's player is slot k's with its own library and, with native_gate_research_known, its own researchables list:
add_encyclopedia_entry type researchables reaches slot k's list, ware.X.research.unlocked asks slot k's library and
add_blueprints gives to it. Coop: slot k's scope shows the one shared list, which the stock scripts fill too (the
same entries: nothing new). Triggers are polled (every 10 s, every client alike: simulation state only), so a player
object made new at a continue or a join is read as it is now; what slot k earned is kept in Slot.$Earned and given
again when its list lacks it (a continued game makes slots 2..N new player objects: their lists start empty).

Own companies: the stock scripts of these ways are player 1's own (STOCK_FIRST; the probe names them for slot 1 in
factions mode). The scripts nobody owns hear every player, so before, player k's shard pickup also reached the stock
story, which unhid the research in X4's player's list (player 1's company). The stock pickup notice is then player k's
here (its incoming message, as X4 writes it at player 1's pickup).

A world research X4 takes back (WORLD: the Xenon crisis removes its researchables, and their research, at its end): the
sync (S.slot_known why=sync) copies X4's player's unearned researchables to every company, and here each company loses
one again when X4's player lost it: X4LAN_ResearchP1 (slot 1's by name: X4's player's frames) writes what X4's player
knows and has researched of WORLD into global.$X4LAN_ResearchWorld every 30 s; slot k's Forget takes the entry out of
slot k's list, with its research when X4's player's library lost it too.

Not here (named): the headquarters plot's and the story missions' research go to the player whose script it is (player
1's in hosted sessions: no per-company headquarters plot there).
"""
from pathlib import Path


SLOTS = tuple(range(2, 9))
CHECK = '10s'

# The research a player earns by its own play, as X4 gives it: id, the research ware, the trigger, the blueprints X4
# adds when it is researched (the stock story's own reward), and the delay after the trigger.
UNLOCKS = (
    dict(id='embassy', research='research_diplomacy_network', when=('open',), delay='300s', blueprints=()),
    dict(id='xenon_equipment', research='research_equipment_xenon', when=('item', 'inv_quantum_data_shard'), delay=None,
         # the stock pickup notice (its text IDs), player k's with own companies (STOCK_FIRST)
         notice=('{30005,14100}', '{30005,14110}', '{30301,101}'),
         blueprints=('engine_xen_l_allround_02_mk1', 'engine_xen_m_virtual_01_mk1', 'engine_xen_s_virtual_01_mk1',
                     'shield_xen_l_standard_02_mk1', 'shield_xen_l_standard_02_mk2', 'shield_xen_m_virtual_01_mk1',
                     'shield_xen_m_standard_04_mk1', 'shield_xen_s_virtual_01_mk1', 'weapon_xen_m_mining_02_mk1',
                     'weapon_xen_m_laser_02_mk1', 'weapon_xen_m_beam_01_mk1', 'weapon_xen_s_gatling_01_mk1',
                     'turret_xen_m_gatling_01_mk1', 'turret_xen_m_gatling_02_mk1', 'turret_xen_l_plasma_01_mk1')),
    dict(id='cypher', research='research_ship_gen_m_corvette_02', when=('ship', 'ship_gen_m_corvette_02_macro'), delay=None,
         blueprints=('ship_gen_m_corvette_02', 'turret_gen_m_gatling_01_mk1')),
)

# The stock scripts UNLOCKS stand in for, for players 2..N: with own companies they are player 1's own (the probe names
# them with gate.mpp_first(name, 1) in factions mode), so the scripts-nobody-owns forward no longer hands them another
# player's events (a shard player k picked up unhid the research in player 1's list).
STOCK_FIRST = ('Story_Research_Xen_Equipment', 'Story_Research_Cypher')

# World research X4 gives to its player and takes back (crisis_xenon_khaak_combo: the researchables and the research of
# the crisis, removed at its end so they can be researched again). Never earned (S.EARNED_RESEARCH): the sync copies them.
WORLD = ('research_xenon_crisis_01', 'research_xenon_crisis_02')


def research_open(k):
    """MD: slot k's headquarters research is open (native_gate_timelines.research_open: its own plot copy's unlock, or
    the game's when it has none)."""
    own = f'@md.X4Ep1_Mentor_Subscriptions_P{k}.UnlockResearch'
    # (one shared company in which every player has a copy: research is the one of X4's own script, plot_copies.share_way)
    return (f'({own}.state == cuestate.complete or ((not {own} or @md.X4Ep1_Mentor_Subscriptions.Start.$X4LAN_Copies) and '
            'md.X4Ep1_Mentor_Subscriptions.UnlockResearch.state == cuestate.complete))')


def row(text, args, indent):
    return f'{" " * indent}<debug_text text="\'[X4LAN] {text}\'.[{args}]" filter="general"/>'


def here(k):
    """MD: slot k has a player and this frame is that player's (a frame of a slot without one sees player 1)."""
    return f'@global.$X4LAN_Players.{{{k}}} == player.entity'


def trigger(k, u):
    kind = u['when'][0]
    if kind == 'open':
        return research_open(k)
    if kind in ('item', 'ship'):
        # held once (any time, as X4's pickup event counts) / owned: the Seen_ / Own_ cue's mark
        return f'{research_open(k)} and Slot.$Owned.{{\'${u["id"]}\'}}?'
    raise ValueError(kind)


def own_companies(k):
    """MD: slot k's company is a faction of its own (the identity step lists it: factions mode)."""
    return f"@global.$X4LAN_Companies.{{'$x4lan_player{k}'}} == true"


def unlock_cues(k, u):
    item = u['research']
    delay = f'\n     <delay exact="{u["delay"]}"/>' if u['delay'] else ''
    find = ''
    if u['when'][0] == 'ship':
        # slot k's company owns one (a claim, a purchase): X4's cue hears only the player faction's claims. A game without
        # the ship's extension has no such macro: then nothing is looked for. An instance every 30 s (never a cue that
        # resets itself in its own actions: X4 checks it again at once, in the same update, for ever: rsF 19 Dec, both
        # clients' simulation stopped at the first check, game second 37).
        find = f"""
    <cue name="Own_{u['id']}" instantiate="true" checkinterval="30s">
     <conditions>
      <check_value value="{here(k)} and @macro.{u['when'][1]} and not Slot.$Owned.{{'${u['id']}'}}?"/>
     </conditions>
     <actions>
      <find_ship name="$Found" macro="macro.{u['when'][1]}" owner="faction.x4lan_player{k}" space="player.galaxy"/>
      <do_if value="$Found">
       <set_value name="Slot.$Owned.{{'${u['id']}'}}" exact="$Found"/>
{row(f"RESEARCH_TRIGGER slot={k} id={u['id']} ship=%s time=%s", '$Found.idcode, player.age', 7)}
      </do_if>
     </actions>
    </cue>"""
    if u['when'][0] == 'item':
        # player k held one once (a pickup; X4's own cue counts the pickup whenever it came, and unhides the research once
        # the headquarters research is open). With own companies the stock story no longer hears player k (STOCK_FIRST):
        # its pickup notice is written here, in player k's frame, as X4 writes it at player 1's pickup.
        notice = ''
        if u.get('notice'):
            title, text, source = u['notice']
            notice = f"""
      <do_if value="{own_companies(k)}">
       <write_incoming_message title="{title}" text="{text}" source="{source}" highpriority="true"/>
      </do_if>"""
        find = f"""
    <cue name="Seen_{u['id']}" instantiate="true" checkinterval="{CHECK}">
     <conditions>
      <check_value value="{here(k)} and not Slot.$Owned.{{'${u['id']}'}}? and player.entity.inventory.{{ware.{u['when'][1]}}}.exists"/>
     </conditions>
     <actions>
      <set_value name="Slot.$Owned.{{'${u['id']}'}}" exact="player.age"/>{notice}
{row(f"RESEARCH_TRIGGER slot={k} id={u['id']} item={u['when'][1]} time=%s", 'player.age', 6)}
     </actions>
    </cue>"""
    blueprints = ''
    if u['blueprints']:
        wares = ', '.join(f'ware.{w}' for w in u['blueprints'])
        blueprints = f"""
      <cues>
       <cue name="Done_{u['id']}" checkinterval="{CHECK}">
        <conditions>
         <check_value value="{here(k)} and ware.{item}.research.unlocked"/>
        </conditions>
        <actions>
         <add_blueprints wares="[{wares}]"/>
{row(f"RESEARCH_DONE slot={k} id={u['id']} item={item} blueprints={len(u['blueprints'])} time=%s", 'player.age', 9)}
        </actions>
       </cue>
      </cues>"""
    return f"""{find}
    <cue name="Earn_{u['id']}" checkinterval="{CHECK}">
     <conditions>
      <check_value value="{here(k)} and {trigger(k, u)}"/>
     </conditions>{delay}
     <actions>
      <do_if value="not Slot.$Earned.indexof.{{'{item}'}}">
       <append_to_list name="Slot.$Earned" exact="'{item}'"/>
      </do_if>
      <add_encyclopedia_entry type="researchables" item="'{item}'"/>
{row(f"RESEARCH_EARNED slot={k} id={u['id']} item={item} player=%s time=%s", 'player.entity, player.age', 6)}
     </actions>{blueprints}
    </cue>"""


def slot_md(k):
    """md/x4lan_research_p<k>.xml: what player k earns of UNLOCKS, in its own frames."""
    cues = ''.join(unlock_cues(k, u) for u in UNLOCKS)
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Player {k}'s own research unlocks (tools/dev/native_gate_research_unlocks.py slot_md). Its frames are slot {k}'s by the
     script's name: the researchables list, the library and player.entity are player {k}'s. Our own text. -->
<mdscript name="X4LAN_ResearchP{k}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="Slot" namespace="this" mapeditor="false">
   <actions>
    <set_value name="$Earned" exact="[]"/>
    <set_value name="$Owned" exact="table[]"/>
   </actions>
   <cues>{cues}
    <!-- What player {k} earned stays in its list: given again when the list lacks it (a continue, a join: new player
         objects for slots 2..N, their lists made anew). -->
    <cue name="Keep" instantiate="true" checkinterval="30s">
     <conditions>
      <check_value value="{here(k)} and Slot.$Earned.count gt 0"/>
     </conditions>
     <actions>
      <do_for_each name="$Item" in="Slot.$Earned">
       <do_if value="not player.encyclopedia.researchables.{{$Item}}.exists">
        <add_encyclopedia_entry type="researchables" item="$Item"/>
{row(f'RESEARCH_KEPT slot={k} item=%s time=%s', '$Item, player.age', 8)}
       </do_if>
      </do_for_each>
     </actions>
    </cue>{forget_cue(k)}
   </cues>
  </cue>
 </cues>
</mdscript>
"""


WORLD_TABLE = 'global.$X4LAN_ResearchWorld'


def forget_cue(k):
    """MD: slot k's Forget: a WORLD research X4's player lost (WORLD_TABLE, written in X4's player's frames by
    X4LAN_ResearchP1) leaves slot k's list too, and its research when X4's player's library lost it as well (X4's crisis
    takes both back at its end). An instance every 30 s."""
    checks = ''
    for w in WORLD:
        at = f"{WORLD_TABLE}.{{'${w}'}}"
        checks += f"""
      <do_if value="typeof @{at} == datatype.list and not {at}.{{1}} and player.encyclopedia.researchables.{{'{w}'}}.exists">
       <remove_encyclopedia_entry type="researchables" item="'{w}'"/>
       <set_value name="$Undone" exact="ware.{w}.research.unlocked and not {at}.{{2}}"/>
       <do_if value="$Undone">
        <remove_research ware="ware.{w}"/>
       </do_if>
{row(f'RESEARCH_FORGOT slot={k} item={w} research_removed=%s time=%s', '$Undone, player.age', 7)}
      </do_if>"""
    return f"""
    <!-- A world research X4's player lost (X4's crisis takes its research back at its end) leaves player {k}'s list too. -->
    <cue name="Forget" instantiate="true" checkinterval="30s">
     <conditions>
      <check_value value="{here(k)} and typeof @{WORLD_TABLE} == datatype.table"/>
     </conditions>
     <actions>{checks}
     </actions>
    </cue>"""


def world_md():
    """md/x4lan_research_p1.xml: X4LAN_ResearchP1, slot 1's by name (X4's player's frames wherever it is heard): what X4's
    player knows and has researched of WORLD, every 30 s, for the other companies' Forget."""
    sets = ''.join(f"""
    <set_value name="{WORLD_TABLE}.{{'${w}'}}" exact="[player.encyclopedia.researchables.{{'{w}'}}.exists, ware.{w}.research.unlocked]"/>"""
                   for w in WORLD)
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- X4's player's world research, for the other companies (tools/dev/native_gate_research_unlocks.py world_md). Slot 1's by
     the script's name: its frames read X4's player's own list and library. Our own text. -->
<mdscript name="X4LAN_ResearchP1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="World" instantiate="true" checkinterval="30s">
   <conditions>
    <check_value value="player.entity"/>
   </conditions>
   <actions>
    <do_if value="typeof @{WORLD_TABLE} != datatype.table">
     <set_value name="{WORLD_TABLE}" exact="table[]"/>
    </do_if>{sets}
   </actions>
  </cue>
 </cues>
</mdscript>
"""


def files():
    out = {'md/x4lan_research_p1.xml': world_md()}
    out.update({f'md/x4lan_research_p{k}.xml': slot_md(k) for k in SLOTS})
    return out


def ship(out):
    for name, text in files().items():
        path = Path(out) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')


if __name__ == '__main__':
    import sys
    ship(sys.argv[1] if len(sys.argv) > 1 else '.')
