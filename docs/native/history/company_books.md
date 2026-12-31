# A company's own lines: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/factions/company_books`
(Rust only). Newest last.

## Player 2 read player 1's logbook and messages (27 Dec)

Players of 0.29.5 with a company each: player 2 saw player 1's reputation messages, letters and logbook. X4 9.00 has one
logbook, one box of messages and one list of past notices in the whole game (three objects of one make, at 0x6cf18b8,
0x6cf18c0 and 0x6cf18d0), no line of which says whose it is, and since every PC runs every script, every PC holds all of
them.

Not taken: to write a line only on the PCs of its company. The host's save is what everybody has behind a resync, a late
join and a load, so the others' lines would be gone each time; and scripts read the messages (`player.unreadmessages`),
which must be the same everywhere.

So each line is marked with its company, and each PC's pages read a book that holds that company's lines only.

- The mark must go through X4's save, and be seen by nobody. A line of the logbook has a place for a picture's name that
  `write_to_logbook` always leaves empty and no page reads: `x4lan2`, `x4lan9` for everybody's, `x4lan:` for a cleared
  one. A message has its picture there, but its money is 0 and shown in whole credits: 2 cents. A notice has neither.
- One function of X4's makes every line of all three books (0xe308c0); the caller fills it in afterwards, so the mark is
  set a moment later: before the next line, before a page reads and before the book is saved (X4 lets its scripts run
  once more inside the save).
- Whose line it is: the owner of the script's cue, else the player whose ship's script runs, else the player in whose
  scope the script runs; else player 1 when the cue is about the player (reputation, ships lost, goods), and everybody
  when it is not (the war's letters, a mod's script).
- The pages' reads go through three functions no script uses (0xe322d0, 0xe32450, 0xe351a0) and three that count for
  themselves. They get the view as their argument. The first draft put the view in place of X4's book for as long as a
  page's function ran; player 1's pages can run beside a part of the step on another thread, so X4's own book stays
  where it is.
- A fourth reader, RemoveReadMessages, frees what it read by its place in the book: with a view it would have freed other
  companies' unread messages. No page of X4's calls it, a mod's may, so it hides the read ones now (found in review).
- "Clear" frees the lines in X4. On the host that would be every company's, for good at the next resync; it hides this
  company's now.

In one shared company no line is marked, none is hidden and no function is taken.

## Payments: a log for each company (27 Dec)

Measured on 0.29.5 (two companies, both PCs' own transactions page): both pages showed player 1's company's payments, and
the 4,000 and 5,000 credits company 2 was paid stood nowhere. X4's economy log (0x6cf1868) keeps one log for "the player"
(0x6a9120), and the end of every change of a company's account (0x9dc7a0) writes only when the company is X4's player
faction. That is another company while a building of that one is worked on: its payments then stood in player 1's log.

- X4 asks the owner of a log about itself only by virtual functions, so an object of ours stands for a company, for the
  writer (0x6a7b30) and for the page's two readers (0x6a8bd0 rows, 0x6a83a0 graph). X4 does the merging of rows, the
  balance, the other party and the pruning itself, as for player 1.
- Players 2 to 8 have no object of their own in a save that is loaded, so a log that hangs on one would be lost with each
  resync. X4 keeps the log of a station that is gone by a number, with its name and code; a company's log is made in the
  same way (0x6abd00) and named x4lan_player<k>. X4 throws such a log away, in memory and in the save, when it lies at the
  galaxy's own place (0x6aba90); so it is put into a cluster's.
- X4 throws it away with its last row, too: it is looked up by its name each time, never kept by its address.
- A row holds the account, not the payment; the page shows how far each row is from the one before. A log of X4's own begins with
  a row of the kind `init`, the account as it was. Ours began with the first payment, which so showed the whole account: 19,000 for
  4,000 (md-0296m5-own-g1). It begins with such a row now.
- Stations and ships with an account of their own: X4 logs those of its player faction (0x6a4650), now the other
  companies' too.

- The end of an account's change is one door for this and for players_property (`account_door.rs`): two hooks at one place
  shut each other out, and with sector loading nobody would have told the other PCs a company's money (share-audit, 27 Dec).
- X4's function also tells the scripts of the change, when the company is its player faction of the moment: that is how
  player 2's own act brings player 2's notice. So X4's function still runs, with the economy log's own byte that keeps it
  from writing (+0x48, asked first by 0x6a7b30) set for that call: the event yes, a row in player 1's log no.

Not covered: payments before this, and a payment to player 1's company while X4's player faction is another company (X4
leaves it out; it did before).

### 30 Dec: who is told of a payment (`payments/told.rs`)

Three players with a company each sold two cargoes each (sl-trade-0297e16, 8,949 steps, MEASURED): X4's "Payment received"
came for player 1's sale alone. READING: at the end of every change of a company's account (0x9dc7a0) X4 posts its
`MoneyUpdatedEvent` only when the company is its player faction of the moment, on its player of the moment; the notice, its
sound and its place among the past notices all come from the one script that hears it (`md/notifications.xml`,
PlayerMoneyTransfer). So player 2 was told of what their own hands were paid for and of nothing their ships and stations
sold. While a building of another company is worked on (its faction there, player 1's place) the word even went to player 1.

- The company says who hears it: the player whose deed is worked on when it is theirs, else its first player who is there.
  One event for one payment, as X4 has it, so a mod's script that counts payments counts right.
- It is X4's own event (0x30 bytes: the account before and after), queued as X4 queues it. The queue delivers it in that
  player's scope and hands it on to the scripts nobody owns; the notice shows on that player's PC only.
- For the companies of players 2 to 8 nothing is left for X4's function then, and it is not called: the row is ours since
  27 December. Where the event cannot be made (our deliveries off, another table in the image) it runs as before.
- Player 1's company while X4's player faction is another one (player 2 buys at player 1's station): X4 said nothing; told
  now, too. The row of such a payment is still missing.
- The same script writes the player's money into the game's one statistic: kept to player 1's company
  (`native_gate_quiet_notifications.xml`).

Not covered: a company none of whose players is there is not told, and of two players of one company one is told, as in one
shared company. `money_told` in the status row counts.

### 30 Dec, later: what a ship is paid for by itself passes another door (`thing_paid`)

The game for it (sl-trade2-0298q6, three players with a company each, 8,681 steps, MEASURED) had `money_told=0` and
`own_money=1/0/0/0/0` on all PCs: of six sales by the ships of three companies not one came to the door of the companies'
accounts. X4 told of player 1's two as always, and players 2 and 3 of nothing.

READING: a freighter has no account of its own; the handle at `+0x700` is its company's account. A payment between two ships
or stations (0x3f8210) changes that account at once and ends in 0x3f8b30, once for each side, never in the company's
0x9dc7a0. There X4 tells the ship itself and, when its owner is X4's player faction, the player, with a row in the player's
log. So the money was right and only the word and the row were missing. `players_property` has known this door since
24 December; the log of 27 December was seen working with payments a script made, which take the company's.

- 0x3f8b30 is the second shared door in `account_door.rs`, taken in a game of several companies as well as with sector
  loading. `players_property` gives up its own there.
- A ship or station that pays from its company's account: the row goes into the company's log and its player is told, as for
  the company's own door. X4's function runs before that, when the company is not its player faction: it tells the ship and
  nobody else.
- When it is (a sale by player 2's own hand, or a building of company 2 is worked on), X4 would tell its player of the
  moment and write the row into player 1's log. Then the ship and the company's player are told here, with X4's own event, and
  X4's function is not called.
- One with an account of its own is left to X4: its log is its own, its surplus goes to the company by
  `CompanyStationSurplus`.

Not played yet.

## 30 Dec: who is hostile to a company's ship (issue 79, `hostility.rs`)

X4 keeps a quarrel of two ships as a mark (a relation boost) on one of them, against the other's whole faction, and keeps it
off its player's ships. Four places ask for X4's player faction, player 1's company:
- `aiscripts/lib.boost.relations.xml` turns a boost against a player's ship round onto the other ship (isplayerowned). For
  the companies: `tools/dev/native_gate_company_boost.xml`, a contributor's change.
- The virtual function `+0x1708` ("does an attack change the relation", Object `0x6d5790`, Destructible `0x520300`) says no
  for a victim of the player's. A ship of player 2's company said yes: one hit made it hostile to the attacker's faction.
- The look-ups between two objects (`+0x1728`, `+0x1738`) read the OTHER one's mark when the asker is the player's. All 78
  tables of ships and stations hold Component's (`0x3e9770`, `0x3e9a30`), which hand the question on to who keeps the marks
  (`+0x1660`: who is at the controls); the five tables of persons hold Entity's (`0x555e70`, `0x556030`).
- The attacked-by handler `0x5203f0` weighs a stray shot of the player's fleet at a hundredth, of anybody else's at nothing.
  Left as it is: nothing for another company's fleet.

They belong together: with the scripts' part alone the mark lies on the enemy, a ship of player 2's company does not see it
and does not defend itself. The companies are known by the list of a step, not by X4's player faction of the moment.
Read, not yet played.
