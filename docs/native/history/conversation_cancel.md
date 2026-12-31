# Conversation cancel: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/conversation_cancel.h`. Newest last.

## X4's one conversation, cancelled by any menu (3 Dec)

X4 has one conversation in the world. It is simulation state that every client holds alike. Opening a menu from the
UI first cancels it:
- Lua's OpenMenu (0x2d46a0), unless its fourth argument keeps the conversation;
- the menu by name, MenuHandler::OpenMenu 0x8c82f0, through 0x8c85f0 and 0x8c8550, unless their caller keeps it.

Each calls ConversationManager::CancelConversation (0x1179b10, with (manager, 0)) when the flag at 0x38f0a68 is set
and the manager at 0x38f0a60 is not idle, and opens the menu only when that call answers 1.

A menu is one client's own: the map a player opens with its key, the options menu of Escape, a menu another menu
opens. So player 2 opening the map while player 1 talked ended player 1's conversation on client 2 alone, and the
clients parted. The Escape case was found after the crew-hire desync of 3 Dec (see pilot_death's history).

## The rule

The cancel's entry is hooked. A call from one of the five menu-open call sites (told apart by the return address,
9.00 RVAs 0x2d4863, 0x8c8593, 0x8c86ee, 0x8c88af, 0x8c8c55) is decided from the conversation's owner (none: slot 1)
and this client's slot:
- another player's conversation: answered 1 without the cancel. The menu opens and the conversation goes on on
  every client.
- this client's own conversation: answered 0 and nothing is cancelled, so X4 does not open that menu (X4's own answer
  when the cancel fails). The owner ends a conversation through its menus (Lua CancelConversation), which are replayed
  for every client.

Every other caller (MD's cancel_conversation, the actions, the conversation's own flow, this gate) is X4's own and
passes to X4's code through a trampoline of the entry's first two instructions.

The entry's bytes are pinned, and each site is checked to be a call of the entry. When either check fails, the
module stays off and the status says why. The status counts cancel calls as kept, refused or passed.

## The talk's own page was shut by our late end (29 Dec)

A player's report (0.29.5.5): the police find forbidden wares in player 1's pocket, player 1 chooses 'cooperate', and the
police open fire. MEASURED in the whole logs of both PCs, sector loading off: the map was open when they answered. In step
76,920 the talk asked for its page (the player's own page, where the wares are thrown away), X4 shut the map for it, and the
map's closing opened X4's small menu by Lua's OpenMenu without the word that keeps the talk. That call is this module's
place 0, so the end of the talk was sent round and came in step 76,926, 0.17 s after the page: the page was shut under the
player's hands. X4's police wait for the end of the talk and then look for the wares; they were still there.

READING: X4's action open_conversation_menu (0xbf4320) only queues the page's event (0xb39a50); its Lua shows the page
behind the step, and shuts the menu that stood there. So whatever menu was open ends the talk that way: the map, or X4's
menu of a docked ship.

Now the menu slot of conversation_owner tells this module when a talk asks for its page on its owner's PC
(`cvc_page_asked`), and an end by place 0 in that step or the next two (`CVC_PAGE_STEPS`) is not sent: the menu change was
the talk's own. The page then stands until the player shuts it, and that ends the talk as before. The other PCs show no
page and send nothing. All other places, and place 0 at any other time, are as before. The CONVERSATION_OWNER row counts
them: `page=`.

## A menu opened during another player's talk was a menu of that talk (30 Dec, X4MP_TALK_MENUS)

MEASURED in the released 0.29.6.2 (talk308-0296s7-frommap, both logs in step to the last): player 2 opened the map while
player 1 talked; the talk ended, by goodbye or by a cancel; player 2 pressed Comm on that map: the map closed and nobody
answered. The same for player 1 behind a talk of player 2. A map opened anew called as it should.

READING: helper.lua asks the export `IsConversationActive` (`0x1b2480`: the manager's state is not 1) whenever a menu opens and
keeps the answer as the menu's `conversationMenu`. Such a menu's Comm goes on with the running talk
(StartSubConversationFromMenu) and begins none, its Back returns into the talk, its close cancels the talk (our entry above
refuses that), and it cannot be made small. X4 has one conversation for the world, so every open menu of every player counted.

Now a client whose player does not own the talk is told that none runs (`talk_menus.rs`; one nobody owns is player 1's, as
above). No other code of X4 asks the export. Each client's own answer: nothing of the world hangs on it. The owner's menus and
the talk's own pages are as before.

Row CONVERSATION_OWNER: `tm_armed` (1 ours stands, 2 X4's bytes are others: X4's answer stays), `tm_on`, `tm_asks` = menus opened
while a talk ran / of them during another player's. `X4MP_TALK_MENUS=0` is X4's answer, only counted. Tests: talk_menus.rs.
Game: talk308-KIT-frommap (rigs/v3-slots/talk308/mk308d.py), red on 0296s7. Not played with the cure yet.
