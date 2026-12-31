# Own numbers: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/creation/own_numbers`. Newest last.

## 'Exchange wares' moved the numbers of all later orders (26 Dec)

Two players' games of 0.29.3.1 and 0.29.4 went out of sync after 320,000 and 372,000 steps at a station's own trader: on
one PC it found a seller, on the other none, with the same random numbers. The script (`trade.find.commander`) puts its
home's buying offers into a table with the offer as key and sorts them by need; wares of equal need stay in the order of
the keys, and X4 orders keys that are offers by their number (0xcca610).

X4 gives orders, trade offers, building tasks and boardings their numbers from one list (`AutoIDMap`, 0x6cf1750): a queue
of free places, taken at its head (0x47d050) and given back at its tail (0x47ac00). One number taken and given back on
one PC alone, and every later object has another number there. As long as the queue has not gone round once a later object
still has the higher number on both PCs; behind that (some 3,000 steps in a small new game, 17,000 to 40,000 in a busy
one) the places are mixed and the order of two offers can be another one on each PC. That is why no short test game ever
parted there.

Who took them, read from both players' whole logs (`IDMAPS`, `orders=.../next=`): the store ran apart nine times, each
time in the first row behind the page 'Exchange wares' between two own ships, opened on one PC. The page calls
`GetWareExchangeTradeList` (0x2b0750), and that makes an offer for each ware and direction (0x72e920). When the player
confirmed, every other PC made the same offers at the apply, and the count was the same again, though not the numbers of
what was made in between; when the player only looked, it stayed apart for good.

### Own numbers for looks

X4 has eight banks of 32,768 places in a list and never needs more than one or two. The last one is this PC's own: its
free places are linked among themselves, and around X4's own insert and remove the list's words (count, first, last free)
are exchanged for those of the own bank, under X4's lock. The number itself says to which it goes back. Whether something
is a look is the question the menu guard asks: the frame thread in a page, a dispatch, the picture or a view call, or the
picture's and the HUD's helpers; not an apply and not the gate's own frame. So every other taker is covered as well, such
as the map while it draws the wares of an inspected trader (0xde2c4f). That one is by far the biggest: in a busy save it
took 70 to 105 numbers a step for as long as it stood open, and the exchange page 5 to 13 a look.

### Two lists of exchange offers

Own numbers alone would have made it worse. X4 keeps one list for one pair of ships in the player's object (+0x8a5f8, the
pair at +0x8a610 and +0x8a618). The same pair asked again finds its offers there; another pair ends them first. At a
confirmed exchange our apply asks that list on every PC: the PC whose page was open found the page's offers, with own
numbers, and took none, the others took one for each. And a page with another pair ended the offers of the last apply:
shared numbers given back by a look. So the five words are exchanged around the question when it is not an apply's: the
applies' list is made by applies only. The order that is queued does not need the list's offer: it gets a deal of its own.

The applies' list stays behind in the player's object and is in no save. After a Resync everybody begins with an empty
one; somebody who joins a running session does not, and the next exchange of the same pair would take other numbers there.
A cure for late joiners has to empty it (0x894640) on every PC in the step in which the joiner's save is made.

### At the session's end

The own bank goes out of X4's list: `id_maps` lays the lists anew at the next load and refuses when a number above the
first bank is in use. The pages' numbers are given back before that, and the bank goes out whoever still has a number of
it (`own_left`, at the stop): X4's look-up finds nobody by such a number then, and its remove does nothing. The pages'
offers (some 100 bytes each) and the bank's memory (350 KB) stay behind once a session, because any thread can end a
session and only the frame thread may end an offer.

### The row

`NUMBER_STORE tick= on= armed= pages= applies= orders=given:used:free:next:last:sum:sum:sum accounts=... own_left=orders:accounts
own=taken:given:else full= by_looks=taken:given elsewhere= looks=...`, every 60 steps and at the stop. The same on every PC that began with the
others: `applies`, `orders`, `accounts`. Their three sums are over the next 1,024 free numbers, over the last 1,024, and over all
that was ever taken and given back, in its order; `next=` alone can be alike again while the order behind it is not.
`by_looks` is what a look still did to a shared list and has to be 0:0; `looks` names X4's functions on the way there.
`own` above 0 says that the module worked; its third number is of other takers than the exchange page: when one of them is
a station that writes its offers anew (0x4079e0), that look has to be stopped, not numbered.
`elsewhere` counts shared numbers taken on a thread that neither runs the step nor is known to look, and has to be 0.
`X4MP_LOOK_NUMBERS=0` leaves X4's way and counts all the same.

### Why an unknown taker gets a shared number

Turned round ("a shared number only where a step is known to run") the rule would need a list of everything that runs in a
step: X4's walk, its scripts and its events have no mark. A place missing there would give a thing of the simulation an own
number on every PC, and those differ by design, without a word. A look that is missing here moves the shared list on one PC,
and `orders` is unlike in the next row.

The map draws inside the picture's phase: its two drawing functions (0xdb8580, and 0xdc3a00 called from it) were met on
the way from GameRender::Move (map_specs.md), and 0xde21b0, which copies an inspected trader's trades, is called from
those alone.

### Beside owned sectors

Where sectors have owners the same three doors ask first whether an owned sector's work wants the number
(`perf/sector_owner/numbers.rs`). It takes from the same bank 7, so the bank stays in the list at the end while an order of
such a sector has a number of it. A shared number given back is laid aside there until every PC has told it.

The next free number of both lists is in the check of every step there (`step_word`, behind the runtime ID in its part):
a list that is unlike on one PC parts all orders, offers and building tasks made behind it. hl12-loop (0512) parted at 12,197
and heard of it 28 steps later, by a record another PC refused; near11-calloff was 29 numbers apart at 4,220 and heard nothing
before its Resync at 4,274. (The message of 69812fdeea names docks12-guest2 and near10-meet as well: wrong, their step checks
had parted long before, at 2,530 and 2,277.) Without owned sectors it stays out: with sector loading alone the lists are each PC's own from the first hundreds of steps on (ss-load-10).

## A player who joins a running session has the others' numbers (26 Dec, X4MP_JOIN_NUMBERS)

Read in seven games with a late join on 0.29.3 and 0.29.4: in all seven the next number of an order (`next=` of the
IDMAPS rows) was another one on the joiner's PC from its first row to the last. X4 numbers what it loads anew, in the
order of the file; the PCs that play keep the numbers and the order of the free ones they have come to. A plain Resync
puts it right, for there all PCs load the same save (36 of 37 rounds alike, the other one had the page 'Exchange wares'
open). Where a script takes the first of two offers that are alike, such players part.

The line with sector owners has the cure for its own need: an owner tells orders by number. Taken over from there without
owners: `filed` (the five calls of X4 that note or make what is loaded give it the number from the file) and the evening
of the free numbers (`evened`). New here:

- The offers of the applies' last exchange end at the save's step on every PC. They are in no save and hold numbers of
  the shared list, so the joiner's list could never be the same.
- Two words go with the save, banks and count of reuse, in the GATE record's `flags`, which nobody used: an older host
  sends 0, and the join is as before.
- A number of the saving PC's own bank in the file is refused (`strange`): what a page or the picture makes is in no save.

The row JOIN_NUMBERS stands behind the save's step on every PC, the joiner's as well: `banks`, `count`, `used`, `free`,
`next` and `sum` are to be alike. On the joiner `placed` is what has its number from the file; `twice`, `strange`, `left`
and `gone` are to be 0. When they are not the join goes on, and only the numbers are apart, as they were before.

X4's second list of this kind, the accounts, is not put in order, and after a late join its next number stays another one
on the joining PC (measured: 400dd beside 400ca, 0x13 apart for the rest of the game). Nothing goes by that number (read, 26
December): X4 keeps it in two places alone, the container (+0x700) and the faction's data (+0x2e0); all calls of the one
function that turns it into the account (`0x3178a0`) take it from there, to look at money or to move it, but for one that
reads a save (`0x490f10`: a map sorted by the file's numbers, the same on every PC); the five comparisons ask only whether
two are the same; and no script word gives an account, only its money. The row shows the list as `accounts`, so a
difference there is no fault. ACCT of the join says which account a container trades on.

Where X4 has no list (the C tests go through a join without X4 behind them) every call leaves it alone, and the row's
numbers are 0: the first build of this took the lock of what stood at the list's address without the image's base, and
the test program ended there. X4MP_LOOK_NUMBERS=0 changes nothing here: the list is X4's own, with or without our doors.

It does not mend players who came apart by a join on an older build in the same round.

## 2026-12-31: the same things with other numbers (`named`, `named_sum`)

Two PCs made the same three pieces of loot and the same cues in one step, in another order (event_order.md, the same day).
The world's sums hold names, not X4's numbers, so nothing was unlike for 12,700 steps; then the loot vanished by its age and
`dead_ids` told of it. In most games nothing that got a swapped number dies while the test runs.

`creation/named_numbers.rs` adds up, for each thing `world_created` names at the end of a step, its name mixed with its
number (row NUMBER_STORE). `named` counts them. What has a number of this PC's own is left out. `named` alike and
`named_sum` unlike: the same things, other numbers, from the step before that row on. Only the Rust half has it, the one in
the library. What is made while a save loads is not in it. With dynamic sectors a PC names what it alone decides for: each
PC's own then.
