# UI construct: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/ui_construct.h`. Newest last.
The study: reports/LOCKSTEP-UI-CONSTRUCT-20261101.txt (static reading of the pinned 9.00 image; RVAs and layouts
only, own code).

## The plan as a record (Nov 2026)

The station configuration's confirm (SetConstructionSequenceFromConstructionMap(container, holomap), 0x1dc030) is a
claim of the build family (spec "IQ"). The plan the person edited lives in this client's construction map (the
holomap's behaviour +0x2c0, its sequence +0x300). At the capture its whole sequence becomes one record in a portable
form: per entry the construction ID (0 for an entry the station's planned sequence does not hold: every client draws
it at the apply), the macro and connection names, the predecessor's index and connection name, the 64-byte transform
as exact bits, the flags and the module loadout (X4's own conversion to a UILoadout, macro based). The record also
carries the station's planned sequence's fingerprint and the plot (size, centre bits) as the base the plan was made
against. The menu's local edits stay local; nothing runs at the capture.

Each name must find the same object again at the capture (the lookup the apply makes), and a predecessor is always
built earlier; otherwise the capture refuses and nothing runs anywhere.

## The apply

Every client, at the batch's apply (capture tick + delay, slot order): the base and the plot must still match (else
skipped plan_changed / plot_changed, the same everywhere); the station must be the slot faction's (coop: the player
faction; factions: the slot's own, inside the trade family's faction scope); the names resolve through X4's macro
database and the macro definition's connection table. Then X4's own commit path as the stock function walks it (own
code mirroring 0x1dc030): the container's build context and its build parent, U::BuildTask's constructor on a
sequence built from the record (X4's sequence copy makes the real entries, X4's converter makes each loadout), X4's
own validity test and delete. The answer is the station's planned sequence's fingerprint after the commit (0 when X4
made no valid task). It joins the batch hash, so a plan that took on one client only is a digest mismatch at that tick.

Connections are found as X4's plan import finds them: the lower-case name's 64-bit hash (basis 0x811c9dc5, multiply by
0x1000193 then xor), a lower bound over the definition's table sorted by that hash, an equal hash.

## The construction ID counter

Construction entry IDs come from one global counter (0x38f4dd0, under the lock 0x3d6b940). The construction map draws
from it while a person edits, on that client only. While the family is armed the counter is canonical at the edges of
this client's UI work: kept at a UI move's start and at the end of the probe's frame (applies), put back at the probe
frame's start and at the UI move's end. Its value joins the family's receipt (:C<hex>), so a draw this does not catch
is a digest mismatch, never a silent split.

## Scripted plans

gate.ui_build_plan (native_gate_ui_build_script 'plan', "macro,connection,pred,predconnection,x,y,z;...") makes the
same record without a construction map, for runs without people.

## Fail closed

The pins (every function called or mirrored, the layouts read), a holomap that is no construction map, a name that
does not resolve back to the same object at the capture, a plan over the limits: refused at the capture (nothing ran
anywhere). A fault at the apply: stop 164 (ui_fault).

## Player 2 takes back player 1's order at player 2's own yard (31 Dec)

Three players with a company each (sl-backs2-0298q10b, 8,071 steps, MEASURED): player 2 pressed eight times on player 1's order in
the own yard, and every PC answered `CancelConstruction skipped=gone`. The order stayed in the queue, paid once. Player 1 taking
players 2's and 3's orders back at player 1's yard went through.

The record names an order by its place and by a mark of its ship and its company (18 Dec). In player 2's menus two companies have
changed names: player 2's is "player", and player 1's bears player 2's ID. The mark put the first right and not the second, so no
PC knew the order. Now both are (`uibuild_task_company`), for players 2 to 8.

Not compiled and not played yet.
