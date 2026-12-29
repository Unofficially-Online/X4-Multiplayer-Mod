# Speak order: history

What was found, and why the code is the way it is. The module:
`src/native/engine/determinism/scripts/npc/speak_order.h`. Newest last.

## 2026-12-27: lines that end in the same step

In a game of three (a company each, so three copies of the headquarters story) the scripts of step 2,434 ran as player
1's, 2's, 3's on one PC and as 1's, 3's, 2's on the two others. Each of the three cues waits for the end of its own
person's line: three speakers, three lines that ended in the same step. In a game of two, two lines due at 4,867.777 s
ended the one way at the host and the other way at the guest.

X4 9.00: `XLib::Ticker` (`*0x6cf15e8`) holds a tree of times (`+0x10` by game time, `+0x50` by real time), and under
each time a set of the objects due then. The set's insert (`0xcef90`) compares the objects' addresses, and
`FireDueTimers` (`0x14d26a0`, called by `Ticker::Move` `0x14d2620`) takes the set of the first due time out of the
tree and calls slot 1 of its objects in that order. `U::EntitySpeakData` is such an object; every running line asks
again 0.05 s after its last look, so all lines looked at in one step are due at one time again.

The scripts, their draws and their results were the same in every PC, only their order was not. What it can do: a cue
made by one of them takes the next runtime number, so two cues change numbers; and where two of them write one
variable (`md.$LastMentor`), the last one stays.

The set and its comparison are never changed. Right before a step the lines that share a time are taken out and put
back through X4's own two functions, each at a time of its own: the last by its speaker's shared ID 1e-7 s ahead of
the shared time, the one before it 2e-7 s, and so on. Whether a line is over is decided by the unpaused clock at the
look, not by the time the timer stood at, and every PC does the same with the same numbers. Only the timers of the next quarter of a
second are walked; more than 256 lines at once: X4's order stays, `full` counts it. At a late join the joiner takes the times as they stand at the session.

## 2026-12-27: what else is in the tree (reading)

share-audit asked whether two ships' work can share a moment there too. X4's timers know 39 classes: the spoken line, 35
kinds of `U::Action`, the mission manager, the online manager and XOn's service. The actions are the player's prompts:
`ContainerTradeAction` (`0x35b0c0`) checks the relation to the player's faction, `ProcessRecyclableAction` (`0x365dc0`)
says "player is not towing target". Their timer (`0x472cb0`, `0x472d60`) puts itself in again 5.0 s on and posts
`ActionStateUpdatedEvent`, for the prompt's text. The mission manager's one timer is the guidance of the mission that PC
shows. So the spoken line is the only one of the world.
