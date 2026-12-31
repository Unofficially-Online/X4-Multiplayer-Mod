# Conversation owner: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/conversation_owner.h`. Newest last.
Design: reports/LOCKSTEP-UI-MISSIONS-20261101.txt section 14.

## One conversation per process (first form, Nov)

X4 has one conversation manager per process (global 0x38ee230: its state at +0x1a0, 1 = idle; the current
conversation at +0x80). It is simulation state that every client holds alike, and MD's conversation cues act on "the
player". So far only slot 1 could talk: its menu calls were replayed and ran as X4's player on every client; slots
2..N were refused.

A conversation now has an owner slot:
- take: the apply of a replayed start (every client, the same tick) takes the conversation for its slot when the
  manager is idle and nobody owns one. Otherwise the start is refused, the same everywhere ("busy"). One conversation
  in the world at a time.
- may: a dialog choice, a proceed, a return or a cancel is its owner's alone. Another slot's is refused at the capture
  on its own client and again at the apply on every client. Without an owner (a conversation MD started by itself)
  slot 1 keeps what it could do before.
- release: once per tick (the probe's frame), the manager idle again after it left idle ends the ownership. An owner
  whose start never left idle loses it after CVO_GRACE ticks.
- again: the owner's own start or answer while the manager is still idle (its first one started nothing yet) takes
  it again from that tick, not "busy".
- events: while the owner is a slot k >= 2, the dispatch of the four conversation events (Started, NextSection,
  ReturnedToSection, Finished; vtable slot 2 of each event class) runs inside slot k's mission call scope with the
  generation open (mission_owners' mpp_call_enter, mpp_generate). The conditions of MD's conversation cues see slot
  k's player, and the instances they make are slot k's, so their later frames run in slot k's scope by the frame rule.
  A dispatch already inside slot k's scope only opens the generation; inside another scope it runs as it is (counted).

The start itself is the Lua core's: slot k's replayed StartConversationFromMenu signals the galaxy inside slot k's
scope with the generation open, and our MD cue ConversationStartSlot (native_gate_ui_replay.xml) runs
start_conversation there.

Fail closed: the four event vtables' type and dispatch entries are compared at the arming. A dispatch slot that is not
ours any more stops the probe, and the status says so.

## The owner's screen only (19 Nov)

A conversation's dialog and the menus it opens are UI, and they showed on every client: in a crew-hire run player 1's
hire map stayed open on player 2's screen. They are now held back on a client whose slot is not the owner's. The
conversation itself (the manager, MD, the events) runs on every client as before.
- dialog: the conversation manager's StartDialogEvent reaches the dialog menu through the listener the menu registers
  (NotifyOnStartDialog 0xb0ff30: UI::XAnark::AnarkStartDialogEventInterface, vtable 0x2bd2cd0). The event's dispatch
  0x974220 calls the listener's slot 322 (+0xa10) = 0xaf5270, which raises the Lua event 'startDialog' and nothing
  else. That slot is ours: on a foreign client it returns at once. StopDialogEvent goes on to every client: closing
  a dialog that is not shown does nothing.
- menu: open_conversation_menu (Scripts::OpenMenuAction 0xbf4320, the branch with a conversation) asks the UI through
  [[0x38f52b0]] slot 59 (+0x1d8, call at 0xbf4569) and then marks the manager (+0x1a5 = 1, simulation state). Slot 59
  of that object's vtable is ours: called from that site (return address 0xbf456f) on a foreign client it returns at
  once; the mark is made on every client. Every other caller of the slot goes through as it is. The site is pinned by
  its bytes: `mov rcx,[rip->0x38f52b0]` at 0xbf454f and `call [rax+0x1d8]` at 0xbf4569.

Without an owner every client shows it, as before. The menu interface is found at the arming; when there is none,
the menus show everywhere (status menu_absent) and the dialog is still the owner's.

## Conversation ends ran as player 1 (4 Dec)

X4 posts the finished event when the conversation ends as a due event (0x1176a40: PostEvent without the immediate
flag, on the actor and on the conversation manager) and delivers it at the next pass of due events, after the frame's
release had ended the ownership. Its listeners ran outside every scope, and a script nobody owns saw player 1 at every
player's conversation end (the trigger audit of 4 Dec: all three players' ends with player.entity = player 1; started
and next_section were right, they are immediate). With native_gate_conversation_ends the release keeps the owner as the
ended one for CVO_ENDED ticks, and a finished event's dispatch in that time runs as the ended owner's, before a new
owner's. The ended owner rides the join state (v2).

## Answers to notifications (7 Dec, 0.26.3 line)

An answer to a notification's question takes the conversation as a start does (the conversation the ship's script
starts next is that player's). But many questions start none: the Hyperion sighting's "press F to answer"
(story_hyperion.xml: a cutscene's interaction, its accept a mission) is answered and nothing talks. In a two-player
game player 2's answers took the conversation, the manager stayed idle, and for 150 ticks each every further answer
and every comm of both players was refused as busy (21 refusals). An answer's hold is now CVO_ANSWER_GRACE ticks
(about a second); the grace rides the join state (v3).

## With dynamic sector loading (24 Dec, 0.30.0 line)

`take_for` asks this PC's X4 whether the manager is idle, which with sector loading on can differ between the PCs. The
click now asks every PC first (`free`: nobody's, the asker's own take without a start is not free; ui_missions.md, "The
question first"); the rule at the apply is unchanged. `conversation_owner_take(k, 2)`: slot k's click was applied and named
a person this PC does not have.

## Getting up while somebody speaks, with dynamic sector loading (24 Dec, 0.30.0 line)

A conversation keeps its player in the seat, and on foot from going to the ship by the undock key. Every PC asked its own
X4 for that when it carried the key out (`cvo_blocks_stand`, and for player 1 X4's own key handler `0x71bac0` too). With
sector loading on a person who speaks by itself speaks only on the PC of the player near it (seen in a mission game: 76
steps on one PC, nothing on the other), and nobody owns such a remark, so it kept every player there: a key pressed in
that time would have stood the player up on one PC only. READING, not seen in a game.

Now the PC of the player who presses asks when it records the key (`cvo_key_kept`: the key, the scripted key and the
docked menu's button; on foot the undock key), and every PC carries out what was recorded. For player 1 X4's manager
reads idle around X4's own handler of the two keys (`cvo_talk_aside`, `cvo_talk_back`). With sector loading off nothing changes. The CONVERSATION_OWNER row has
`keys_kept=` and `talks_passed=`.

## Player 1 could not get up while player 2 talked (26 Dec)

A player's report, sector loading off: the host presses the key to get up while player 2 talks to a faction's
representative, and stays in the seat until the talk is over. READING: player 2's talk stands in the one conversation
manager of every PC, and X4's own key handler (`0x71bac0`, key 0x115; on foot the undock key 0xd3 by `0x71b190`) sends its
event only while that manager is idle. The hook on the event (`cvo_get_up_event`, 21 Dec) sits one step later and was
never asked. Players 2 and up do not go through X4's handler and could get up. Now `cvo_talk_aside` lays the state aside
around that one call with sector loading off too, when the talk is another player's (`cvo_talk_keeps(1)` says no): the
state and the owner are the same on every PC there. Player 1's own talk, and one nobody owns, still keep player 1.
`talks_passed=` counts the keys that went through, the same number on both PCs.

## Nobody could change the view while another player talked (26 Dec)

Found by reading the 93 places of X4 that ask the conversation manager, then MEASURED (view-0294g-talk): F1, F2 and F4 do
nothing on a PC as long as the other player talks (camera_mode= stays 0 from step 3,240 to 3,700 at player 1, from 5,540
to 6,000 at player 2) and work before and behind the talk. X4's handler (`0x122c070`: keys 0xb4, 0xb5, 0xb6, 0x106, 0x13e)
calls `0x9f9fe0`, `0x9fa3f0`, `0x9faad0` and `0x9fb120` without their 'force' word, and all four then return unless the
manager is idle. The keys act on this PC's own picture and are not recorded, so the PC decides for its own player:
`cvo_talk_aside_view` lays another player's talk aside around that one call (`pstk_local_run`, for real and scripted keys).
The player's own talk keeps the view, as in X4, and so does a remark nobody owns. 'Force' was not taken: it would also
pass a mission's ban of the outside view (player +0x6d92). `views_passed=` in the row CONVERSATION_OWNER counts the keys
let through, on each PC its own.

## A talk asked the camera of each PC (24 Dec, 0.30.0 line)

Players' reports of 21 and 22 December, six games, sector loading off: a talk on foot, and two steps later the partner
turns on the talker's PC only. The turn is simulation, so the PCs were apart from there on. X4's set-up of a talk
(0x117ae90) reads this PC's camera twice:

1. Its choice of the kind (0x117ada0) begins with "does this PC's camera show another view than the normal one"
   (camera +0x868) and then answers 4, whoever talks. Only answer 2 turns the partner and gives the talker the look at
   them. MEASURED in five games: mode=2 on the talker's PC, mode=4 on the other; two talks of the same games with mode=2
   on both PCs stayed equal. Now: when X4 answers 4 and its own remaining tests say the talker stands in the partner's
   room, the answer is 2 on every PC. The row counts it (camera=).
2. The direction of the turn (0x117b156) comes from this PC's camera. Since November the talker's own place stood in for
   it for slots 2 to 8, not for player 1: on player 2's PC the partner turned to player 2's camera (turn=0/1/0 on both
   PCs, one game). Now the talker's place for every player; a talk nobody owns takes player 1's.

C test: test_conversation_talk_kind. No game yet.

## A conversation left open held every save (26 Dec)

X4 saves no game while its one conversation is open (its check answers 6; 7 while one is about to begin). With one
player that is their own talk. Here one player who had clicked on a crew member and gone to the kitchen held the save of
everybody: a resync waited as long as the talk stood, a late join failed at once when two players or more were in the
game, and the autosave gave up after five tries. Seen in the long game on the build before 0.29.4.

The save ends it now: on every client at the same step, X4's own CancelConversation, the owner's Escape, in the owner's
scope (the replay core's `end_talk`, the probe's `X4LAN_TALK`). A resync, the save of a session that ends and a late join
end it at once; a save a player asks for only if it has stood for a while (below) since that save's
step (an autosave did the same, until the section after this one), counted in steps of the length they have there (a fixed 900 were 45 s at 20 steps a second and 11 s at 80), so that a talk somebody is having is not cut for them. The step is planned from the save's own step, never
from how the save went: the first form counted refusals, and a client whose disk still writes the save before is told
engine_save_pending instead, alone (read by another lane, before any game). The plan rides with a joiner. The player
whose talk it was gets one chat line. A conversation X4 does not let
its player leave stays open (X4 answers no), and the save says whose it waits for, as before. A late join with several
players is told `busy` instead of `not_possible` for the two reasons: the relay then asks for a later step, by which the
last words are spoken.

The while was half a minute, counted from the save's step alone. Now it is 90 seconds, counted anew at every click of the talk's own
player, three minutes behind the save at the most. Only clicks count: they run at the same step on every client. The
manager's own state (3 a voice, 5 the choices) was alike in every status row of four games, but a row comes only every 300
steps, so nobody has shown that a voice ends at the same step everywhere, and a talk ended at two different steps parts the
worlds.

## An autosave leaves a talk alone (26 Dec)

The half minute cut a talk a player was having (test game md-0295r-ship-2b, both PCs alike): the autosave was due at 2,570, the
partner spoke until behind 2,720, the choices stood open for some seconds, and at 3,140 the talk was ended. An autosave that
falls into a talk, a call or a scene (X4's codes 6, 7, 9, 10) is now left out, once, and the next one comes at its time. Every
client decides it from the same reports at the same step (`refusal_heard`, as a second try is decided): no clock of one PC and
no state of a voice in it. Row PERIODIC_SAVE left_out tick= for=talk|scene count= slot= why=, one a save; no error row, nothing
on the screen.

29 Dec: X4's code 9 is also a video call or a line somebody speaks. In r6-dock2-a-0296f13 a call of 1,000 ticks stood in the
way 20 ticks before the end of its last line, and the next autosave was a whole interval off. A client now says in its report
whether a full-screen scene is on (code 249, left out as before) or not (9): then the autosave is tried again every 300 ticks,
twelve times (a minute at 60 ticks a second, two at 30), and only then left out (for=call).

A talk that stood open at one autosave and still stands at the next, with no click of its own player in between, has nobody in
front of it: the second autosave ends it (CONVERSATION_ENDED save=periodic-t...), and is tried again while the last words are
spoken. At ten minutes between two autosaves an abandoned talk holds them for ten to twenty minutes.

Rows: CONVERSATION_ENDED tick= slot= save= taken=. Tests: test_native_gate_ui_replay EndTalkTests,
test_native_gate_milestones_probe, test_native_gate_join_lua. No game yet.

## A talk begun by a script of an owned sector (27 Dec, 0.30.0 line, sharing)

READING: with shared sectors a ship's script runs on one PC alone, and start_conversation in it (whoever a player scans
answers so) put the talk into that PC's manager alone. Its cues began there alone, and a mission script that asks whether
the player is in a talk went two ways. The owner tells the talk now, and every PC puts it into its manager's line in one step
(`perf/sector_owner/talks.rs`); `queued_for` gives it to the player whose script it was, as `execute` does for a script that
every PC runs. No game with a talk in it has been played with shared sectors yet.

## The talk of a player who left (27 Dec)

Seen in a police test with two players: player 2 clicked the police's call and left the game with the choice open.
On player 1's PC the conversation stayed player 2's, waiting for a choice, for the other 3,900 steps, to the end of
the game. X4 has one conversation for the world, so nobody could have started another, and no caller reaches a player
while one runs. `conversation_gone.h`: when the manager waits for its player (state 5, a choice; state 6, the menu the
conversation opened) and that player's rows have ended (dropped or absent: the input stream says so at the same step on
every PC), X4's own cancel ends it in that player's scope. Speech is left to end by itself. When X4 goes on to another
choice it is cancelled again 30 steps later. A conversation without an owner is player 1's. Row `CONVERSATION_GONE`.

Read in X4's code (`0x1179b10`, `0x1179610`), found by the second reader before it was played: many conversations of
the stories forbid the Escape (`allow_conversation_escape`, the manager's byte `+0x1a7`). X4 then adds no cancel
section, and a forced cancel sends the section chosen last once more: the story's step would run again, every 30 steps.
So the byte is set first, as that script action does it, and X4 leaves by its own cancel section (`forbade=` counts
them). The story waits for its player at that place.
Off: `native_gate_conversation_gone=false`.

## A talk that waits stays its own player's (30 Dec, X4MP_TALK_WAITS)

Asked by a player: can two players fly the same story in one session, each a copy of their own. Read in X4's code: the
script action start_conversation (`0xbc6fc0`) puts a talk in the manager's line (`+0x1c0`, 0x50 bytes a talk, a heap by
priority) and X4 begins the next one when no talk runs. The rule before this one remembered the player of one frame for 30
ticks. So
- a talk that waited longer than that (the talk before it was still open) began as nobody's: on every screen, and only
  player 1 could answer it;
- of two talks queued close together one took the other's player;
- what player 1's own scripts started was never marked: it showed on the other players' screens too.

Now every talk a script queues is kept with the called person's three words and the player whose frame queued it (0:
nobody's). When a talk begins, the one of ours that is no longer in X4's line is that one; of two for one person the older.
Nobody's stays nobody's, whatever frame runs by then. A talk we did not queue belongs to the running frame, never to an old
mark. X4 sets a talk up BEFORE it takes it out of the line (`0x1179ea0`, then `0x117e4c0`): `cvo_mode_slot` answers with the
line's first. One that leaves the line without a beginning is dropped as soon as no talk runs.

Alike on every PC: the frames, the line and the events come in the steps. No save can meet a waiting talk: X4 refuses it.
What this does not do: X4 still has one conversation. A choice left open holds the talks behind it until its player
answers, leaves (CONVERSATION_GONE), an autosave ends it, or the rule of the next section.

Row CONVERSATION_OWNER: `waits=on/queued/begun:late:mended:player 1's/lost/held:handed:followed/waiting now`. late = began after more than
30 ticks; mended = the old rule gave it to another player or to nobody. `X4MP_TALK_WAITS=0` is the old rule.

**A click only holds the talk (30 Dec, found by share-audit's reading).** A player's click or answer takes the talk before
X4 has begun anything: 150 steps for a click, 30 for an answer. When a story's talk of another player began inside that hold,
the holder kept it: player 1's story on player 2's screen, the same picture as without the list. Now one of ours that begins
under another player's name goes to that player, as long as the holder's own talk has not begun; the holder's waits in the line
under the holder's name and comes next. The set-up before it (the speaker's turn, the camera) asks the same. Player 1's own click runs in nobody's
frame, so a talk nobody's frame asks for while player 1 holds the talk is kept as player 1's. handed = begun in another
player's hold and given to its own. 'Not begun' ends with the start itself, not with the next look at the manager's state: between the
two the set-up would have named the one who waits behind (the C test's own check found it).

**The next talk begins before we see the last one over (30 Dec, found by a game).** md-0298talk-oberth-two3, both players on the
Oberth story with the list on, both logs alike to the last step: player 1's talk with Boso Ta ended at step 17,960, player 2's
stood in X4 at 17,961 and stayed player 1's; its page was shown on player 1's PC, and player 2 could not answer. The crew's
talk at 13,080 went the same way. X4 ends a talk late in a step; its manager (`0x1177d60`) begins the next one of the line at
the start of the following step, before our look of that step. No look saw it idle, so nothing let the owner go. Now the start itself tells:
X4 has one conversation, so one of ours that begins under another player's name behind a talk that ran means that one is
over, and the new one goes to its own player (nobody's to nobody). X4 delivers finished before started, so the finished event
is still the earlier player's. The set-up is also called inside a talk, for another speaker (`0x1176190`); it is the next
player's only while the manager's state is 1, the state from which alone X4 begins a talk. The three minutes of the next section count
anew when the open talk is another player's. followed = begun straight behind another player's talk and given to its own.

## An open talk that holds another player's ends after three minutes (30 Dec)

Measured in a test of the Oberth story by two players (md-0297e16-oberth-twoz, both logs alike): player 2 left a talk open at
step 3,789, player 1's own story talk waited behind it from about 3,900 and began at 9,020, when the second autosave had ended
the open one. X4 has one conversation for the world; a list of talks for each player would need a second manager.

`gate.conversation_owner_frame` now also says whose talk waits behind another player's (`cvo_waits_other`), and the probe
(`X4LAN_TALK.behind`) ends the open one 180 seconds after that began, counted in steps and anew at every answer of its own
player, 360 at the longest: X4's own cancel in its player's scope, at the same step on every PC (`S.end_talk`). It ends no talk
that holds nobody up. One X4 does not let its player leave goes on, and is asked again as much later. The player gets no line:
the person they called stands there to be called again. What a talk's voice does is not asked, only steps and clicks: when a
voice ends is not known to be alike on two PCs. A story's scene of more than three minutes without a question, in a talk that
may be left, would be cut; none is known.

Row: CONVERSATION_ENDED save=talk-of-K-behind-L, K the player who waited, L whose talk was open (0: nobody's). Off: `native_gate_conversation_waits_end=false`, and with
`X4MP_TALK_WAITS=0`, which knows no waiting talk. Tests: test_native_gate_milestones_probe
`test_a_talk_that_holds_another_players_ends_after_three_minutes`, test_conversation_owner.h `tcvo_talk_waits`,
waiting_talks.rs `another_players_talk_waits_behind_this_one`. No game yet.
