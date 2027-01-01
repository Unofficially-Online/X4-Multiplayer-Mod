# Company accounts: history

What was found, and why the code is the way it is. The module: `players/factions/company_accounts.h`. Newest last.

## How X4 handles a container's money (9.00)

A container (ship, station) may hold an account of its own (container +0x700 its handle, +0x708 "own"). Money paid to
a container (Container::AddWares 0x400540, a sale's income among others) goes into that account when it has one
(0x173c80), else into its owner faction's (FactionClass::AddMoney 0x9dc550). An NPC ship carries one. When a container
becomes the player faction's, X4 drops the account, hands its money to the player faction and points the container
at the owner's account (0x3f8a00, 0x3f88e0).

X4 asks "is the owner the player faction" (g_PlayerFaction, global 0x38f4bd0; the owner is vtable slot 708, +0x1620)
at two places:

| Place | Region | Owner call | Destination |
|---|---|---|---|
| A: the container's owner update (Container vfunc 9) | 0x3f6464 | 0x3f646a | 0x3f64a3 passes g_PlayerFaction to 0x3f8a00 |
| B: the account's hand-over | 0x412461 | 0x412464 | `cmove rbx, g_PlayerFaction` at 0x412474, then 0x3f8a00(container, rbx) |

The pinned instructions (`g` is g_PlayerFaction):
- A: `mov rax,[rsi]; mov rcx,rsi; call [rax+0x1620]; cmp rax,[g]; jne; ...; mov rdx,[g]; call 0x3f8a00`
- B: `mov rax,[rdi]; call [rax+0x1620]; cmp rax,[g]; mov rcx,rdi; cmove rbx,[g]; mov rdx,rbx`
- C (below): `mov rdx,[rdi]; mov rcx,rdi; call [rdx+0x1620]; mov rcx,[g]; cmp rax,rcx; jne`

## 30 Nov 2026: a player 2 sale paid nothing

For a player 2..N's own faction (x4lan_player<k>) both places answer "an NPC's": its ship kept an NPC account and
what it earned stayed in the ship. In a live factions run player 2 sold wares and nothing reached player 2's account.

## 1 Dec 2026: the surplus hand-over (third place)

A breakpoint trace of a sale: the station pays the seller ship's own account (0x173c80, called from 0x40ed80 inside
Container vfunc 85, the account created when needed). Then 0x4123c9 hands what the ship holds beyond what its trades
need back to its owner, ONLY when the owner is g_PlayerFaction (owner call 0x4123cf, `mov rcx, g_PlayerFaction` at
0x4123d5, `cmp rax, rcx`, then 0x3f8320(container, amount, rcx, 0x16), or the commander's account). Player 1's 373 Cr
reached its account 3 s later; player 2's stayed in its ship. The same test decides a station's surplus.

## The fix

- At A and B the owner call answers X4's player faction of the moment when the owner is a player's own faction, and
  the place that then names the player faction as the money's destination names the owner instead. So a player's own
  company drops a ship's NPC account and receives its money exactly as player 1's company does.
- At C (the surplus) the owner call answers X4's own owner; the player faction X4 reads for the compare and as the
  destination is that owner when it is a player's own faction, X4's player faction otherwise.
- The answer depends on the owner alone, so it is the same on every client. In coop no container belongs to a pool
  faction, so nothing changes.
- The destination cell is written by every owner call and read by the stubs. The destinations are patched first:
  with them in and the owner calls still X4's, the destination is X4's player faction.
- The stubs on our page: the owner calls jump to `cacc_owner` / `cacc_owner_real` (a call site, so X4 expects the
  call's volatile registers gone). A's destination stub is `mov rdx, &cacc_dest; mov rdx,[rdx]; ret`, C's the same
  with rcx. B's starts with `jne` past the load, so rbx changes only when the compare said equal, as the `cmove` did.
- C's owner call crosses a 16-byte block, so it is written whole before the first tick (no compare-and-swap); nothing
  runs in the regions then.
- Fail closed: all three regions are pinned by their bytes (the calls, the compares and g_PlayerFaction's
  displacements). A refused arming leaves X4 as it is and the status says why; the probe then stops the session,
  since a company's income would otherwise be lost.

## What our stations offer, in the row (26 Dec)

READING of a report of 0.29.3.1: two PCs parted when a trader of a player's own station looked for a seller and found one
on one PC only. Every renewal of the station's offers had come in the same step on both. What stays behind in a station
when a menu asks on one PC (the table of its needs, the seconds of what it lacks) prices and sizes the offers of the next
renewal, and no row of a player's log held a price, a need or a lack. So such a difference could sleep for hours, and the
log of the parting did not say where it had begun.

`offers_sum.rs` adds to COMPANY_ACCOUNTS, every 60 steps, over all stations of the players' companies:

- `offers=` stations : buying offers : selling offers : stations whose needs are worked out.
- `offer_sums=` six sums: prices, amounts (for others at `+0x40`, which money cuts, and for the station's own traders at
  `+0x50`), needs, lacks with the second since when (all three lists, and those of the modules'
  queues), when the offers are next made anew, people.
- `own=` for up to 32 stations, by key: the first five, 16 bits each, then the bits of two numbers: what the station's
  people add to its modules' work (4 bytes, 0 to 1) and the second from which that may fall (8 bytes). Bits, because a
  rounded number would hide a small difference. The first row in which two PCs differ names the station and what differs.

Read only. X4's functions that look at offers bring the station up to date first (0x40a3f0 does), which would make what we
look at; so the lists are read as they lie: the offers' numbers at `+0x8f8` and `+0x910`, the needs at `+0x940` and
`+0x948` when `+0x931` says so, the lacks at `+0xaa8`. The stations come from the galaxy's lists by faction, as in X4's
GetAllFactionStations. Building sites are not among them.

MEASURED (a busy save, 9,440 steps, two PCs): the station's own list of lacks was empty at all four stations of the players
in all 217 rows. READING why, and what follows: a trader's search (0x426a20) also goes through the queues of the station's
production modules (0x764680: `+0x3d8`, 0x60 bytes an entry, three lists at `+0x40`), and a station that only waits for
wares has them there. So these are in the lacks too, each under its module's key.

READING: the needs are worked out from the modules' efficiency, and that takes the hull and the share of the people
(`+0xa48`, a number from 0 to 1). A change of a module's hull makes the station forget its needs in the same step (also
MEASURED, with 44 modules at once). The share is the one input found that moves without that: a page that asks on one PC
before such a move leaves the old needs there, and the next renewal of the offers prices by them. No game has shown this
yet. The share in the row tells from the log whether it moved between a look and a renewal; it falls only from the second at
`+0xa28` on. The offsets, the class number 0x4f and the way through the children were found byte for byte in X4 634655 as
well.

## 2026-12-26: whose offers a player knows

In a real game of 0.29.3.1 a trader of the headquarters found a seller on one PC and none on the other. X4's test "may these
two trade" had run once more on the first (MEASURED), so the seller had been passed over before it. What X4 asks before it
(READING): whether the player knows the seller's offers, whether the seller is willing, its docks, then price and amount. No
row, sum or save of ours held the first. The cause of that parting is NOT known; the row is there to show or to rule out this
one, and it changes nothing.

`known_sum.rs` adds to COMPANY_ACCOUNTS, every 60 steps:

- `known=` for each player: entries of the list X4 remembers stations in : still open : of them ending within 600 s : for
  ever : a sum of station and second.
- `known_last=` for each player the three entries that end last, station : second (its bits). An entry is written with the
  same length of time as all others of its kind, so the ones that end last are the ones written last.
- `radar=` how many stations have the byte `+0x3c8` (the radar sees them now) and a sum of their keys. If two PCs differ by
  one station, the difference of the sums is that station's key, mixed: every station of the save can be tried.
- `known_us=` microseconds all this took. Each PC's own number, never alike.

What the row does not say (READING): X4 asks the byte `+0x3c8` only of a thing whose owner the player knows; of any other it
asks the next one, `+0x3c9` (the player's own view), and only while the player steers a ship. Before both it asks a licence
of the seller's faction (0x726920, kind 0x13), with which every station of that faction is known. X4 asks all this of every
container, building sites and trading ships too; `radar=` holds stations alone, the list all of them. `open` and `within
600 s` go by the clock of the thread that writes the row: judge by the sums.

Not in the row either: the radar access a script gives for a while, and who wrote an entry. READING of the places: the list is the
map at `+0x7420` of the player's object (0x726610 asks it, 0x725510 writes it), the byte is asked by 0x6d5900. All of them
were found byte for byte in X4 634655 as well.

## 2026-12-26: which test passed a station over

`known_sum` shows one of the tests a search makes. The others (the seller's price and amount against the limits the script
hands in, its docks, the standing) left no trace either. X4's script action that looks for offers (0xb8f000) gives two
lists of filters to one function (0x7f31b0), at 0xb8fd22 for buying and at 0xb90009 for selling. READING: a list asks its
filters one after the other and stops at the first no (0x892260 for offers, 0x991b60 for stations), it goes to the search by
address, and nothing copies it.

`search_watch.rs` stands in the two calls. When the trader belongs to a player's company, `search_ask.rs` hands X4 a copy of
each list whose question is ours: the same filters, the same order, the same end at the first no, and that one is noted.
X4's own lists are only read. Everybody else's searches go to X4 as they are.

- `search=` 1 in, 2 not : searches of the players' own traders : everybody's : the own ones in one number.
- `searches=` those since the last row, the newest first, for as long as 1,600 bytes last: step : trader : offers found :
  their stations : offers that passed the script's list : their stations, then for each filter that said no `/` (to a
  station) or `+` (to an offer) its class (the table's place in the running image) : how often : a sum over the stations.
  Alike on every PC. Until 26 Dec the filter's first two words stood behind them; they can be places in memory, so the
  row was unlike in games that were in step.

X4 has tests of its own behind the script's list (READING, 0x7f31b0): the amount left for this trader once the
reservations are taken off (`excludeempty`) and the missions' offers (`excludemissions`), both on unless the script says
otherwise. Their no has no name here: more passed than found is theirs. A search for a seller's offer with
that seller given, or for a buyer's with that buyer, goes another way (0x40b6d0) and is not in the row; the opposite word
is only a test for wares. The counts begin with each PC's session: only PCs that began together are asked to be alike,
not a late guest or one that came back.

The limits a script hands in are among those words: for a trader of a station they come from that station's own buying
offer, so a no by price or amount can mean the buyer as well as the seller. A diagnosis only: when the calls cannot be
taken, the row says 2 and the session goes on. No game has shown it yet.

## 26 Dec 2026: what player 2's station earned stayed in the station

MEASURED in a game of 0.29.4 with a company for each player: a script put 500,000 Cr into each player's station. Player 1's
station gave its 500,000 to company 1 at once. Player 2's kept them to the end of the game (557,915 Cr after seven minutes).
Nothing was lost, but player 2 had to fetch the money by hand.

READING: after every change of a ship's or station's account (0x3f8b30) X4 tells the scripts that a thing of the player's got
money, and asks for that whether the owner is `g_PlayerFaction`. For a station of x4lan_player<k> that is true only inside
slot k's scope, and trade runs in nobody's. The script that hands the surplus over (md/notifications.xml,
PlayerOwnedMoneyUpdated) then never hears of it.

So the companies' stations are asked on the MD's clock, every 5 s, on every client at the same ticks
(native_gate_player_identity.xml, CompanyStationSurplus), by the rule of X4's script. X4's own place was left alone on
purpose: patched, it would tell every script, and it is one of the doors of players_property.rs. A script of a mod that waits
for that word still does not hear of player 2's stations; none of the three read so far does.

Not part of this: inside slot k's scope X4 does tell, and its script then paid player 1's company. That is a cure of its own
(native_gate_quiet_notifications.xml, `$accountholder.owner`). The two do not pay twice: whoever comes second finds the
station below its limit.

Not for a game with sector sharing as it is (READING, a second reader's): there the money of a far station is each PC's own,
and what makes player 1's payments the same on every PC (budgets.rs) stands at X4's event. A question by the clock has none.

No unit test and no game of it has run yet.

## What an order at a yard cost comes back (29 Dec 2026, issue 61)

A player 2 with a company of their own: the ships ordered at a yard that lacked hull parts were gone after an hour, and so was
the money. Found by von-Benette, who also offered a cure of the scripts (pull request 62).

READING (X4 9.00, build 634655). Three things come together:

- The yard's script gives a ship's order up after 40 minutes (warships) or 60, unless its faction is `faction.player`; so does
  the ship's own order Equip, 10 to 12 minutes behind the start of its wait. Both ask for player 1 alone. The scripts' half
  (`native_gate_player_refit.xml`, `native_gate_player_equip_wait.xml`) takes a player's own company, too.
- They do it with `remove_build` (0x439ca0), which gives nothing back to anybody.
- X4's cancel (0x43a080) does give back, but only when the order's faction is `g_PlayerFaction` at that moment. That is so for
  a cancel in a menu, which runs in the name of the player who pressed it. It is not when the ship is lost or its order ends
  (0x1079e40), when the yard is lost (0x4a0360, 0x11d8500), or when a script aborts a build.

`refund.rs` stands at the cancel and gives the order's own company what X4 gives player 1 there: the money, the other way
round when the yard had paid for what came off a ship (a cancel that gave only one way would let a company keep both), nothing
at a yard of its own, and the paint. X4's player faction is not exchanged for it, unlike in a menu's click: a fast session runs
scripts beside other work. Nothing is kept: X4's order holds what was paid, and X4 saves it.

`refunds=orders/cents to companies/cents from them/paints` in COMPANY_ACCOUNTS.

Not changed: where X4 gives player 1 nothing back, a company gets nothing either (`remove_build` at a refit whose missing
payment cannot be paid). A game with one shared company never comes here: its orders are the player faction's.

## What a yard of a player's company builds (30 Dec 2026, row 334)

A game with a company each: at the wharf of player 1's company player 2 could not order a ship; the page asked for
blueprints, and their log holds no order. What should happen: another player's company sells its ships as X4's own companies
do. Its yard builds what IT has the blueprints for, the buyer needs none, the price goes to that company, and every PC says
the same.

READING (X4 9.00). Four functions ask whether the yard's owner is `g_PlayerFaction`, and only then look into blueprints: the
ships of a yard (0x436d50), its parts (0x4354e0), "does it build this ship" (0x437b60, slot 769) and the yard's own list of
parts (0x43bf30, slot 1128), which is kept until something changes. For any other owner they go to 0x902210: the wares that
name the owner as their maker. No ware names a player's company, and for an owner without wares X4 takes those of ANOTHER
faction, drawn by `Random::U64` at every question, and then asks for licences. Hence:

- Player 2 at player 1's yard is shown ships of one faction and parts of the next. A ship without an engine cannot be ordered.
- Player 1 the same at player 2's yard. X4's own factions, too: they ask in a step, where `g_PlayerFaction` is player 1's.
- A yard keeps its parts from the PC, and the moment, that asked first.

`yards.rs` stands at the four. For a yard of a player's company X4's player faction is that company while X4 answers, X4's
player shows that company's library (the exchange of `research_owner`), and the flag "by blueprints" is set, which the caller
had left out because the owner was not the player's. Then both go back. The pathing pass and the radar that may run beside a
script are waited for first, as when a player's scope opens. On a thread of X4's helpers nothing is exchanged; `yards=` counts
it.

The buyer can be named, too. X4 goes by blueprints only when the buyer, or with none named the owner, is `g_PlayerFaction`.
The menu's lists of ships and parts name nobody or the owner. A preset ("medium") names the company of the player who looks
(`GenerateShipLoadoutCounts3` 0x1c7b60, through 0x4bd9d0). MEASURED on 30 December (kit 0298q5, two companies): at the other's
wharf the page showed the right ship and its parts, X4 wrote "has 2 engine slot(s) but there are no compatible items
available", and the page took no order, for either player. A buyer from a company of players now counts as the yard's own
company in these questions, as at player 1's own yard. X4's own companies are handed on as they are.

Whether a buyer is from a company of players was asked by the faction's name alone, and that is wrong in the menus of players 2
to 8: there their company and player 1's bear each other's names, so player 2's own company is called `player`. MEASURED in
sl-yard-0298q7 (31 December): player 1 bought a preset ship at player 2's wharf, it was built and paid; player 2 at player 1's
was refused as before, with X4's same line about the engines. X4's player faction of the moment counts as well now.

The second bar was the licence. X4 gives licences by the standing with a faction of its own; a player's company gives none,
and `HasLicence` is false between two of them for ever. In the menus' Lua a licence between players' companies counts as held
now (`native_gate_ui_inventory_core.lua`). X4 does not ask for one when it takes the order. At war the yard is closed to the
other player by the standing, as X4 has it.

A company can be without a library: its player is away, or the session's first steps have not made that player yet (player 2 is
there from about step 45). Such a company knows nothing, and no lot is drawn. THE LIMIT: while a player with a company of their
own is away, nobody can order anything new at that player's yards; orders that stand there already go on. A yard's own
list is not made at all then, nor on a helper's thread: X4 makes it anew only behind an order or an import, so one made by lot in
a continued game's first steps would stay.

`yards=in steps/in a player's menus/on another thread/lists left for later in steps` in COMPANY_ACCOUNTS; the first and the
fourth are the same on every PC, the second is each PC's own. THE THIRD ABOVE 0
IS RED: today's askers (the menus' Lua, script actions, a container's update and its offers, a loadout at its making) all work on
the frame thread. Whoever moves offers or loadouts to helpers brings the lot back on one PC, and has to give the company along.

What else becomes different: a yard of players 2 to 8 no longer builds for X4's factions what its company has no blueprints
for, and the script that orders a lost ship again asks there by the company's blueprints. Both are what player 1 has always had.

Not changed: one shared company (every yard there is `g_PlayerFaction`'s), and the prices.

sl-yard-0298q2 (30 Dec, 11,482 steps, MEASURED): each player ordered a ship at the own yard and got it. At the other's yard the
page stopped at our own licence question (`R.is_company`, a name that is not there; it is `R.companies.is_company`), and one
question in step 32 was still left to X4 (READING: player 2 had no library yet). Both are mended; no game of that has run yet.

### What a yard wants to buy, and a page that was open before the first step (31 Dec)

In a Continue whose player 2 had a yard's page open while the world was loading, player 2's wharf wanted 46,850 hull parts on
the one PC and 24,139 on the other, and the game parted at step 2,354 (sl-waitok-0298q8t, MEASURED; the same two numbers in an
older game without the wait's guard, and one number on both PCs when the page was opened behind step 1).

READING, X4 9.00: a yard keeps the average of the wares its ships need (container +0xa88, worked out by 0x43e6b0 while +0xa7a says
it is out of date) and offers to buy by it. When the list of its ships is empty it keeps none, and takes the mark away all the
same. In the first steps of a Continue player 2's company has no library yet, and our door answers with no ships: so the yard was
left without an average until something changed there. Where a page had asked beside the load the average was made already, and
the first steps did not ask again. That fits all the numbers there are: 24,0xx hull parts before a Continue, 46,8xx behind it on every
PC without such a page, 24,139 on the one with it. No game has shown the average itself yet.

X4 also asks whether the yard's owner is its player faction, and puts wares of a list of its own on top if so. In a step that is
player 1's company, in player 2's menus player 2's.

Now a step alone makes the average, in the name of the yard's company and not before its library is there (`yards.rs`, the fifth
door), as for player 1's yards. A menu gets what is there. X4 marks a yard's three lists out of date when it reads the yard
from a save (parts +0xa78, ships +0xa79, the average +0xa7a); before the first step we do that once more for the yards of the
players' companies, so whatever a page asked for beside the load is worked out anew, in the same step on every PC.

X4 keeps the list of a yard's ships as well (+0xa98) and would keep the empty one it gets while the company has no library. So a
list that was to be made is marked out of date again behind the question, and one that is kept stays: with a list there and no mark
X4 makes nothing. The rule is the same for a step and for a menu, or a look at the wharf of a friend who has left would mark
the list on one PC alone (found by share-audit's reading).

`yards=` has a fifth number, the yards of players 2 to 8 that had an average already when the first step began. It has to be 0 on
every PC: marking it out of date would not take it away before the library is there.

The way of building is X4's to choose: a company that has chosen none gets the one of player 1's race there, on every PC alike.

## A ship is paid once, and X4's companies pay at every player's yard (31 Dec 2026, row 361)

sl-yard-0298q8 (two companies, 12,920 steps, MEASURED in X4's own books, both PCs alike): player 2 ordered a ship at player 1's
wharf for 303,297 credits and paid them. When it was handed over 120 seconds later, 90,989 more went the same way, booked as
`sellship`. Player 1's ship from player 2's wharf was paid once.

READING (X4 9.00): the container's slot 268 (0x3f5ff0) hears that an order is done. At a yard of X4's one player faction it takes
the price from every buyer who is somebody else, for X4's own companies give nothing when they order: a new ship 0.3 of its price
(303,297 x 0.3 = 90,989), a refit and supplies all of it. X4 does not know the company of player 2 as a player's. So:

- players 2 to 8 paid a second time at player 1's yard, and only there;
- at a yard of players 2 to 8 nobody was asked for money at the delivery, X4's own companies neither;
- and their orders there had no price to begin with. Three of X4's scripts write one, or pay, only at "the player's" yard, and they run
  in nobody's name, where that is player 1's: `md/job_helper.xml` (new ships), `aiscripts/interrupt.restock.xml` (ammunition, units),
  `aiscripts/order.repair.xml` (repairs).

A company's own ships and yards run their scripts in their company's name (`native_gate_company_ai_frames`), so a ship of player 2
does not pay again in its own repair order.

`delivery.rs` stands in 0x3f5ff0. A company of players owes nothing at the delivery, whoever's yard it is: what is paid is paid at the
order, as for player 1. X4's own companies pay at every player's yard, with X4's own price, part and kind of payment. The three
scripts ask for any player's company (`native_gate_company_yard_jobs.xml`, `native_gate_company_yard_supplies.xml`,
`native_gate_company_yard_repairs.xml`). X4's notice about a repair stays player 1's own yards', since it lands in player 1's logbook.

A cancelled order gives back what was paid at the order (`refund.rs`); X4's own companies have paid nothing by then. One hole there
is closed too (READING): when a yard of players 2 to 8 gives an order up, its script runs in that company's name, and player 1's money
did not come back, because X4 pays its player faction of the moment and our rule left player 1 to X4.

A refit of one player at another player's yard is settled when the work starts, as at X4's yards (`native_gate_player_refit.xml`): crew
sold with it that has left the ship is paid for, crew the yard could not give is paid back. X4 leaves a player's own yard out, and that
had come to mean every player's yard. The logbook of the yard's owner names what the buyer paid, not X4's 0.3 of it.

`deliveries=orders not charged again/orders X4's companies paid for/cents they paid` in COMPANY_ACCOUNTS, the same on every PC.

Not changed: one shared company, and money that was taken twice before this.

Not compiled and not played yet.

## 1 Jan 2027: a ship sold at a yard that cannot pay it (row 530)

MEASURED (sale4-02993a, a company each, in step to its end): X4's map offers "sell ships" at another player's wharf as at a computer's.
The yard's own station account was empty. The seller got nothing and no word of it, and the ship was the yard's owner's and was recycled.
X4 pays first and hands over then. The payment (0x288450) is cut to what the account holds, and X4's menu does not look at what came
of it. X4's own companies have no account and pay from nowhere, so X4 has no words of its own for a yard without money. It will be
common: a player's yard keeps some 257,000 credits for itself unless its owner raises that, and X4 books the rest to the company.

`K.sale_short` (native_gate_ui_build_core.lua) asks the yard of a player's company for its money and refuses the whole sale when it has
less than the price: at the click, where nothing is sent, and on every client again at the apply, where the ships behind the refused
payment are skipped as unpaid. The seller reads why in one chat line
(`K.SALE_YARD_SHORT_SAID`). Row `SALE_YARD_SHORT tick= slot= at=click|apply count=`, with what was asked
and what was there; at=apply is the same on every client. Yards of X4's own companies are not asked.

With Dynamic Sector Loading and the players apart it is asked, too. Transfers of money are not checked there, for the clients may hear
of a sum some steps apart; here a client with another sum would have paid another sum before, and that parts the game as well.

1 Jan 2027, 10:20 AM: played, and it did nothing (sale530-0595w14, MEASURED: a yard with 257,400 took a ship of 765,642). The check asked
X4 for the yard with `ConvertStringToLuaID(assert(text,'no yard'))`: assert hands on its message too, X4 refuses a second argument
(`Invalid number of arguments (2, expected 1)` in both logs), so no owner was read and the sale was left to X4 without a word. The
tests' stand-in took any number of arguments; it is as strict as X4 now. Every sale at a player's yard writes `SALE_YARD tick= slot=
at= owner= price= has= answer=sold|refused` from now on, and `owner=unread` where X4 tells none.

1 Jan 2027, 11:45 AM: shown (sale530-0595w16s-c, both logs to 19,701): 765,641 asked, 257,400 there: refused, the ship stayed, player 2
had 0 credits before and behind; with 5,257,400 there: sold, 765,641 paid. The seller read the older line of a sale that was not sent
there: nothing was sold, check the selection or sell fewer ships. Since the owner's yes of 1 January, 1:40 PM, it is the right line,
alone: that yard belongs to another player and does not have enough money, and its owner can raise what the station keeps.
