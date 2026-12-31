# The order in which a station's offers are looked for: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/scripts/offer_order`. Newest last.

## 26 Dec: a trader that bought another ware on one PC

Two players' long games went out of sync at one trader each: its search for a trade ran with the same numbers, the same
draws and the same offers in the world on both PCs, found a trade on one and none (or another) on the other. Everything
the logs keep of the stations was alike.

The numbers of the offers were not. The store that gives them out (0x6cf1750, the numbers of offers, deals, orders,
building tasks and boardings) had run apart many hours before (measured: the row IDMAPS, `orders ... next=`). In all
rounds of players where it ran apart, the page 'exchange wares' between two ships of their own had been opened on one PC
in the steps before (measured); X4 makes offers for that page. In all other rounds the store stayed alike to the end.

## What X4 does (9.00, read in the code)

- In a script an offer is its number (value type 0xb); two of them compare by it (0xcca610).
- The number is a place in the store and how often that place was used. A freed place goes to the end of a queue, so
  after the first round through the queue a later offer can have a lower number.
- `$table.keys.sorted` (0xca7770) copies the keys as they stand in the table's tree, that is by their numbers, and then
  sorts them by their values (0xd3cdf0, called at 0xca79c8). Up to 32 keys that is an insertion sort (0xd42ab0), which
  leaves equal values as they came; above that the outcome still hangs on nothing but the values and the order before.
- Three scripts of X4 keep offers as keys and sort them so: a station's trader (`trade.find.commander`, need = what is
  there of what is wanted, and a half more for a primary ware: two empty stores are always a tie), a station's miner
  (`order.mining.routine`) and a ship that fetches supplies (`order.restock.getsupplies`, by the distance alone: all
  offers of one station are a tie).

## What was not done

- The comparison itself is not changed. `order_canon` does that for wares, factions and macros, which live as long as
  the game. An offer can end while it is a key: its station and ware can no longer be read, its place in the tree would
  be another one than before, and X4 would not find its own entries.
- `keys.list`, `keys.random`, `keys.first` and `keys.last` still follow the numbers. No script of X4 uses them with
  offers as keys (read; a mod may).

## Where sectors have owners

There the numbers are each PC's own by design: an owned sector takes its offers' numbers from a part of the store that
only this PC uses. A trader in a sector without an owner runs on every PC and sorts its home's offers, and the home often
lies in an owned sector. So there this order is the only answer.

- `oo_*` counts the lists every PC makes, so all that is said to be alike below holds there, too. The lists that a script
  of an owned sector makes stand in `oo_own` (lists:ties:nanoseconds:longest).
- Objects as keys have the same fault there: what an owned sector made has another runtime ID on every PC, and a table's
  keys stand by it. Lists of objects (`keys.list`, `keys.sorted`) and the n-th of them (`keys.{$n}`) go by the key all
  PCs share (`objects.rs`, the fields `ob_*`). Read in X4's scripts, the order of such keys matters at few places: the
  stand-by ships of a defended area (sorted by the time each was sent there, often the same), the ships a supply ship
  repairs one after the other, a boarding's marines, a job's shipyards of equal cost.
- Known and not told apart: the cues of a player's own course run on that player's PC alone. A list such a cue makes
  counts as everybody's, and the sums are unlike from then on although nothing is wrong.
- `ob_nameless` is to be 0: an object that a list of every PC holds and that has no shared key.
- Left as X4 does it: the building tasks of a terraforming project, which stand by their numbers when it is called off.

## What it does not mend

The store itself still runs apart when a menu makes offers on one PC, or when a client joins later: its store is laid
anew at the load. That has its own cure. This one takes away what the numbers decide, whatever moved them.

## The row

In PATH_PARALLEL, `oo_*`; the fields are described at `fields`. `oo_armed=1` says that it stands. Alike on every PC:
`oo_lists`, `oo_keys`, `oo_ties`, `oo_gone`, `oo_sum`, `oo_last` (not under sharing, where each PC runs the scripts of
its own sectors, and not for a client that joined later). `oo_x4` sums the same lists as the numbers of this PC would
have put them: unlike on two PCs whose `oo_sum` is alike, it shows a place where they would have parted. A tie alone
shows nothing: our order has nothing to do with the numbers, so every second tie stands otherwise than X4 would have it
on all PCs alike. `oo_even` counts pairs that are alike in all that every PC knows; there the number still decides.
