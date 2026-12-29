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
