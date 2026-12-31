"""Python mirror of the lockstep session defaults (tools/dev/native_gate_defaults.lua, the one source of truth).

The Lua file holds the table; this module parses it (one entry per line) and applies it to a config text the way
D.apply does in the game, for the offline tools: check_gate_options.py validates the effective stack of a session
config, native_gate_players.py writes only the lines that differ from it. reports/LOCKSTEP-DEFAULTS-20261101.txt.

  python tools/dev/native_gate_defaults.py table            # key, default, needs, why
  python tools/dev/native_gate_defaults.py effective CONFIG # the config with its defaults applied, then the report
"""
import argparse
import re
import sys
from pathlib import Path

LUA = Path(__file__).resolve().parent/'native_gate_defaults.lua'
ENTRY = re.compile(r"^\s*\{'(?P<key>native_gate_[a-z0-9_]+)',(?P<value>.*),'(?P<needs>[^']*)','(?P<why>[^']*)'\},\s*$")
PAIR = re.compile(r"^\s*\{'(?P<key>native_gate_[a-z0-9_]+)','(?P<why>[^']*)'\},\s*$")
LINE = re.compile(r'^X4LAN_CONFIG\.([a-z0-9_]+)\s*=\s*(.*?)\s*$')
PLACEHOLDER = re.compile(r'^"?@X4LANE_[A-Z]+@"?$')


def _block(text, name):
    start = text.index(f'\nD.{name}={{\n')
    end = text.index('\n}\n', start)
    return text[start:end].splitlines()[2:]


def load(path=LUA):
    """The table: version, ON entries [(key, value text, needs tokens, why)], DIAGNOSTIC and EXCLUDED [(key, why)],
    SESSION keys, the UI replay families and what each needs, the conflict notes."""
    text = Path(path).read_text(encoding='utf-8')
    on, diagnostic, excluded, tuning = [], [], [], []
    for line in _block(text, 'ON'):
        if line.strip().startswith('--'):
            continue
        m = ENTRY.match(line)
        if not m:
            raise ValueError(f'native_gate_defaults.lua: unparsable D.ON line: {line}')
        on.append((m['key'], m['value'], tuple(m['needs'].split()), m['why']))
    for name, out in (('DIAGNOSTIC', diagnostic), ('EXCLUDED', excluded), ('TUNING', tuning)):
        for line in _block(text, name):
            m = PAIR.match(line)
            if not m:
                raise ValueError(f'native_gate_defaults.lua: unparsable D.{name} line: {line}')
            out.append((m['key'], m['why']))
    session = re.findall(r"'(native_gate_[a-z0-9_]+)'", text[text.index('D.SESSION={'):text.index('}', text.index('D.SESSION={'))])
    client_local = re.findall(r"'(native_gate_[a-z0-9_]+)'", text[text.index('D.CLIENT_LOCAL={'):text.index('}', text.index('D.CLIENT_LOCAL={'))])
    platform_equiv = re.findall(r"'(native_gate_[a-z0-9_]+)'", text[text.index('D.PLATFORM_EQUIV={'):text.index('}', text.index('D.PLATFORM_EQUIV={'))])
    families = re.findall(r"'([a-z]+)'", text[text.index('D.FAMILIES={'):text.index('}', text.index('D.FAMILIES={'))])
    needs = dict(re.findall(r"([a-z]+)='([a-z_:]+)'", text[text.index('D.FAMILY_NEEDS={'):text.index('}', text.index('D.FAMILY_NEEDS={'))]))
    conflicts = dict(re.findall(r"^ (native_gate_[a-z0-9_]+)='([^']*)',$", text[text.index('D.CONFLICTS={'):text.index('\n}\n', text.index('D.CONFLICTS={'))],
                                re.M))
    version = int(re.search(r'local D=\{VERSION=(\d+)\}', text)[1])
    return dict(version=version, on=on, diagnostic=diagnostic, excluded=excluded, tuning=tuning, session=session,
                client_local=client_local, platform_equiv=platform_equiv, families=families,
                family_needs=needs, conflicts=conflicts)


# What a session overlay ships for the default stack (the overlay builders copy these from tools/dev): the defaults module
# first in ui.xml.files (the adapters read X4LAN_CONFIG while loading), the adapters and cores before the probe, the MD.
# The mission bot (tools/dev/mission_sweep.py): its module after the UI replay core, then each behaviour's own file
# (tools/dev/native_gate_bot_<name>.lua, every one there is, in name order): a new behaviour is a new file, no list to edit.
BOT_MODULE = 'ui/native_gate_mission_bot.lua'


def bot_files(folder):
    """The mission bot's overlay files from a tools/dev folder: the module, then every native_gate_bot_<name>.lua in
    name order."""
    rules = sorted(Path(folder).glob('native_gate_bot_*.lua'))
    return (BOT_MODULE,) + tuple('ui/' + path.name for path in rules)


BOT_FILES = bot_files(LUA.parent)


def bot_md_files(folder):
    """The MD scripts of the bot's rules from a tools/dev folder: every native_gate_bot_<name>.xml in name order (a rule's
    own cues, e.g. a cheat it raises with ctx.cheat, so that rules written at the same time touch no shared MD file)."""
    return tuple('md/' + path.name for path in sorted(Path(folder).glob('native_gate_bot_*.xml')))


BOT_MD_FILES = bot_md_files(LUA.parent)
UI_FILES = ('ui/native_gate_defaults.lua', 'ui/native_gate_inputs_core.lua', 'ui/native_gate_map_fresh_core.lua', 'ui/native_gate_player_identity_core.lua',
            'ui/native_gate_player_identity.lua', 'ui/native_gate_mod_options_core.lua',
            'ui/native_gate_mod_answers_core.lua', 'ui/native_gate_ui_replay_core.lua') + BOT_FILES + (
            'ui/native_gate_ui_build_core.lua', 'ui/native_gate_ui_inventory_core.lua',
            'ui/native_gate_fleet.lua', 'ui/native_gate_orders.lua', 'ui/native_gate_chat_core.lua', 'ui/native_gate_chat.lua',
            'ui/native_gate_syncview.lua', 'ui/native_gate_nametags_core.lua', 'ui/native_gate_nametags.lua',
            'ui/native_gate_timelines.lua', 'ui/native_gate_transfer_core.lua',
            'ui/native_gate_transfer.lua')
MD_FILES = ('md/native_gate_battle.xml', 'md/native_gate_player_identity.xml', 'md/native_gate_ui_replay.xml',
            'md/native_gate_pilot_respawn.xml', 'md/native_gate_transfer.xml', 'md/native_gate_far_rest.xml',
            'md/native_gate_mod_options.xml', 'md/native_gate_talk.xml', 'md/native_gate_guilds.xml') + BOT_MD_FILES
# Patches of stock MD scripts (X4's own diff loading: the overlay's file has the stock file's name; our lines only):
# a start's standings arrive quietly (native_gate_player_identity.xml's relation steps) and no autosave runs in a session
# (native_gate_quiet_notifications.xml: each PC's own option, issue 120's audit); the new-game hint box leaves
# after its 15 s instead of staying on the crosshair of every player in every session (a fresh profile each time);
# the stock lists of "the player's" objects hold every player's (native_gate_player_groups.xml, native_gate_player_groups;
# the same file: md.Setup's two kill achievements read no client's own camera once the players are named, issue 120);
# every player's own Plot course (native_gate_player_guidance.xml, with the player groups), and a way asked of a person
# set as its asker's own course on the asker's client alone (native_gate_player_askway.xml); and two stock AI scripts: a
# wharf refits every player's own ship, not only player 1's (native_gate_player_refit.xml, with the player groups), and a
# ship that protects a player's own ship (the Terran cadet's wingmate) takes that player as the ship's pilot, as it takes
# player 1: it flies in formation, answers that player's shots and keeps the stock rule for enemies it sees
# (native_gate_player_escort.xml, with the player groups). Six more stock AI scripts take every player's own ship where
# they take "the ship the player flies", for the NPCs that fight or police the players (with the player groups): hunters
# of given purposes take it whatever its purpose (native_gate_player_seekenemies.xml), a target choice gives it
# the first minute's grace (native_gate_player_targets.xml), an attacker blows its cover (native_gate_player_cover.xml),
# traffic at war with its player attacks, evades or flees (native_gate_player_masstraffic.xml), a station's watchdog
# prefers it and police traffic and watchdogs search that player's own inventory (native_gate_player_watchdog.xml,
# native_gate_player_police.xml); and the order Police halts, scans and warns that ship as player 1's
# (native_gate_player_police_order.xml), its words and the talk about contraband on that player's own screen
# (native_gate_player_interaction.xml with md/native_gate_talk.xml). And md/cover.xml's cover ability manager blows and ends the cover of the player whose ship it
# is, its voice lines in that player's scope (native_gate_player_cover_manager.xml, with the player groups and
# native_gate_cover_slots). And the generic missions manager counts its sector limit per player, each player's own
# selection its own player's offers (native_gate_generic_offers.xml, with the player groups; #57).
# X4's three guild scripts and md/mc_management.xml: every player's own guild offers, running mission and pause (our script
# md/native_gate_guilds.xml, native_gate_guild_offers.xml, native_gate_guild_threads.xml; native_gate_guilds_per_player).
# And md/npc_instantiation.xml's player space holds every present player's sector, so stations and ships near players 2+
# get their people and dynamic interiors (offices, bar, casino) as near player 1 (native_gate_npc_spaces.xml, with the player
# groups' naming; docs/P1_ONLY_CONTENT.md L1), and md/signal_leaks.xml's the same, for the stations' signal leaks
# (native_gate_leak_spaces.xml, L2). And md/encounters.xml's encounters (plunderers, scouts, miners, Xenon and Kha'ak
# fighters) start around the player whose ship changed zone, each player with its own cooldown
# (native_gate_encounter_players.xml, with the player groups' naming; L4). And md/lib_generic.xml's approach steps of the
# world (the DLC preludes' gate scenes, begun at the game's start on player 1's object) count every player, the scene
# then player k's (native_gate_approach_players.xml, with the player groups' naming and md/x4lan_approach_p<k>.xml).
# And md/rml_barterwares.xml's transfer check reads the ship's speed, not this PC's throttle input (native_gate_barter_throttle.xml).
# And aiscripts/order.wait.xml's Stay docked default holds for every player's company ship in own companies, as for player 1's
# (native_gate_player_staydocked.xml, the companies listed by native_gate_player_identity.xml).
# And aiscripts/lib.request.orders.xml's default order of a ship without a commander is the player faction's (Wait, docked
# ships staying) for every player's company ship in own companies, not an NPC's Patrol or build-job search
# (native_gate_player_defaultorder.xml, the same list of companies).
# And aiscripts/orders.base.xml has the NPC pilot of a ship wait for every player who just got up from its seat, as for player 1
# (native_gate_player_waiting.xml; what it asks is kept by md/setup.xml's patch, native_gate_player_groups.xml), and
# md/npc_state_machines.xml's pilot at its post does not free such a ship at once (native_gate_player_pilots.xml).
# aiscripts/build.shiptrader.xml and aiscripts/order.build.equip.xml: a ship or a refit ordered by a player's own company waits
# for the yard's wares as long as player 1's does (issue 61; native_gate_player_refit.xml, native_gate_player_equip_wait.xml).
# aiscripts/move.undock.xml: a docked ship waits for each player on foot in the station or on board (native_gate_player_undockwait.xml).
# And md/story_hyperion.xml's sighting call (the Hyperion Pack's only way into its story) waits 300 s after the ENTERING
# player's own mentors spoke, not after any player's (native_gate_hyperion_quiet.xml, with native_gate_player_groups.xml's
# time per slot in md/setup.xml); a patch of another extension's file, under extensions/<that extension>/ of ours.
# And md/upkeep_management.xml's upkeep missions come for every player's company in own companies, each player's own through
# that player's relay (native_gate_company_upkeep.xml); and two stock AI scripts answer a company ship's halt by the police
# or pirates and an attack on it by its company's standing orders, as the player faction's ships answer
# (native_gate_company_halt.xml, native_gate_company_attacked.xml; the companies listed by native_gate_player_identity.xml).
# And, only in a session that names native_gate_far_rest (md/native_gate_far_rest.xml sets its two globals), two stock AI
# scripts act more cheaply in sectors no player is in: a ship that idles stands still (native_gate_far_rest_idle.xml), a
# trader that found no trade looks again later (native_gate_far_rest_trader.xml).
# And X4's three scripts of the diplomacy serve every player and every company (native_gate_company_agents.xml,
# native_gate_company_diplomacy.xml, native_gate_company_representative.xml).
# And aiscripts/lib.boost.relations.xml swaps boosts against a company ship onto the NPC object toward that company
# rather than boosting the company ship against the entire NPC faction (issue 79; native_gate_company_boost.xml).
# And md/fleet_reconstitution.xml offers the lost ship replacement once any player's company has a yard, not player 1's alone
# (native_gate_company_lost_ships.xml).
# And X4's own companies pay at every player's yard as at player 1's: for the ships they order (md/job_helper.xml), for supplies
# (aiscripts/interrupt.restock.xml) and for repairs (aiscripts/order.repair.xml); native_gate_company_yard_jobs.xml,
# native_gate_company_yard_supplies.xml, native_gate_company_yard_repairs.xml.
# And md/story_timelines_epilogue.xml hands the ship it sells to the player who paid for it (native_gate_raceship_payer.xml).
# And md/story_hq_discovery.xml, the Terran cadet's way to the headquarters (one per game, no offer to accept), is the player's
# who was given it and brings it on, not always player 1's (native_gate_hq_story_players.xml, with the approach relays).
# And md/story_split.xml, the Split war (one per game, begun in a talk), is the player's who begins it (native_gate_split_story_players.xml).
# And md/story_paranid.xml, the Paranid war (as the Split war), is the player's who begins it (native_gate_paranid_story_players.xml).
# And md/x4ep1_mentor_subscription.xml, X4's usual headquarters script, goes on with the player who flew the Terran story, when
# that player has no copy of it yet (native_gate_hq_usual_way.xml; the copies: native_gate_plot_copies.py).
MD_PATCHES = {'md/playerreputation.xml': 'native_gate_quiet_playerreputation.xml',
              'md/notifications.xml': 'native_gate_quiet_notifications.xml',
              'md/tutorial_global.xml': 'native_gate_hint_timeout.xml',
              'md/setup.xml': 'native_gate_player_groups.xml',
              'md/guidance.xml': 'native_gate_player_guidance.xml',
              'md/conversations.xml': 'native_gate_player_askway.xml',
              'aiscripts/build.shiptrader.xml': 'native_gate_player_refit.xml',
              'aiscripts/order.build.equip.xml': 'native_gate_player_equip_wait.xml',
              'aiscripts/order.fight.protect.ship.xml': 'native_gate_player_escort.xml',
              'aiscripts/move.seekenemies.xml': 'native_gate_player_seekenemies.xml',
              'aiscripts/lib.target.selection.xml': 'native_gate_player_targets.xml',
              'aiscripts/interrupt.disengage.xml': 'native_gate_player_cover.xml',
              'aiscripts/masstraffic.generic.xml': 'native_gate_player_masstraffic.xml',
              'aiscripts/masstraffic.watchdog.xml': 'native_gate_player_watchdog.xml',
              'aiscripts/masstraffic.police.xml': 'native_gate_player_police.xml',
              'aiscripts/order.move.recon.xml': 'native_gate_player_police_order.xml',
              'aiscripts/player.interaction.xml': 'native_gate_player_interaction.xml',
              'aiscripts/order.plunder.xml': 'native_gate_player_plunder.xml',
              'aiscripts/order.wait.xml': 'native_gate_player_staydocked.xml',
              'aiscripts/lib.request.orders.xml': 'native_gate_player_defaultorder.xml',
              'aiscripts/orders.base.xml': 'native_gate_player_waiting.xml',
              'aiscripts/move.undock.xml': 'native_gate_player_undockwait.xml',
              'md/npc_state_machines.xml': 'native_gate_player_pilots.xml',
              'md/cover.xml': 'native_gate_player_cover_manager.xml',
              'md/genericmissions.xml': 'native_gate_generic_offers.xml',
              'md/x4ep1_war_subscriptions.xml': 'native_gate_guild_offers.xml',
              'md/x4ep1_trade_subscriptions.xml': 'native_gate_guild_offers.xml',
              'md/x4ep1_pirates_subscriptions.xml': 'native_gate_guild_offers.xml',
              'md/mc_management.xml': 'native_gate_guild_threads.xml',
              'md/npc_instantiation.xml': 'native_gate_npc_spaces.xml',
              'md/signal_leaks.xml': 'native_gate_leak_spaces.xml',
              'md/encounters.xml': 'native_gate_encounter_players.xml',
              'md/lib_generic.xml': 'native_gate_approach_players.xml',
              'md/rml_barterwares.xml': 'native_gate_barter_throttle.xml',
              'md/upkeep_management.xml': 'native_gate_company_upkeep.xml',
              'md/npc_agent.xml': 'native_gate_company_agents.xml',
              'md/diplomacy.xml': 'native_gate_company_diplomacy.xml',
              'md/npc_factionrepresentative.xml': 'native_gate_company_representative.xml',
              'aiscripts/lib.respond.inspected.xml': 'native_gate_company_halt.xml',
              'aiscripts/interrupt.attacked.xml': 'native_gate_company_attacked.xml',
              'aiscripts/move.idle.xml': 'native_gate_far_rest_idle.xml',
              'aiscripts/trade.find.free.xml': 'native_gate_far_rest_trader.xml',
              'aiscripts/lib.boost.relations.xml': 'native_gate_company_boost.xml',
              'md/fleet_reconstitution.xml': 'native_gate_company_lost_ships.xml',
              'md/job_helper.xml': 'native_gate_company_yard_jobs.xml',
              'aiscripts/interrupt.restock.xml': 'native_gate_company_yard_supplies.xml',
              'aiscripts/order.repair.xml': 'native_gate_company_yard_repairs.xml',
              'extensions/ego_dlc_timelines/md/story_timelines_epilogue.xml': 'native_gate_raceship_payer.xml',
              'extensions/ego_dlc_mini_01/md/story_hyperion.xml': 'native_gate_hyperion_quiet.xml',
              'extensions/ego_dlc_timelines/md/story_timelines_epilogue.xml': 'native_gate_raceship_payer.xml',
              'extensions/ego_dlc_mini_02/md/story_unbihexium.xml': 'native_gate_envoy_article.xml',
              'extensions/ego_dlc_terran/md/story_hq_discovery.xml': 'native_gate_hq_story_players.xml',
              'extensions/ego_dlc_terran/md/story_terraforming.xml': 'native_gate_crew_talk.xml',
              'extensions/ego_dlc_split/md/story_split.xml': 'native_gate_split_story_players.xml',
              'md/story_paranid.xml': 'native_gate_paranid_story_players.xml',
              'md/x4ep1_mentor_subscription.xml': 'native_gate_hq_usual_way.xml'}

# Per-slot MD scripts of the cover (players/slots/cover_slots.h, native_gate_cover_slots): X4LAN_CoverP<k> for slots 2..8, each
# slot k's own by its name (the probe names it with gate.mpp_first(name, k) before the first tick), so its frames run in
# slot k's scope: the cover manager's voice lines for player k (native_gate_player_cover_manager.xml's X4LAN_CoverSay),
# "Cover exposed" and "Cover available", voiced on client k as the manager voices player 1's on client 1. Our own text.
COVER_SLOTS = tuple(range(2, 9))


def cover_slot_md(k):
    """md/x4lan_cover_p<k>.xml: slot k's own cover lines (exposed, available, activated as a faction, deactivated). Every
    slot's script hears each line; the one whose scope holds the named player (player.entity there is slot k's player)
    says it, X4's conditions for "Cover available" first."""
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Slot {k}'s own cover lines (tools/dev/native_gate_defaults.py cover_slot_md; players/slots/cover_slots.h). Its frames are slot
     {k}'s by the script's name: player.entity and player.computer are that player's, the voice is heard on its client. -->
<mdscript name="X4LAN_CoverP{k}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="Say" instantiate="true">
   <conditions><event_cue_signalled/></conditions>
   <actions>
    <do_if value="event.param.{{1}} == player.entity">
     <do_if value="event.param.{{2}} == 1506">
      <debug_text text="'[X4LAN] COVER_LINE slot={k} line=1506 player=%s time=%s'.[player.entity, player.age]"/>
      <speak actor="player.computer" line="1506" comment="Cover exposed."/>
     </do_if>
     <do_elseif value="event.param.{{2}} == 1507 and @event.param.{{3}}.exists and player.entity.hascontext.{{event.param.{{3}}}} and event.param.{{3}}.canhaveplayercover">
      <debug_text text="'[X4LAN] COVER_LINE slot={k} line=1507 player=%s time=%s'.[player.entity, player.age]"/>
      <speak actor="player.computer" line="1507" comment="Cover available."/>
     </do_elseif>
     <do_elseif value="event.param.{{2}} == 1501 and @event.param.{{3}}">
      <debug_text text="'[X4LAN] COVER_LINE slot={k} line=1501 player=%s faction=%s time=%s'.[player.entity, event.param.{{3}}, player.age]"/>
      <speak actor="player.computer" comment="Cover activated: Factionname">
       <text line="1501"/>
       <name value="event.param.{{3}}"/>
      </speak>
     </do_elseif>
     <do_elseif value="event.param.{{2}} == 1505">
      <debug_text text="'[X4LAN] COVER_LINE slot={k} line=1505 player=%s time=%s'.[player.entity, player.age]"/>
      <speak actor="player.computer" line="1505" comment="Cover deactivated"/>
     </do_elseif>
     <do_else>
      <debug_text text="'[X4LAN] COVER_LINE slot={k} line=%s said=no player=%s time=%s'.[event.param.{{2}}, player.entity, player.age]"/>
     </do_else>
    </do_if>
   </actions>
  </cue>
 </cues>
</mdscript>
"""


def ship_cover_slots(out):
    for k in COVER_SLOTS:
        path = Path(out) / 'md' / f'x4lan_cover_p{k}.xml'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(cover_slot_md(k), encoding='utf-8')
    ship_slot_relays(out)
    ship_timelines(out)


_TIMELINE_MODULES = None


def ship_timelines(out):
    """The Timelines rewards' MD (native_gate_timelines.py): X4LAN_Timelines and each slot's X4LAN_TimelinesP<k>; and the
    research a player earns, each slot 2..8's X4LAN_ResearchP<k> (native_gate_research_unlocks.py)."""
    global _TIMELINE_MODULES
    if _TIMELINE_MODULES is None:
        import importlib.util
        mods = []
        for name in ('native_gate_timelines', 'native_gate_research_unlocks'):
            spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + '.py'))
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            mods.append(module)
        _TIMELINE_MODULES = tuple(mods)
    for module in _TIMELINE_MODULES:
        module.ship(out)


# Each player's own relay (players/missions/mission_owners.h mpp_first by name, native_gate_missions_per_player): X4LAN_SlotP<k>
# for slots 1..8, slot k's own by its name (the probe names it with gate.mpp_first(name, k) before the first tick). A
# cue it signals instantly runs inside a frame of slot k's: in slot k's scope (slot 1: none), what it says, shows and
# plays is client k's, and a root instance it makes is slot k's. md/notifications.xml's kill reward goes to the player
# who earned it this way (native_gate_quiet_notifications.xml: the station's thanks, the bounty and its money notice).
SLOT_RELAYS = tuple(range(1, 9))


def slot_relay_md(k):
    """md/x4lan_slot_p<k>.xml: Relay hears [player, cue, param, answer table]; inside its frame (slot k's) it signals the
    cue with the param when that player is slot k's and is player.entity there (a frame of a slot without a player is
    refused its scope and sees player 1: it does nothing), and sets the table's $done for the caller's fallback."""
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Player {k}'s own relay (tools/dev/native_gate_defaults.py slot_relay_md; players/missions/mission_owners.h). Its frames are slot
     {k}'s by the script's name: a cue it signals runs as player {k}'s, its lines and notices on that player's client. -->
<mdscript name="X4LAN_SlotP{k}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="Relay" instantiate="true">
   <conditions><event_cue_signalled/></conditions>
   <actions>
    <do_if value="typeof event.param == datatype.list and event.param.count ge 4 and @global.$X4LAN_Players.{{{k}}} == player.entity and event.param.{{1}} == player.entity and @event.param.{{2}}.exists">
     <debug_text text="'[X4LAN] SLOT_RELAY slot={k} player=%s cue=%s time=%s'.[player.entity, event.param.{{2}}, player.age]"/>
     <set_value name="event.param.{{4}}.$done" exact="true"/>
     <signal_cue_instantly cue="event.param.{{2}}" param="event.param.{{3}}"/>
    </do_if>
   </actions>
  </cue>
 </cues>
</mdscript>
"""


def ship_slot_relays(out):
    for k in SLOT_RELAYS:
        path = Path(out) / 'md' / f'x4lan_slot_p{k}.xml'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(slot_relay_md(k), encoding='utf-8')
    ship_approach_slots(out)


# Each player 2..N's approach relay (native_gate_approach_players.xml): X4LAN_ApproachP<k>, slot k's own by its name with the
# tree flag (the probe names it with gate.mpp_first(name, k, 1) before the first tick): its frame runs in slot k's scope and
# is the root of a place tree of slot k, so a shared step of the world that player k reached (a DLC prelude's gate scene)
# succeeds as player k's, and what it starts is player k's until it waits again (players/missions/mission_owners.h).
APPROACH_SLOTS = tuple(range(1, 9))   # player 1 too: a scene it starts is its own


def approach_slot_md(k):
    """md/x4lan_approach_p<k>.xml: Fire hears [player, success cue, target, answer table]; inside its frame (slot k's) it
    signals the success cue with the target, as md.LIB_Generic's approach check does, when that player is slot k's and is
    player.entity there (a frame of a slot without a player sees player 1: nothing), and sets the table's $done."""
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Player {k}'s approach relay (tools/dev/native_gate_defaults.py approach_slot_md; native_gate_approach_players.xml). Its
     frames are slot {k}'s by the script's name and open a place tree of slot {k}: what the step's success starts is player {k}'s. -->
<mdscript name="X4LAN_ApproachP{k}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="Fire" instantiate="true">
   <conditions><event_cue_signalled/></conditions>
   <actions>
    <do_if value="typeof event.param == datatype.list and event.param.count ge 4 and @global.$X4LAN_Players.{{{k}}} == player.entity and event.param.{{1}} == player.entity and @event.param.{{2}}.exists">
     <debug_text text="'[X4LAN] APPROACH_FIRE slot={k} player=%s cue=%s target=%s sector=%s time=%s'.[player.entity, event.param.{{2}}, event.param.{{3}}, @player.sector.knownname, player.age]"/>
     <set_value name="event.param.{{4}}.$done" exact="true"/>
     <signal_cue_instantly cue="event.param.{{2}}" param="event.param.{{3}}"/>
    </do_if>
   </actions>
  </cue>
 </cues>
</mdscript>
"""


def ship_approach_slots(out):
    for k in APPROACH_SLOTS:
        path = Path(out) / 'md' / f'x4lan_approach_p{k}.xml'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(approach_slot_md(k), encoding='utf-8')


TABLE = load()
ON_KEYS = [e[0] for e in TABLE['on']]
DIAGNOSTIC_KEYS = [k for k, _ in TABLE['diagnostic']]
EXCLUDED_KEYS = [k for k, _ in TABLE['excluded']]
TUNING_KEYS = [k for k, _ in TABLE['tuning']]
CLIENT_LOCAL_KEYS = list(TABLE['client_local'])
PLATFORM_EQUIV_KEYS = list(TABLE['platform_equiv'])


_SRC_BYTES_CACHE = {}
_WRITTEN_INO_CACHE = {}   # (st_dev, st_ino, st_size, st_mtime_ns) -> src_key


def _read_src_bytes(src):
    key = str(src)
    cached = _SRC_BYTES_CACHE.get(key)
    if cached is not None:
        return cached
    data = src.read_bytes()
    _SRC_BYTES_CACHE[key] = data
    return data


def _link_or_write(src, dst):
    """Write static overlay file `src` into `dst` if missing or differing (never hardlinks to repo source)."""
    src_key = str(src)
    data = _read_src_bytes(src)
    if dst.is_file():
        try:
            st = dst.stat()
            ino_key = (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns) if st.st_ino else None
            if ino_key is not None and _WRITTEN_INO_CACHE.get(ino_key) == src_key:
                return
            if st.st_size == len(data) and dst.read_bytes() == data:
                if ino_key is not None:
                    _WRITTEN_INO_CACHE[ino_key] = src_key
                return
            dst.unlink()
        except OSError:
            pass
    else:
        dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(data)
    try:
        st = dst.stat()
        if st.st_ino:
            if len(_WRITTEN_INO_CACHE) > 4096:
                _WRITTEN_INO_CACHE.clear()
            _WRITTEN_INO_CACHE[(st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns)] = src_key
    except OSError:
        pass


def ship_md(out):
    """Copies the default stack's MD scripts and the stock MD/AI script patches only (a Linux bundle of a mixed session:
    X4 loads an extension's md/ and aiscripts/ on every platform, and the patches change what every client runs)."""
    source = LUA.parent
    for name in MD_FILES:
        _link_or_write(source/Path(name).name, out/name)
    for name, patch in MD_PATCHES.items():
        _link_or_write(source/patch, out/name)
    ship_cover_slots(out)


def ship_files(out, ui_files):
    """Copies the default stack's files into an overlay directory and returns ui.xml.files' new order: the defaults
    module first, then the default adapters, then the overlay's own entries (each once)."""
    source = LUA.parent
    for name in UI_FILES + MD_FILES:
        _link_or_write(source/Path(name).name, out/name)
    for name, patch in MD_PATCHES.items():
        _link_or_write(source/patch, out/name)
    ship_cover_slots(out)
    rest = [name for name in ui_files if name not in UI_FILES]
    return list(UI_FILES) + rest


def lua_literal(text):
    """A Lua constant (nil, booleans, numbers, strings, tables with [\"k\"]=, k= and positional items) as Python
    (None, bool, int/float, str, list or dict); placeholders such as @X4LANE_CLIENTS@ stay strings."""
    text = text.strip()
    pos = 0

    def ws():
        nonlocal pos
        while pos < len(text) and text[pos] in ' \t\r\n':
            pos += 1

    def value():
        nonlocal pos
        ws()
        c = text[pos]
        if c in '\'"':
            end = pos + 1
            out = []
            while text[end] != c:
                if text[end] == '\\':
                    end += 1
                out.append(text[end])
                end += 1
            pos = end + 1
            return ''.join(out)
        if c == '{':
            pos += 1
            items, named = [], {}
            while True:
                ws()
                if text[pos] == '}':
                    pos += 1
                    break
                if text[pos] == '[':
                    pos += 1
                    key = value()
                    ws()
                    assert text[pos] == ']'
                    pos += 1
                    ws()
                    assert text[pos] == '='
                    pos += 1
                    named[key] = value()
                else:
                    m = re.compile(r'([A-Za-z_][A-Za-z0-9_]*)\s*=(?!=)').match(text, pos)
                    if m and m[1] not in ('true', 'false', 'nil'):
                        pos = m.end()
                        named[m[1]] = value()
                    else:
                        items.append(value())
                ws()
                if text[pos] in ',;':
                    pos += 1
            if named and items:
                named.update({i + 1: v for i, v in enumerate(items)})
                return named
            return named if named else items
        m = re.compile(r'-?(?:0x[0-9a-fA-F]+|\d+(?:\.\d*)?(?:[eE][-+]?\d+)?)|true|false|nil|@[A-Z_]+@').match(text, pos)
        if not m:
            raise ValueError(f'not a Lua constant: {text}')
        pos = m.end()
        word = m[0]
        if word in ('true', 'false'):
            return word == 'true'
        if word == 'nil':
            return None
        if word.startswith('@'):
            return word
        return int(word, 0) if re.fullmatch(r'-?(?:0x[0-9a-fA-F]+|\d+)', word) else float(word)

    result = value()
    ws()
    if pos != len(text):
        raise ValueError(f'trailing text after a Lua constant: {text}')
    return result


def lua_text(v):
    """Python -> Lua constant text (strings single-quoted, lists in order)."""
    if v is None:
        return 'nil'
    if isinstance(v, bool):
        return 'true' if v else 'false'
    if isinstance(v, (int, float)):
        return str(v)
    if isinstance(v, str):
        return "'" + v.replace('\\', '\\\\').replace("'", "\\'") + "'"
    if isinstance(v, list):
        return '{' + ','.join(lua_text(x) for x in v) + '}'
    raise TypeError(v)


def strip_comment(value):
    """The value text without a trailing Lua comment (outside strings)."""
    quote = None
    for i, c in enumerate(value):
        if quote:
            if c == quote:
                quote = None
        elif c in '\'"':
            quote = c
        elif value.startswith('--', i):
            return value[:i].strip()
    return value.strip()


def parse(text):
    """key -> value text, last assignment wins (as Lua runs the file)."""
    values = {}
    for line in text.splitlines():
        m = LINE.match(line)
        if m:
            values[m[1]] = strip_comment(m[2])
    return values


def on(v):
    return v is not None and v not in ('nil', 'false')


def bare(v):
    return v.strip('\'"') if isinstance(v, str) else v


def modes(v):
    """A list value's items (stripped of quotes), or the single value."""
    if v is None:
        return []
    if v.startswith('{') and v.endswith('}'):
        return [m.strip().strip('\'"') for m in v[1:-1].split(',') if m.strip()]
    return [bare(v)]


def is_session(values):
    """native_gate_test with a slot pN, a port and a token (lane placeholders count: they are filled per client)."""
    slot, port, token = values.get('slot'), values.get('port'), values.get('token')
    return (on(values.get('native_gate_test')) and slot is not None and (re.fullmatch(r'[\'"]p\d+[\'"]', slot) or PLACEHOLDER.match(slot))
            and port is not None and token is not None and bare(token) != '')


def _conditions(values):
    clients = values.get('native_gate_clients')
    return {'@wire3': (clients is not None and bool(re.fullmatch(r'[2-8]|@X4LANE_CLIENTS@', clients)),
                       'needs the protocol 3 input wire (native_gate_clients)'),
            '@plan': ((values.get('native_gate_player_identity_plan') or '').startswith('{'), 'needs native_gate_player_identity_plan'),
            '@fixed': (bare(values.get('native_gate_lookahead') or '') != 'adaptive',
                       'protocol 5 (native_gate_lookahead=adaptive) excludes it')}


def unmet(values, needs):
    """None when every token holds, else the first reason (as D.unmet)."""
    conditions = _conditions(values)
    for token in needs:
        if token in conditions:
            if not conditions[token][0]:
                return conditions[token][1]
        elif token.startswith('!'):
            key = token[1:]
            if on(values.get(key)):
                note = TABLE['conflicts'].get(key)
                return f'excluded by {key} (on)' + (f': {note}' if note else '')
        else:
            m = re.fullmatch(r'([a-z0-9_]+)([=~]?)(.*)', token)
            key, op, want = m[1], m[2], m[3]
            v = values.get(key)
            if not on(v):
                return f'needs {key} (off)'
            if op == '=' and bare(v) != want:
                return f'needs {key}={want} (is {bare(v)})'
            if op == '~' and want not in modes(v):
                return f'needs {key} with {want}'
    return None


def plan_ships(values):
    text = values.get('native_gate_player_identity_plan')
    try:
        plan = lua_literal(text) if text else None
    except (ValueError, AssertionError, IndexError):
        return None, 'native_gate_player_identity_plan is not a constant table'
    slots = plan.get('slots') if isinstance(plan, dict) else None
    if not isinstance(slots, list) or not slots:
        return None, 'needs native_gate_player_identity_plan with slots'
    ships = []
    for k, slot in enumerate(slots, 1):
        ship = slot.get('ship') if isinstance(slot, dict) else None
        if not isinstance(ship, str) or not re.fullmatch(r'[0-9a-f]{16}', ship):
            return None, f'plan slot {k} has no saved ship (created ships cannot be piloted yet)'
        ships.append(ship)
    return ships, None


def derive(name, values, off, drop):
    """D.DERIVE: the derived default as Lua text, or (None, why)."""
    if name in ('@plan_ships', '@plan_stock', '@plan_nodevice'):
        ships, why = plan_ships(values)
        if not ships:
            return None, why
        return lua_text({'@plan_ships': ships, '@plan_stock': ['stock'] * len(ships), '@plan_nodevice': [False] * len(ships)}[name]), None
    if name == '@plan_window':
        try:
            plan = lua_literal(values.get('native_gate_player_identity_plan') or '{}')
        except (ValueError, AssertionError, IndexError):
            plan = {}
        tick = plan.get('tick') if isinstance(plan, dict) and isinstance(plan.get('tick'), int) else 20
        return lua_text([max(40, tick + 16), 72000]), None
    if name == '@families':
        guard = values.get('native_gate_ui_guard')
        groups = set(modes(guard)) if guard and guard.startswith('{') else None
        out = []
        for family in TABLE['families']:
            need, why = TABLE['family_needs'].get(family), None
            if need == 'native_gate_pilot_fire' and not on(values.get('native_gate_pilot_fire')):
                why = 'needs native_gate_pilot_fire (off)'
            elif need and need.startswith('guard'):
                if 'native_gate_ui_guard' in off:
                    why = 'needs native_gate_ui_guard (off)'
                elif groups is not None and need != 'guard' and need[6:] not in groups:
                    why = f'needs native_gate_ui_guard with the {need[6:]} group'
            if why:
                drop('native_gate_ui_replay:' + family, why, None)
            else:
                out.append(family)
        return lua_text(out), None
    raise ValueError(f'unknown derived default {name}')


def apply(values):
    """D.apply on parsed values (a new dict is returned). Report: bare, applied, explicit, off, skipped [(key, why, feature)],
    errors, and the effective values."""
    values = dict(values)
    report = dict(bare=False, applied=[], explicit=[], off=[], skipped=[], errors=[], session=False)
    if not on(values.get('native_gate_test')):
        return values, None
    if values.get('native_gate_defaults') == 'false':
        report['bare'] = True
        return values, report
    if not is_session(values):
        report['errors'].append('native_gate_test without a lockstep session: slot pN, port and token are required')
        return values, report
    report['session'] = True
    for key in ON_KEYS:
        if values.get(key) in ('false', "'off'", '"off"'):
            values.pop(key)
            report['off'].append(key)
    off = set(report['off'])

    def drop(key, why, feature):
        report['skipped'].append((key, why, feature))
    for key, value, needs, why_on in TABLE['on']:
        if key in off:
            continue
        if values.get(key) not in (None, 'nil'):
            report['explicit'].append(key)
            continue
        why = unmet(values, needs)
        literal = value
        if not why and value.startswith("'@"):
            name = value.strip("'")
            if name == '@credential':
                why = ('no credential in the session config (native_gate_wire_crypto = x4c1:...; relay --wire-crypto): the relay path is '
                       'plain UDP with the shared token')
            elif name == '@configured':
                why = 'not configured (an opt-in of every PC and the relay)'
            else:
                literal, why = derive(name, values, off, drop)
        if why:
            drop(key, why, why_on)
        else:
            values[key] = literal
            report['applied'].append(key)
    if on(values.get('native_gate_wire_crypto')) and bare(values.get('native_gate_lookahead') or '') == 'adaptive':
        report['errors'].append('native_gate_wire_crypto covers protocols 3 and 4; native_gate_lookahead=adaptive is protocol 5 (the relay refuses both)')
    if on(values.get('native_gate_wire_crypto')) and on(values.get('native_gate_peer_window')):
        report['errors'].append('native_gate_peer_window with native_gate_wire_crypto: ' + TABLE['conflicts']['native_gate_wire_crypto'])
    return values, report


def effective(config_text):
    """(effective config text, report): explicit 'off' lines become false, every applied default is appended. A config
    that is no session, or the bare gate (native_gate_defaults = false), comes back unchanged."""
    values, report = apply(parse(config_text))
    if not report or report['bare'] or not report['session']:
        return config_text, report
    lines = []
    off = set(report['off'])
    for line in config_text.splitlines():
        m = LINE.match(line)
        if m and m[1] in off:
            line = f'X4LAN_CONFIG.{m[1]} = false  -- explicitly off'
        lines.append(line)
    lines.append(f'-- session defaults (tools/dev/native_gate_defaults.lua, version {TABLE["version"]})')
    lines += [f'X4LAN_CONFIG.{key} = {values[key]}' for key in report['applied']]
    return '\n'.join(lines) + '\n', report


def same(a, b):
    """Two Lua value texts denote the same constant."""
    try:
        return lua_literal(a) == lua_literal(b)
    except (ValueError, AssertionError, IndexError):
        return a.strip() == b.strip()


def overrides(lines, base_text=''):
    """The lines (X4LAN_CONFIG.k = v) of a session block that differ from what the defaults would give with the base
    and the rest of the block: a line equal to its default is dropped. Comments and non-gate lines stay."""
    parsed = [(line, LINE.match(line)) for line in lines]
    context = parse(base_text)
    for _, m in parsed:
        if m:
            context[m[1]] = strip_comment(m[2])
    if not is_session(context) or context.get('native_gate_defaults') == 'false':
        return list(lines)
    kept = []
    for line, m in parsed:
        if m and m[1] in ON_KEYS:
            without = {k: v for k, v in context.items() if k != m[1]}
            values, report = apply(without)
            if report and m[1] in report['applied'] and same(values[m[1]], strip_comment(m[2])):
                continue
        kept.append(line)
    return kept


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    sub.add_parser('table', help='print the defaults table')
    e = sub.add_parser('effective', help='apply the defaults to a config and print it')
    e.add_argument('config', type=Path)
    args = p.parse_args(argv)
    if args.command == 'table':
        for key, value, needs, why in TABLE['on']:
            print(f'ON   {key} = {value}  needs: {" ".join(needs) or "-"}  ({why})')
        for key, why in TABLE['diagnostic']:
            print(f'DIAG {key} off ({why})')
        for key, why in TABLE['excluded']:
            print(f'EXCL {key} off ({why})')
        for key, why in TABLE['tuning']:
            print(f'TUNE {key} ({why})')
        return 0
    text, report = effective(args.config.read_text(encoding='utf-8'))
    print(text, end='')
    if report:
        for key, why, _ in report['skipped']:
            print(f'-- DEFAULT_SKIPPED {key}: {why}')
        for why in report['errors']:
            print(f'-- DEFAULTS_REFUSED {why}')
    return 1 if report and report['errors'] else 0


if __name__ == '__main__':
    sys.exit(main())
