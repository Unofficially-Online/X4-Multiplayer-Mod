# MD presentation: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/md_presentation.h`. Newest last.

## Why owned cues show on their owner's client only (Nov 2026)

MD runs on every client. A cue that belongs to slot k (a mission slot k accepted, the story of the start slot k took:
mission_owners) runs in slot k's scope on every client, and so did what it only shows: help texts, notifications, a
menu it opens, the cockpit tint, a screen fade, music, an achievement. Player 1 got player 2's hints and music.

Those are `Scripts::*Action` objects; the interpreter calls their vtable slot 3 (byte offset 0x18) with (action node,
exec state, frame). The module points slot 3 of each of the 13 actions at a wrapper. Inside an MD frame of a cue slot
k owns (mission_owners' frame rule `mpp_show_slot`: slot k's scope is open and an owned frame is counted, or the frame
is one of slot 1's own cues), on a client whose own slot is not k, the action is not run. Everywhere else the stock
function runs: on client k, in a frame nobody owns (the session's own story and the world's cues show on every client
as before), off the simulation's thread, before the session and after it. Arming refuses the whole module when any
vtable slot does not hold the 9.00 execute; nothing stays installed.

The actions change no simulation state by what they are for (UI queues, sound, the screen, the platform's
achievements). Whether one of them draws from the script's RNG stream or takes a runtime ID on the way is not read
statically: a run with an owned story compares the RNG and runtime-ID rows of the owner's client (ran) and another
client's (skipped).

Deliberately not here: spoken lines must run everywhere because their end is an event; only their voice is local
(speech_local). A mission's picture on the target monitor (play_cutscene) must run everywhere because its start is an
event the dialogue waits for (md_media). write_to_logbook (the logbook is in the save) and raise_lua_event (a Lua event
can be anything) run everywhere too.

## MD may not read this client's own screen (11 Nov)

`player.isinfullscreenmenu` is each PC's own answer: the property evaluator (Scripts::EvaluateKeywordProperty) calls
0x8cd710 (is any full-screen menu displayed; the export IsFullscreenMenuDisplayed jumps there too) at 0xcdaa75 and
stores its byte. 69 uses in 26 stock MD scripts wait or queue while a menu is open: hints, dialogs, the crew's ambient
use cases. In a two-player session one client had the map open: md/npc_usecases.xml queued a use case there and started
it on the other client, and the runtime IDs were one apart on every tick from then on (the hot-join logs showed the
cue FindUseCaseActors with 28 against 27 IDs).

While a session runs the call is `xor eax,eax`: MD sees no full-screen menu, on every client. What waits for a menu to
close does not wait (a hint or an ambient line can come while a map is open). The UI's own callers of 0x8cd710 are not
touched. `player.isinconversation` reads the conversation manager's state, which is the simulation's, and
`player.isinfullscreencutscene` (the call right after this one) reads a cutscene MD itself starts: both stay.

The status read the site before the gate's start had found the image and crashed both clients of the first run; the
status now prints zeros without an image, and the probe arms it after the gate's start.

## play_sound joins the actions (15 Nov)

A mission's alarm and its UI sounds played on every client.

## open_menu and a running conversation (3 Dec)

In a two-client wharf test at 150 ms round trip, player 1's hire conversation ended at one tick on client 2 only
("Next section: g_cancel"), and the clients parted there, in every run (0.25.1 had it too). Scripts::OpenMenuAction
(0xbf4320) opening any menu but the conversation's own (node type at +8 not 0x7f0) first cancels a running
conversation: with the flag at 0x38f0a68 set and the manager (0x38f0a60) not idle (+0x1a0 != 1) it calls
ConversationManager::CancelConversation 0x1179b10 (manager, 0) (0xbf457b..0xbf459c) and opens the menu only when that
answers 1 (the same branch as the menu by name in pilot_death). Player 2 docked at that tick: the cue
Notifications.Init.OnDocked is slot 2's, its open_menu ran on client 2 alone, and so did the cancel of player 1's
conversation, which is simulation state.

Now the cancel is decided alike on every client from the menu, the conversation's owner (conversation_owner; none:
slot 1) and the cue's slot k:
- a conversation of another slot than k: the action runs on no client (nobody's conversation is cancelled by player
  k's menu; X4's own answer when the cancel fails is not to open the menu);
- a conversation of slot k: client k runs the action (cancel, then menu); every other client cancels it as the action
  does (CancelConversation(manager, 0)) and shows nothing;
- no running conversation, the conversation's own menu, a frame nobody owns: as before.
The branch 0xbf4500..0xbf45a5 and the cancel's head are pinned; when they differ the menu rule is off (status menu=0)
and open_menu follows the owner rule alone.

## set_ambient_sound_state joins the actions (4 Dec)

(docs/P1_ONLY_CONTENT.md item A4.) It sets one global, 0x38f9d6f, that only the ambient-class voice gate 0x14f0460
reads (0x9ec1d0 resets it). An owned story's cue (gs_boron1, gs_terran2, gs_workshop, the timelines scenarios) muted
the ambient voices of every client, not only its owner's.

## Help of a frame nobody owns (7 Dec)

A frame nobody owns showed its help on every client. X4's help cues are about MD's player, which is slot 1's entity:
md/tutorial_global.xml checks from game time 2400 s, every 11-12 s, whether player.ship is within 8 km of a build
storage (NearBuildStorage: a docking hint, 15 s) or of a wharf or shipyard (NearShipyardHint: two pages, no timeout, it
stays until closed). In wharf tests both showed on client 2 too while player 2 was a cluster away; X4's widget system
then costs every client 5-6 ms a step (docs/WHARF-PERFORMANCE.md) for as long as the box stays, and on client 2 nobody
had a reason to close it. Now the help family (show_help, show_help_multi, show_help_overlay, remove_help_overlay,
remove_help) of a frame nobody owns runs on the client of the slot whose call scope is open (a player's own action that
MD answers with a hint, notifications.xml's docking refusals), else on slot 1's client; it is skipped elsewhere, as an
owned frame's help is. Switch: native_gate_help_per_player.

## The conversation's own menu runs on every client (18 Dec)

A player report of 0.27.1 (two players, a fresh coop game): player 2 talked to a passenger mission's person
(gm_transport_passengers.xml, "come on board"), and the clients parted 19 ticks after the choice. The choice's section
runs open_conversation_menu (the stock ship menu, PlatformUndockMenu mode movepassenger) in the mission's cue, which
player 2 owns, so on client 1 the owner rule skipped the whole action. But X4's action does more than show the menu: it
marks the conversation manager (+0x1a5), and when the half-second wait after a choice runs out the manager waits for
the menu (state 6) only where the mark was made; elsewhere it ends the conversation. Client 1 ended it (the pilot
part's UIMIS_1: c1.0 against c6.1 at that tick), refused the owner's ship pick 100 ticks later (not_owner), and only
client 2 took the passenger aboard (the person's parent differed in the census). The owner rule now never skips the
conversation's own menu (node type 0x7f0): X4's action runs on every client, and conversation_owner's menu slot hides
the menu itself on the clients that do not own the conversation. The same holds for every mission cue that opens a
conversation menu (the passenger and specialist transports, the mad scientist, dead drops, the build and fleet
requests, the stories' and tutorials' menus).

## A ship's message out of a sector another client works out (24 Dec 2026)

With sector owners a ship's script runs on one client only, so show_notification ran there alone: the owner rule held
the message of another player's ship back, and on that player's own client no script said it. X4's ship scripts say 13
of these (a trade done or failed, a found lockbox, an inspection, a recon find). Now the owner's client asks the rule
of this module for every slot and tells the message, with its values worked out, to the clients whose players would
have seen it (perf/sector_owner/player_news.rs); those run X4's own action with these values in the places of the
script's expressions. The owner sees its own at once, as before. The text is in the owner's language. Not covered: what
somebody says aloud (speak), and a notification that asks for an answer. Read in X4's code and scripts, not played yet.

## A notice of another company's standing (27 Dec)

Two players of 0.29.5 with a company each: player 2 read in their ticker how player 1's reputation rose. The notice
filter goes by the name of the cue the action belongs to ("Notifications.BaseRelationChanged" is a company's), and it
never got one. X4 runs a cue's actions in a frame of their own inside the cue's (the same script, SR_SAME), and that
inner frame gets no copy of the name while no trace rows are written, that is in every game. So each notice counted as
one of nobody's and was shown to all. `script_rng_frame_name` answers for such a frame with the name of the cue's own.
Only one thing goes by it: a notice about player 1 or player 1's company, run in nobody's scope, is not shown to a player
of another company (a money transfer: to one of another company than the payer's). In one shared company everything is as
it was, though the rule as it was written for 0.28.0 says more (player 1's own ship's notices to player 1 alone): some
20 kinds would have gone to player 1 alone from one day to the next, a deed of player 2 that is not recognised as theirs
among them (share-audit's reading). The test of the frames enters a cue's event and its action the way X4 does, without
trace rows.
