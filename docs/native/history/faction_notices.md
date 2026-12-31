# Faction notices: history

What was found, and why the code is the way it is. The module: `players/factions/faction_notices.h`. Newest last.

## 4 Dec 2026: the trigger audit, class F

The audit of MD triggers found a class of company notices (16 kinds, 59 uses in 26 scripts: story_boron,
notifications, story_split, story_research_erlking, rml_buildstation and others). X4 tells "the player" about the
company's objects with a question and a post:

- question: is the object the player faction's? Its true owner (vtable slot 708, +0x1620) against g_PlayerFaction
  (0x38f4bd0), inline, or the same question as a call (U::IsPlayerOwned 0xf08b0, answer in `al`).
- post: if so, an event on the universe's player (universe 0x3d198f8 +0x230, U::Player) by EventSource::PostEvent
  (0x99a3f0), which MD hears as `event_player_*` on `player.entity`.

Outside every scope the universe's player is player 1. So:

- coop: every company notice went to player 1's listeners, also when player k's own ship traded, killed, collected
  or dropped something or was destroyed. Player k's own missions (listening on player k's entity) never heard it, and
  the scripts nobody owns heard it in player 1's frame (player 1's notification, player 1's reward).
- factions: slot k's ships and stations belong to its own company (x4lan_player<k>), the question said no, and
  nothing was posted for players 2..N (a station's build, a trade, a kill, a bomb).

## The fix

Each such question and its post become calls of stubs on a page near the image.

- Question: X4's answer, with the object recorded on the thread. In factions mode an object of slot k's own company
  (the owner of slot k's ship, as the attack module's owner answer `patk_owner_answer` finds it) is answered with
  X4's player faction of the moment and slot k is recorded. Not so the paid build plot's question at 0x7fead9: a help
  hint of this client's follows that post, so it only records.
- Post: the latest record of its own questions that said yes names the player. The object is slot k's ship (its
  pilot ship, or the ship its player sits in): player k. Else slot k's company: player k. Else X4's (the universe's
  player of the moment).
- On player k (k = 2..N) an immediate post first goes to the scripts nobody owns, inside slot k's scope with slot
  k's faction as the player faction (the shared listeners' forward `pvehk_forward`, as the attack module's
  `patk_post` does). Then X4's post runs on player k (slot k's own missions).
- A due (not immediate) post is X4's on player k: the event order delivers it later in slot k's scope and forwards it
  there (`pvehk_deliver_forward`). A walking player's due event that nobody of it listens for is dropped there
  (`pvehk_due_lookup`).
- A post on player k inside slot k's own scope (X4's universe player there) is forwarded the same way: the scope says
  whose deed it is. A notice about player 1's ship inside another slot's scope stays X4's, without the forward
  (counted as crossed).
- Deterministic: the same objects, slots, ships and owners on every client at the same tick. Off the frame thread
  X4's post is unchanged (counted as away).

Not covered: posts without a question before them or not on the universe's player: the build processor's ship and
station built events (0x39143e..0x391994), PlayerBuildTaskAdded (0x439b52), BuildCancelled (0x43a533, 0x43a545),
the resource collection at 0xbf6fd4, the money update (cured on 30 Dec elsewhere: company_books.md). In coop a station's notices stay player 1's: a company station
has no player of its own.

Pins: each post with its questions, from the first question to the end of the last post, and every site's bytes.
Installed at the session's start, before the first tick: sites that cross a 16-byte block are written whole then, as
the attack module does. The posts are swapped in first, since they are reached only through a question's yes. While
the sites are ours, another module's pin over one reads X4's own bytes. At the stop the page stays, so a call
already past a site still returns.

## 30 Dec: "is under attack" for an own company (0.29.7)

A player with a company of his own reported no log of his attacked ships. X4 tells the player in Object slot 125
(`0x6d0a80`): when the attacked object's owner is the player faction it runs the player's combat check (`0x70d280`, the
fight music of enemies near him) and posts PlayerOwnedAttackedEvent on the universe's player; notifications.xml writes
the logbook row, the ticker and the pilot's call from it. An own company's object was never the player faction's, so
players 2 to 8 were told nothing.

The question at `0x6d0a94` and the post at `0x6d0b5e` (across two 16-byte blocks, written whole at the start) are now
the 20th question and the 18th post. For slot k's own company the post goes to player k, the scripts nobody owns first.
Two differences from the other notices: the question answers for a company on the frame thread only (a post elsewhere
would tell player 1 of a ship that is not his), and in coop the notice stays X4's, slot k's own ship included.
A company whose player is not in the game gets no answer: its post would go to player 1.
Switch: native_gate_company_attacked (on by default). Counter: `attacked=on/moved/aside` (aside: asked off the frame thread, goal 0) behind `notices=` in mpp_status.
Player 1's combat check also runs for an own company's object, as it does for an own company's attacker
(pilot_attack); it changes nothing but his music, and only with enemies near him.

Not covered: the build storage's own version of the same (`0x3842b0`).

## 30 Dec: a finished trade is told once (row 304's game)

Three players with a company each sold two cargoes each (sl-trade-0297e16, 8,949 steps, MEASURED): nobody was told of another
company's trade, but the scripts nobody owns heard every trade of players 2 and 3 twice, one second apart, player 1's once. X4
posts `TradeCompletedEvent` with its own time plus one second and the flag 1 (0x40d8f0). The flag says that PostEvent MAY deliver
at once, which it does for a time that is due; the later one waits in the player's queue. We read the flag alone: forwarded at
once, and the queue's delivery in slot k's scope forwarded it again. Such an event is left to the queue now while its player is
seated. Nobody seated, or our part of the deliveries off (`pvehk_events_more` 0: a byte check failed or a fault was caught): the
delivery forwards nothing, so those are still told here, a second early, once. A slot's own missions listen on its player and
always heard it once. Limit: of a player who leaves the seat within that one second these scripts are not told at all. In X4's own scripts the counts of large trades
(`notifications.xml`, PlayerFactionTradeCompleted) were double, and so was whatever a mod does at a finished trade.

Seen in the same game and still open: X4's "Payment received" comes for player 1's sale alone (the money update above).
