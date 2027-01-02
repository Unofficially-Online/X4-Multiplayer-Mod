"""The restart after a desync, the resync (0.26.3; docs/NETPLAY.md "Restart after a desync").

A netplay game that goes out of sync goes on, every player is told at once (the probe's mp_menu.oos_watch) and the host's page
says so. The host presses Resync when ready (the session page, Escape, Multiplayer session), and if nobody does, the host's
launcher starts the same after BY_ITSELF_S without a break out of sync (the owner, 1 Jan 2027; by_itself_due. From 9 Dec to then
it was the host's button alone: the restart at the split had cut an afternoon's play several times, into games that split
again. So at most BY_ITSELF_MAX of them in BY_ITSELF_WITHIN_S, and X4MP_RESYNC_BY_ITSELF=0 on the host's PC leaves it out): the game is saved, the session ends for everyone, the host's launcher continues that save as a new
game by itself and every other launcher joins it again by itself, and a few minutes later everyone plays the same game
again, in sync, where they were (the continue gives every player its ship, place, inventory and mission back). The
automatic restart of 0.26.4 (at the split, no click) is opt-in: X4MP_AUTO_RESTART=1 on the host's PC (auto_mode).
In every mode (the master's relay, direct, LAN).

- The host's launcher (Watch, role 'host'): the host's Resync on the session page (RESYNC; never refused, no loop guard),
  or, with the automatic mode on, the game's first desync (its client's sync view: SYNCVIEW_OUT; its own relay: DESYNC)
  when allowed (allowed(): not within RECENT_S of this launcher's previous automatic restart, at most MAX_RESTARTS in
  WINDOW_S). A press waits for a desync save made after it (the probe asks one at the press: the game continues from
  where the players are, not from the split), it tells
  the relay '1' (every page: "Resync: the game is saved and restarted for everyone."), waits for its
  own desync save (the probe asks it at the first desync and at the press, every client at one tick; X4 refusing it during a call or
  cutscene is retried there; the launcher watches the collected file, never a row), then tells the relay '2:<where>'
  (where_word: the continued game's code, the host's lobby port and addresses). Every client then ends its session
  (cause resync) and its launcher closes X4. The host's launcher waits for its relay to end (every client left), and its
  next round (next_round) continues the save: CONTINUE of desync-t<T>, the same mode, name, port, invite token and player,
  started by itself once every player of the old session is back or START_AFTER_S after the lobby opened (the missing
  ones parked).
- Every other launcher (role 'join'): its client's RESYNC_END_SEEN row says where; it closes X4 once its own desync save
  is collected (at most JOIN_SAVE_WAIT_S), and its next round joins again: a LAN game by its invite (the same token), a
  master game by the host's address (direct: its lobby answers with the code) or the code (the master keeps it for the
  continued game), waiting for the host's lobby to open.
- Automatic mode, a restart nobody pressed: no desync save within SAVE_FALLBACK_S (9 Dec: X4 refused it for 133 s while a story's comm video played line after line):
  the newest other save of this game's run (a periodic, milestone or person's save: fallback_save) is continued instead,
  the play since it lost; the page says so. After the host's press it is never taken by itself.
- The host's Cancel, a save not made within SAVE_WAIT_S and no earlier save, a relay that cannot be told (the master's relay before this
  release): the relay hears '0' (or nothing) and the game goes on as before, out of sync, the desync save kept.
- Whenever the game goes on out of sync (no restart: refused by allowed(), failed or cancelled), the host's page says so
  for as long as the session runs and what to do (advice(): Resync, or stop and continue a save; after a split soon
  after a restart or a third in 30 minutes, the newest save of the game from before a split, savedgames.in_sync_save,
  since a desync save of that line would split again), and every client's probe tells its player once, in one short
  chat line (mp_menu.oos_watch; 12 Dec: no repeats). 9 Dec: a game continued after a desync split 6 s in, the rule of the
  time (no automatic restart in a game's first 2 minutes, counted from its lobby's start) kept it from restarting, and
  both players played on in games that differed with nothing on their screens. The loop guard now counts restarts, not
  the game's age: a fresh game that splits at once is restarted, a restarted one that splits again soon is not.
"""
import json
import os
from pathlib import Path
import re
import threading
import time

from . import failedjoin, joinwords, perflog

RECENT_S = 600         # no automatic restart within this long of this launcher's previous one (a restart takes about
                       # 4 minutes: a game that splits again within some 6 minutes of coming back is a loop)
WINDOW_S = 1800        # at most MAX_RESTARTS automatic restarts in this many seconds (this launcher, every round)
MAX_RESTARTS = 2
SAVE_WAIT_S = 180      # the host's desync save, from X4's last word that it refuses it (during a call: the probe tries again
                       # every 20 steps, 400 times, and says when it stops: 25 Dec, a game at 12 steps a second was given up
                       # 73 s before its save)
SAVE_FALLBACK_S = 60   # no desync save by then (a call or cutscene that never paused): the newest earlier save of this
                       # game restarts it instead (fallback_save), if it has one; else the wait goes on to SAVE_WAIT_S
END_WAIT_S = 40        # after '2': the host's client ends at once; its relay ends when every client left (30 s at most)
JOIN_SAVE_WAIT_S = 30  # a joiner's own desync save still being collected when its session ends
START_AFTER_S = 90     # the continued game starts without a missing player this long after its lobby opened, unless
START_HOLD_MAX_S = 300 # that player's launcher said it is on its way back (X4 restarting: nethost.start_after_due): then
                       # at most this long (a slow PC's X4 restart; the joiner itself looks for REJOIN_WAIT_S)
REJOIN_WAIT_S = 480    # a joiner looks for the continued game this long (the host prepares it, its X4 restarts: 9 Dec
                       # about 3 minutes from the joiner's round to the host's registration; a busy save takes longer).
                       # Its upload is waited for after that, on its own clock (netjoin.UPLOAD_WAIT_S)
LOAD_WAIT_S = 20       # the continued LAN game loads this long after every player is back (a first game: 30 s). A
                       # joiner is 'ready' once its X4 process is up, its page some 10-20 s later: with 10 s (rj2a) its
                       # config was written before the page (the player sees X4's own menu until the load)
SWITCH = 'X4MP_AUTO_RESTART'          # '1': the automatic restart at a split (opt-in); else MANUAL: the host's Resync only
RIG_SWITCH = 'X4LS_AUTO_RESTART'      # the same for test rigs (laptop_run passes X4LS_ only)
RECENT_SWITCH = 'X4LS_RESTART_RECENT_S'  # test rigs: another RECENT_S (laptop_run passes X4LS_ only)

SYNCVIEW_OUT = re.compile(r'SYNCVIEW_OUT first=(\d+)')
RELAY_DESYNC = re.compile(r'NATIVE_GATE DESYNC tick=(\d+) .*?first=(\d+)')
RELAY_EXT_MISMATCH = re.compile(r'NATIVE_GATE (?:EXTENSIONS_MISMATCH|DESYNC_CAUSE)\b.*?\breason=([^\r\n]+)')
DESYNC_SLOTS = re.compile(r'\bslots=([0-9,]+)')
DESYNC_ACTIVE = re.compile(r'\bactive=(\d+)')
DESYNC_HOST_OUTLIER = re.compile(r'\bhost_outlier=1\b')
DIGESTS_FIELD = re.compile(r'\bdigests=([0-9a-fA-F:,]+)')
WORD = re.compile(r'RESYNC_WORD slot=(\d+) word=(\S+)')
WORD_JOIN = re.compile(r'RESYNC_WORD .*\bjoin=(hot|too)\b')   # that X4 heard for whom it is (joinwords.py)
END_SEEN = re.compile(r'RESYNC_END_SEEN slot=(\d+) where=(\S+)')
ENDED = re.compile(r'SESSION_ENDED slot=\S+ cause=resync ')
RELAY_END = re.compile(r'NATIVE_GATE RESYNC_END ')
RELAY_RESYNC = re.compile(r'NATIVE_GATE RESYNC tick=(\d+) ')   # the relay: the digests equal again after a split
RELAY_STEP = re.compile(r'NATIVE_GATE tick=(\d+) ')            # the relay's row of every step
MISMATCHES = re.compile(r' mismatches=(\d+)')
# The split rule's verdict in a client's log (native_gate_syncview.lua M.note_split): the host's page in a game whose relay
# is not this PC's (the master's) reads it there.
SPLIT_ROW = re.compile(r'SYNCVIEW_SPLIT kind=(checking|healed|apart|back) start=(\d+) last=(\d+) steps=(\S+)(?: why=(\w+))?')
# A split that comes back together (10 Dec: a conversation ended 11 steps apart on two clients, the digests differed for
# 12 steps and were equal again; the page had already said "will not come back together" and the host restarted the game
# for it). The host's page says what the in-game notice says (native_gate_probe.lua mp_menu.oos_check), by the relay's
# rows: "checking" first; apart (the Resync advice) when the relay still has the games apart CHECK_S after the split, or
# CHECK_MAX_S after it at the latest (equal at single steps only); "equal again" once the relay's RESYNC row has held HEAL_S
# without a new DESYNC row. Apart stays apart until a resync.
# 11 Dec (the owner's games: ONE step differed, 23392 and 30561, the next equal again; the second was told "will not come
# back together" for good): the split rule of native_gate_syncview.lua (X4LAN_SPLIT_JUDGE), by the relay's rows: each split
# is judged on its own (a new one after a heal is checked again, not apart at once); a healed one is in sync, a quiet line;
# apart: still apart CHECK_S on, not healed CHECK_MAX_S on, a split at a census step (the census joins the
# digest at that one step only, so its difference is one step: real at once), or FLAP_SPLITS healed ones within FLAP_STEPS.
# 25 Dec (a player's game: 'matched again: the game is in sync' twice while two ships stayed apart): a ship's place joins
# the digest at one step in 64 only, so a heal also needs more than one whole round of equal steps (HEAL_STEPS, by the
# relay's row of every step), and a split that differs again CHECK_STEPS or more after its first step is apart.
# 31 Dec: where sectors have owners a split told as apart may be taken back, BACK_MAX times within half an hour: this PC's X4 alone says so
# (its row kind=back; the conditions are in native_gate_syncview.lua), and the page's line goes back to in sync.
CHECK_S = 2.0          # about 60 steps
CHECK_STEPS = 60       # native_gate_syncview.lua M.CHECK_STEPS
HEAL_S = 2.0
HEAL_STEPS = 65        # native_gate_syncview.lua M.HEAL_STEPS: one round of the ships' places (64 steps) and one
CHECK_MAX_S = 20.0     # about 600 steps
# 1 Jan 2027 (the owner's game: 'will not come back together' for 13 s, then equal again): told apart after about 64 steps, the page
# says for so long that the games differ and are being compared. Splits that came back lasted 3 to 5 s, 306 steps and half a minute.
SURE_S = 60.0
BACK_MAX = 3           # native_gate_syncview.lua M.BACK_MAX: so many came back within ...
BACK_WITHIN_S = 1800.0 # ... half an hour: the next one is a game that keeps parting
CENSUS_STRIDE = 1800   # native_gate_syncview.lua M.CENSUS_STRIDE, only when no session interval is known
FLAP_SPLITS = 3
FLAP_STEPS = 1800
DESYNC_SAVE = re.compile(r'(?:^|-)desync-t(\d+)\.json$')
# The press's own save (19 Dec, the owner's game: two presses stuck in 'saving' for 104 s): X4 asks it AT the press (the
# probe's RESYNC_PRESSED row, then DESYNC_SAVE asked, then PLAYER_SAVE saved name=desync-t<T>, T after the press's step:
# measured 4.0-4.3 s after the press, written in 2.1-2.9 s). The launcher's session loop that collects it can be held
# (that game: about 70 s, while the desync report was made), so the save can be collected before this launcher enters
# 'saving': it is named by the press's step (the first desync save at or after it), never by 'newer than the newest one
# when this launcher got here' (which took the press's own save for the old one and waited for a newer one forever).
PRESSED = re.compile(r'NATIVE_GATE RESYNC_PRESSED slot=(\d+) .*?\bat=(\d+)')
SAVE_ASKED = re.compile(r'NATIVE_GATE DESYNC_SAVE asked slot=(\d+) ok=(\w+)(?: why=(\S+))?')
SAVE_DONE = re.compile(r'NATIVE_GATE PLAYER_SAVE saved name=desync-t(\d+) ')
SAVE_TROUBLE = re.compile(r'PLAYER_SAVE_(FAILED|RETRY|GAVE_UP|WAITS) name=desync-t(\d+) .*?\bwhy=(\S+)(?:.*? talk=(own|[1-9]\d?)\b)?')
# The game itself puts the press's save off while player 1 is out in the spacesuit (native_gate_probe.lua milestone_frame:
# a save of it cannot be continued) and makes it by itself once they are back in a ship: one row when it begins, then one
# about every 100 s; armed when it is made at last. 24 Dec, a player's report: the host pressed Resync in their suit, was
# told 'the resync starts when you are back in a ship', and this launcher, which did not know the row, let the press go
# SAVE_WORD_S later; the host then went back to an old save and lost six minutes. While a save is put off nothing here
# runs out: the host's Cancel, or their 'Restart from that save', ends it. The save stays in the game's queue across a
# Cancel and a new press (the new one is 'one_on_its_way': the one put off serves it), so the word outlives both.
SAVE_PUT_OFF = re.compile(r'PLAYER_SAVE postponed name=desync-t\d+ .*?\bwhy=(\S+)')
SAVE_ARMED = re.compile(r'PLAYER_SAVE armed name=desync-t\d+ ')
# The players' sectors go to everybody before the press's save, and briefly: no PC's world is whole again before the host's
# is loaded, so from here on there is no way back (the probe's ticklog.sector_saves). A Cancel would let the game go on out of
# sync, so it is refused, until the game itself gives the resync up, opens the sectors again or cannot save.
SECTORS_SHUT = re.compile(r'SECTOR_SAVES shut at=\d+ at_once=1 check=short')
SECTORS_ASKED = re.compile(r'DESYNC_SAVE asked slot=\d+ ok=true .*\bsectors=1\b')   # (every PC hears it, 3 to 4 s before the shut)
SECTORS_OPEN = re.compile(r'SECTOR_SAVES (?:open|called_off) ')
# Every X4 heard the press: the save is made at the step save=T, some 60 to 150 steps on, on every PC. A game that makes 2.7
# steps a second needs 35 s for them: the press was let go before its save was due, and every press after it (25 Dec).
SAVE_AGREED = re.compile(r'PLAYER_SAVE reached name=desync\S* .*?\bsave=(\d+) at=(\d+)')
STEP_GAP_S = 60        # until that step no wait for the save runs, but for a game no row of which named a newer step this long
STEP_ROW = re.compile(r'NATIVE_GATE \w+ tick=(\d{1,18})\b|\bat=(\d{1,18})\s*$')   # the step a row was written at
SLOW_TELL_S = 12       # on its way this long (a game at full speed: 2 to 5 s): the host is told that the game is slow
# The host's X4 left the game by X4's own exit and stands at its start menu (the probe's row there): no save comes any more.
# 24 Dec (ssg1): a save put off runs out by nothing, so the page's Restart was refused ('running') until the launcher closed.
LEFT_AT_MENU = 'NATIVE_GATE MP_MENU_AT_START'
WORD_TELL_S = 5        # a joiner's page: the seconds of the host's save under way, told this often (no chat line: no news)
SAVE_WORD_S = 30       # the press's row seen and no word of its save from X4 since (no saved row, no refusal row): the
                       # save is missing; the press is let go (every player told, the next press works at once). Measured
                       # 19 Dec: the saved row 4.0-4.3 s after the press for a 50 MB save; 30 s is 7 times that

HISTORY = []   # time.time() of each restart this launcher made, across its rounds (allowed())
# A game that stays out of sync is resynced by itself (the module text). At a server the players' words count with it
# (serverkeep.ServerKeep.hear); the host's button and the operator's word have no limit.
BY_ITSELF_SWITCH = 'X4MP_RESYNC_BY_ITSELF'   # '0': never
BY_ITSELF_S = 300.0    # from the first unlike step, as long as the games are not equal again (Watch.alike_steps)
BY_ITSELF_MAX, BY_ITSELF_WITHIN_S = 3, 1800.0
ON_WAY_S = 600.0       # it waits for a player on the way in, this long at most
UNASKED = []           # time.time() of each, across this launcher's rounds
ROUNDS = [0]   # the restarts this launcher's rounds went through (the session summary's restarts; netlobby.run)

TEXT = {
    'saving': 'Resync: the game is saved and restarted for everyone. Saving...',
    'ending': 'Out of sync. The game is saved: it restarts for everyone now, X4 closes and comes back by itself.',
    'cancelled': 'The restart was cancelled: the game goes on out of sync.',
    'fallback': 'Out of sync. X4 could not save the game (a call or cutscene kept playing): it restarts for everyone from '
                'the last save ({label}, step {tick}) instead; play since then is lost.',
    'offer': "Resync: X4 has not saved the game yet ({why}; it is tried again every second). "
             "Wait, or press 'Restart from that save' to restart from the last save ({label}, step {tick}) instead: play "
             "since then is lost.",
    # the host's line while the game puts the press's save off (SAVE_PUT_OFF), at once
    'save_put_off': 'Resync: the save waits: {why}. The resync goes on by itself {when}. Cancel ends it.',
    'too_late': "Resync: it cannot be cancelled any more, the players' parts of the world are being put together already. "
                'It goes on by itself.',
    'save_slow': 'Resync: the game runs slowly or waits for a player at the moment, so its save takes longer than usual. '
                 'The resync goes on by itself. Cancel ends it.',
    # ...and with the earlier save offered: that one costs play, the wait costs none
    'offer_put_off': "Resync: the save waits: {why}. The resync goes on by itself {when} and no play is lost. "
                     "'Restart from that save' restarts from the last save ({label}, step {tick}) instead: play since then "
                     "is lost.",
    # the host's line while X4 refuses the press's save (its PLAYER_SAVE_FAILED / _RETRY / _WAITS rows), at once
    'save_refused': 'Resync: X4 cannot save the game right now ({why}): it is tried again every second and the resync '
                    'goes on by itself once it saves. {act}',
    'offer_news': "The resync waits for X4's save. You may restart from the last save instead ({label}, step {tick}; play "
                  "since then is lost): type /resync earlier, or Escape, Multiplayer session, Restart from that save.",
    'offer_news_put_off': 'The resync goes on by itself {when} ({why}): no play is lost. A restart from the last save instead '
                          '({label}, step {tick}) loses the play since then: Escape, Multiplayer session, Restart from that '
                          'save.',
    'restarting': 'The game restarts: X4 comes back into it by itself.',
    # the host's resync of a game in sync (10 Dec, the owner: a way out of a stuck game): the same steps, no "out of sync"
    'ending_in_sync': 'The game is saved: it restarts for everyone now, X4 closes and comes back by itself.',
    'cancelled_in_sync': 'The restart was cancelled: the game goes on.',
    # the continued game as it starts: nothing is known of it yet; 'back' is the page's line once its first steps ran equal
    # (resynchold.py, netplay.Flow.resync_hold_said)
    'started_again': 'The game was restarted, everyone where they were. Its first steps are compared now.',
    'back': 'Back in sync.',
    # the host's /restart -N, or the page's Restart from the last save: no save of now, every player back in the save named
    'restart': 'The host restarts the game from the save of {when}: X4 closes and comes back by itself.',
    # the host's /restart when the session cannot save any more (it ended: a stop, an error): the newest save there is
    'restart_stopped': 'The game cannot be saved any more: the host restarts it from the save of {when}: '
                       'X4 closes and comes back by itself.',
    'restart_none': 'There is no save of this game to restart from yet.',
    'restart_waits': 'The save of this game is being finished: the restart begins in a few seconds.',
    'restart_beyond': 'Only {n} save{s} of this game: /restart {range} ({saves}). Nothing was restarted.',
    # the host's bare /restart in a running game: the resync's steps (saved now, continued), its own words
    'saving_restart': 'Restart: the game is saved now and restarted for everyone from that save. '
                      'Saving...',
    # the join resync (fastsync-2): the host plays on, the players sent back load the host's game
    'join_resync': "Resync: the host's game is kept; player {players} loads it (about 2 minutes). Their game is "
                   "replaced by the host's: what they did since the split is not in it.",
    'join_fallback': 'The quick resync did not bring the game back in sync ({why}): the full resync runs now. '
                     'Saving...',
    'join_back': "Back in sync (the host's game kept).",
    'not_back': '{who} could not come back into the game. Press Resync if everybody shall reload.',
    # a joiner's ended page while the launcher looks for the game its host continued (LOST_LINE), and when it gives up
    'look': 'The game ended while this PC was still loading it. If the host continues it within {minutes} minutes, this PC '
            'joins it by itself: you can wait here.',
    'look_over': 'The game ended while this PC was still loading it, and the host has not continued it.',
    # the same for a player who joined the running game and had seen steps of it (Watch.late)
    'look_on': 'The game ended. If the host continues it within {minutes} minutes, this PC joins it by itself: you can '
               'wait here.',
    'look_on_over': 'The game ended, and the host has not continued it.',
    # and for one whose join the relay ended: its game was not the others' game
    'look_apart': "This PC's game did not match the others' when it joined. You can join again, or wait here: if the host "
                  'presses Resync within {minutes} minutes, this PC comes along by itself.',
    'look_apart_over': "This PC's game did not match the others' when it joined, and the host has not pressed Resync: you "
                       'can join again.',
    # and for one whose own X4 ended the join before it was finished
    'look_out': 'This PC could not come into the running game. You can join again, or wait here: if the host presses Resync '
                'within {minutes} minutes, this PC comes along by itself.',
    'look_out_over': 'This PC could not come into the running game, and the host has not pressed Resync: you can join again.',
    # beside the ended page's own words (what happened, where the save is): the way back into the game (GONE_LINE)
    'look_gone': 'The way back: ask the host to press Resync once your connection works. This PC then comes back into the game '
                 'by itself. It looks for that for {minutes} minutes: you can wait here. If the host tells you a new code, join '
                 'with that one.',
    'look_gone_over': 'The host has not pressed Resync in the last {minutes} minutes: go back to the Multiplayer page and join '
                      'with the code the host tells you.',
    'look_left': 'If the host comes back within {minutes} minutes and continues this game, this PC joins it by itself: you can '
                 'wait here. If the host tells you a new code, join with that one.',
    'server_stopped': 'The server was stopped. The game is saved there and goes on when the server is started again.',
    'look_left_over': 'The host has not continued this game under its code in the last {minutes} minutes.',
}
# A host whose line was gone for more than about two minutes gets a new code from the lobby server: the look here goes by the
# old one, so these name the new one.
BESIDE = ('look_gone', 'look_left')   # these stand beside the ended page's own words, the others in their place
JOIN_STEP = {'told': 'is told to leave and load the host\'s game', 'dropped': 'left the session (its slot is free for its '
             'rejoin)', 'requested': 'asks to join again', 'queued': 'waits for the join save', 'saved': 'the join save is '
             'made', 'ready': 'the join files are ready', 'catching_up': 'loaded and catches up', 'handover': 'is handed over',
             'joined': 'is back in the game', 'failed': 'failed to join'}
# A resync or restart in place (session.run, inplace.py: a gate DLL copy left in these X4s): X4 stays open.
CLOSES = ('X4 closes and comes back into the game by itself', 'X4 closes and comes back by itself')
STAYS = 'X4 stays open and loads the game again by itself'


def inplace_words(text, inplace):
    """text with 'X4 closes and comes back' said as X4 staying open, when the next game loads in place."""
    if inplace and isinstance(text, str):
        for words in CLOSES:
            text = text.replace(words, STAYS)
    return text


WHY = {'manual': 'it restarts only when the host presses Resync', 'recent': 'it split again soon after the last restart',
       'often': 'the game was restarted twice in 30 minutes already', 'master': "the server's relay cannot restart games yet",
       'save': 'the game was not saved in time', 'relay': 'the relay was not told',
       'dropin': 'a game with drop-in slots is not restarted yet', 'cancel': 'the host cancelled it',
       'server': "the server's relay cannot restart a game with drop-in slots yet (the server needs an update)",
       'save_missing': f"the host's game did not finish its save: no word of it from X4 {SAVE_WORD_S} s after the press",
       'save_refused': 'X4 refused to save the game',
       'sectors': "the players' parts of the world did not come together within a minute",
       'left': 'the host left the game before it was saved', 'ended': 'the game ended before it was saved'}


def save_refusal(why, talks='', own=False):
    """X4's refusal of a save (the gate's why=is_saving_possible_<n>, engine_save_pending, ...) in words, and what the
    host can do: (reason, act). talks: the name of the player whose conversation it is, own: the host's."""
    code = why[len('is_saving_possible_'):] if why.startswith('is_saving_possible_') else ''
    if code == '9':
        return 'a call or cutscene is playing', 'It is ended in a few seconds.'   # (the probe's M.end_scenes)
    if code in ('6', '7'):   # X4 has one conversation for the whole game, and saves only while nobody is in it or about to be
        if own:
            return 'you are in a conversation', 'End your conversation to go on.'
        return f"{talks or 'a player'} is in a conversation", f"{talks or 'That player'} can end it."
    if code == '10':   # a message with a question on this PC's monitor (a gate from before save_question, or native Linux)
        return 'a question is on the monitor', 'Answer it or let it pass to go on.'
    if code:
        return (f'X4 says saving is not possible here, its reason {code}',
                'Get back into a ship in normal flight (no menu, scene, docking or jump under way) to go on.')
    if why == 'engine_save_pending':
        return 'another save of X4 is still being written', ''
    return f'the save failed: {why}', ''


def save_put_off(why):
    """Why the game puts the press's save off (SAVE_PUT_OFF's why), in words: (reason, when it goes on)."""
    if why == 'player1_in_suit':
        return 'player 1 is out in the spacesuit', 'once player 1 is back in a ship'
    if why == 'player1_dead':
        return 'player 1 has just died', 'in a few seconds, once player 1 has a new ship'
    if why == 'walking':
        return 'player 1 is walking', 'once player 1 sits in a ship'
    if why == 'sectors':   # each PC works out sectors of its own: all of them go back to everybody first
        return "the players' parts of the world are put together first", 'once that is done, within a minute'
    if why == 'call':   # before anything is saved or put together: the probe's M.press_waits
        return 'X4 cannot save during a call, a cutscene or a conversation; end or skip it, or ask the player who has it to', \
            'once it is over'
    return f'the game puts it off ({why})', 'once the game can be saved'


ECHO_S = 15   # a game with drop-in slots on the master's relay: the host's own client hears the end word back this soon

# ---- the join resync (fastsync-2, 13 Dec; RESHAPE/state/joinresync-design.txt) ----
# The host's game is the truth and never reloads: the host's Resync sends the other players' clients ('resync-slot K
# 2:<where>' to this PC's relay, one line per slot) out of the running session alone; each one's launcher joins the same
# game again as a late joiner of its own slot (a join game: every slot 2..N a rejoin slot, X4MP_SLOTS=1, this PC's relay,
# protocol 4): the host's clients save the join save j<T>, the joiner loads it, catches up (the relay compares its digests
# with the session's every step from T+1: a difference fails the join) and is handed over. The host plays on. The game is
# back in sync when every such slot is 'joined' and no new split comes within JOIN_CHECK_S (a census, 1800 steps, falls in
# it). A join that fails, or does not end within JOIN_WAIT_S, or a split after it: behind the host's press today's full
# resync runs at once (the page says so), else the others play on (join_ends). On by default (join_resync_on), and it knows
# only places that can be joined while the game runs: a player who sat in the lobby at the start goes the full way.
JOIN_SWITCH = 'X4MP_JOIN_RESYNC'
JOIN_RIG_SWITCH = 'X4LS_JOIN_RESYNC'
HOTJOIN_RESYNC_ENV = 'X4MP_HOTJOIN_RESYNC'   # '0': disable automatic single-player hot-join resync (default ON)
SLOT_RESYNC_MAX = 3          # loop guard: at most 3 automatic hot-join resyncs per slot in SLOT_RESYNC_WINDOW_S
SLOT_RESYNC_WINDOW_S = 600   # 10 minutes
SLOT_RESYNC_COOLDOWN_S = 60  # minimum cooldown between automatic hot-join resyncs of the same slot
JOIN_WAIT_S = 300      # from the word, or a slot's last step of its join, to the next step (J2 13 Dec: a join that went
                       # on step by step - X4 restarted, a 203 MB join save, 2 min load, catch-up at 7.7 steps/s - was
                       # given up at 300 s from the word while it was handed over); at most JOIN_WAIT_MAX_S in all
JOIN_WAIT_MAX_S = 900
SAVE_AGAIN_AFTER_S = 20      # a join resync given up later than this after the press: the host played on meanwhile, so its X4
                             # is asked for a save of now (the page state's save_again); before 24 Dec the full resync
                             # went back to the save of the press, and up to 15 minutes of the host's play were lost
SAVE_AGAIN_ROW_S = 10        # no RESYNC_PRESSED row of it by then: the save of the press as before
JOIN_CHECK_S = 75      # after the last 'joined': no new split for this long (one census at 30 Hz, a slow PC's pace)
RELAY_JOIN = re.compile(r'NATIVE_GATE JOIN slot=(\d+) (\w+)')
UNEQUAL_JOIN = re.compile(r'digest_mismatches=([1-9]\d*)(?: first_digest_mismatch=(\d+))?')   # an observed join's
RELAY_DROP = re.compile(r'NATIVE_GATE DROP slot=(\d+) ')
RELAY_LOST = re.compile(r'NATIVE_GATE DROP slot=\d+ .*\bwhy=(?:silent|busy)\b')   # its line or its PC went: it may come back
RELAY_KICK = re.compile(r'NATIVE_GATE KICK slot=(\d+) ')   # the host's Remove: the one way out nobody is waited for after
# The same on the host's own X4, for a game on the server's relay (native_gate_chat.lua: not a player who left by the page)
CLIENT_LOST = re.compile(r'NATIVE_GATE PLAYER_LOST slot=(\d+) ')
RELAY_REJOIN = re.compile(r'NATIVE_GATE RESYNC_REJOIN slot=(\d+) ')
# A join in the log of this PC's own X4 (native_gate_join_core.lua, on every client at the same step). A game on the
# server's relay has no relay rows here: before 24 Dec its host never heard that a player was back, and every join resync
# there was followed by the full one after JOIN_WAIT_S.
CLIENT_JOIN = re.compile(r'NATIVE_GATE JOIN_(SAVE_AT|SAVED|HANDOVER|ABORT) tick=(\d+) .*?\bk=(\d+)(?:.*?\b(?:at=(\d+)|reason=(\w+)))?')
CLIENT_JOIN_STEP = {'SAVE_AT': 'queued', 'SAVED': 'saved', 'HANDOVER': 'handover'}
ROOM_NO = re.compile(r'NATIVE_GATE ROOM_PRESS ok=false why=(?:no_save|no_resync)\b')   # native_gate_chat.lua M.room_news: never in this game
LET_IN = frozenset(('queued', 'saved', 'ready', 'catching_up', 'handover', 'joined'))   # Watch.came
ON_WAY = LET_IN - {'joined'}
CLIENT_TICK = re.compile(r'NATIVE_GATE \w+ tick=(\d{1,18})\b')   # the step this PC's X4 is at, from its other rows
# A row of ours in X4's log is read from its line's start, and ends where a text (text=) or a second row begins (own_row).
OWN_ROW = re.compile(r'(?:\[[^\]]*\] +(?:[\d.]+ +)?)?(?:\[X4LAN\] (?:NATIVE_GATE )?|NATIVE_GATE )\w+')
ROW_WORDS = re.compile(r'\btext=|NATIVE_GATE |SYNCVIEW_')


# A joiner whose X4 still loads the running game hears nothing of the host's Resync: its gate takes no word before its first
# step, so it stops with the relay's end (25 Dec, MEASURED: the host pressed Resync 60 s into a late join: the ended page, and
# a join by hand took the player straight into the continued game). So this launcher asks the server whether the game's code
# names another game, and joins that by itself; until then the ended page says so.
LOST_LINE = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=stop reason=8 ')   # the relay is gone
REFUSED_LINE = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=stop reason=1 tick=(\d+) ')   # the relay ended it
LOOK_APART_S = 600    # after that (Watch.late): the host has to see it and press Resync first
# A player who was in the game and lost it with the connection, theirs or the host's (25 Dec, 3c9618: the relay silent for 60 s,
# a socket error, let go by the relay while its line was dead; or the host left): the way back in is the host's Resync, which
# this launcher waits for by the same look. Not a join into the running game: that one parts too often.
GONE_LINE = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=(?:(host_left) |lost |stop reason=(?:7|8|104|106|107|108|193) )')
LOOK_GONE_S = 1200    # the line has to come back, and the host has to see it and press Resync
LOOK_LATER_S = 15     # between two looks once LOOK_S is over
LOOK_S = 240          # looked for this long: the host's end, its X4's change and its new lobby took 25 to 60 s
LOOK_EVERY_S = 5
STANDS_S = 20         # a joiner's X4 made no step for so long: does its code name a continued game (ask_standing)?
GONE_EVERY_S = 2      # Watch.gone is asked so often while X4 loads the running game
CHOSE = 'NATIVE_GATE SESSION_LEAVE '   # the player took one of the ended page's two ways out


def _env_off(value):
    return str(value or '').strip().lower() in ('0', 'false', 'no', 'off')


def hotjoin_resync_on(environ=None):
    """True when confirmed single/minority non-host desyncs automatically hot-join the diverged slot(s) back in place
    (default ON; opt-out X4MP_HOTJOIN_RESYNC=0)."""
    environ = os.environ if environ is None else environ
    raw = str(environ.get(HOTJOIN_RESYNC_ENV, '')).strip()
    if raw:
        return not _env_off(raw)
    return True


def join_resync_on(environ=None):
    """True when hot-join resync is enabled where the game allows it (default ON; opt-out X4MP_JOIN_RESYNC=0,
    X4LS_JOIN_RESYNC=0, or X4MP_HOTJOIN_RESYNC=0)."""
    environ = os.environ if environ is None else environ
    for name in (JOIN_SWITCH, JOIN_RIG_SWITCH, HOTJOIN_RESYNC_ENV):
        raw = str(environ.get(name, '')).strip()
        if raw:
            return not _env_off(raw)
    return True


def auto_mode(environ=None):
    """True when the host's launcher restarts a game at its split by itself (X4MP_AUTO_RESTART=1, or X4LS_AUTO_RESTART=1
    for rigs): the 0.26.4 behaviour, opt-in. Off (the default): MANUAL, the host's Resync only."""
    environ = os.environ if environ is None else environ
    return any(str(environ.get(name, '')).strip() == '1' for name in (SWITCH, RIG_SWITCH))


def by_itself_on(environ=None):
    return str((os.environ if environ is None else environ).get(BY_ITSELF_SWITCH, '')).strip() != '0'


def unasked(now):
    """The resyncs of a game out of sync in the last BY_ITSELF_WITHIN_S that no host asked for, the oldest first."""
    UNASKED[:] = [t for t in UNASKED if now - t < BY_ITSELF_WITHIN_S]
    return UNASKED


def allowed(now, session_start, manual=False, environ=None, history=None):
    """(True, '') when this desync may restart the game; else (False, why: WHY's key). The host's Resync (manual) always may;
    without the automatic mode (auto_mode) nothing else does ('manual').
    The loop guard counts this launcher's restarts (HISTORY, across its rounds), not the game's age (session_start is
    kept for the callers): a game that splits at once is restarted, one that splits again within RECENT_S of its
    restart is not (its desync save would split again: advice() names an older save)."""
    environ = os.environ if environ is None else environ
    history = HISTORY if history is None else history
    if manual:
        return True, ''
    if not auto_mode(environ):
        return False, 'manual'
    try:
        recent = float(environ.get(RECENT_SWITCH) or RECENT_S)
    except ValueError:
        recent = RECENT_S
    if history and now - max(history) < recent:
        return False, 'recent'
    if sum(1 for t in history if now - t < WINDOW_S) >= MAX_RESTARTS:
        return False, 'often'
    return True, ''


def slot_key(slot):
    """The slot key of a player without a chat name in the round after a restart (savedgames.name_key's form): the host
    registers it for each nameless slot of the save, the joiner sends it for its old slot, so 3..8 players without names
    get their own slots back too."""
    from . import savedgames
    return savedgames.name_key(f'rejoin-slot-{int(slot)}')


# ---- where the continued game is (the relay's word '2:<where>': hex only, the sync view's characters) ----
IPV4 = re.compile(r'(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})')


def where_word(code='', port=0, addresses=()):
    """'2:<code>:<port>:<addresses>': the code's ASCII in hex, the host's lobby (TCP) port in hex, its first three IPv4
    addresses in hex (8 digits each, ','), '-' for none."""
    code_hex = str(code or '').encode('ascii', 'ignore').hex()[:32] or '-'
    port_hex = f'{int(port):x}' if port and 0 < int(port) < 65536 else '-'
    ips = []
    for address in addresses or ():
        found = IPV4.fullmatch(str(address))
        if found and all(int(part) < 256 for part in found.groups()) and not str(address).startswith('127.'):
            ips.append(''.join(f'{int(part):02x}' for part in found.groups()))
    # at most 3 addresses: with 8 players' digests, round trips and waits the NGSYNC stays within the gate's 400 characters
    return f'2:{code_hex}:{port_hex}:{",".join(ips[:3]) or "-"}'


# The join resync's mark (sync-4, J1 13 Dec): an item of the addresses field that is no address (an older launcher skips
# it). It tells the slot that leaves that the host's game is KEPT: its next round joins that same running game (the
# same game id and session save), not a continued one. J1 failed without it: the joiner waited 8 minutes for the code to
# name a new game ('the code still names the game before the resync'), as after a full resync.
KEPT_MARK = '0'
# x4ls server --stop: the game is saved and nothing goes on by itself. A player's page then says so (the probe's cause
# server_stop), and its launcher looks for the game as behind a host who left. An older launcher skips the mark.
STOPPED_MARK = '1'
# x4ls server: the game runs on without this player, and the waiting room under its code is there for him (Watch.send_out). No
# launcher acts on it yet: every one looks the code up as behind a Resync, finds the room and goes in when it stays.
OUT_MARK = '2'


def kept_word(word):
    """The join resync's word for the slots that leave: where_word's word with KEPT_MARK among its addresses."""
    return marked_word(word, KEPT_MARK)


def marked_word(word, mark):
    parts = (str(word or '2').split(':') + ['-', '-', '-'])[:4]
    parts[0] = '2'
    items = [item for item in parts[3].split(',') if item and item != '-' and item != mark]
    parts[3] = ','.join(items + [mark])
    return ':'.join(parts)


def parse_where(text):
    """where_word's fields (without its '2:'): {'code', 'port', 'addresses'}; missing parts empty; and kept: True when
    the host's game is kept (kept_word: the join resync); stopped: True when its server was stopped (STOPPED_MARK); out: True
    when this player alone was sent out of it (OUT_MARK)."""
    parts = (str(text or '').split(':') + ['-', '-', '-'])[:3]
    out = {'code': '', 'port': 0, 'addresses': []}
    if KEPT_MARK in parts[2].split(','):
        out['kept'] = True
    if STOPPED_MARK in parts[2].split(','):
        out['stopped'] = True
    if OUT_MARK in parts[2].split(','):
        out['out'] = True
    if re.fullmatch(r'(?:[0-9a-f]{2}){1,16}', parts[0]):
        code = bytes.fromhex(parts[0]).decode('ascii', 'replace')
        if re.fullmatch(r'[A-Za-z0-9-]{1,16}', code):
            out['code'] = code
    if re.fullmatch(r'[0-9a-f]{1,4}', parts[1]):
        port = int(parts[1], 16)
        out['port'] = port if 0 < port < 65536 else 0
    for item in parts[2].split(','):
        if re.fullmatch(r'[0-9a-f]{8}', item):
            out['addresses'].append('.'.join(str(int(item[i:i + 2], 16)) for i in range(0, 8, 2)))
    return out


# The resync's own timetable (resync-time, 18 Dec): one launcher.log row per step, 'resync: <step> <ms>' = milliseconds
# since this PC heard of the resync (the host: its press; a joiner: its first restart mark), across the rounds of one
# helper process, until the continued game's first step. Every report then carries the ledger. X4MP_RESYNC_ROWS=0: none.
RESYNC_ROWS_SWITCH = 'X4MP_RESYNC_ROWS'
RESYNC_T0 = [None]               # time.monotonic() of the press / of the joiner's first mark; None: no resync running
RESYNC_SEEN = set()              # steps already written in this resync (each once)
RESYNC_START_MARKS = ('pressed', 'saving', 'restart', 'join_told', 'ended', 'stopped')   # 'desync' alone is no resync


def resync_rows_on(environ=None):
    return (os.environ if environ is None else environ).get(RESYNC_ROWS_SWITCH, '1') != '0'


def resync_begin(clock=None):
    """This PC hears of a resync now (kept when one runs already)."""
    if RESYNC_T0[0] is None:
        RESYNC_T0[0] = (clock or time.monotonic)()
        RESYNC_SEEN.clear()


def resync_step(log, what, clock=None, end=False):
    """'resync: <what> <ms>' once per step while a resync runs (nothing otherwise). end: the last row (the continued
    game's first step): the timetable closes."""
    t0 = RESYNC_T0[0]
    if t0 is None or what in RESYNC_SEEN:
        return
    RESYNC_SEEN.add(what)
    elapsed_ms = ((clock or time.monotonic)() - t0) * 1000.0
    if resync_rows_on():
        try:
            log(f'resync: {what} {int(round(elapsed_ms))}')
        except Exception:   # noqa: BLE001 - a timing row is never worth the resync
            pass
    if end:
        perflog.record('resync', 'total_ms', elapsed_ms, inplace=('in_place' in RESYNC_SEEN))
        RESYNC_T0[0] = None


# No report work in a resync (resync-time-13, 19 Dec: the owner's 5-minute resync): the launcher's background work of
# reports (the queue's sending, a desync report's next part, the records for the host, the background capture of a
# first game; the ended round's report has its own wait: netlobby.hold_report, until the next round's game loads)
# waits while a resync runs on this PC (its timetable: from this PC's first mark to
# the continued game's first step), so none of it shares the launcher's process (its one Python lock) and the PC with
# the save, the continued game's preparation and the load. A resync that never reaches its first step leaves the
# timetable open: after RESYNC_QUIET_MAX_S the work goes on regardless. Its sources are files: nothing is lost by waiting.
RESYNC_QUIET_MAX_S = 600.0
RESYNC_QUIET_POLL_S = 1.0


def resync_running(clock=None):
    """True while a resync runs on this PC (RESYNC_T0 set, at most RESYNC_QUIET_MAX_S since its first mark)."""
    t0 = RESYNC_T0[0]
    return t0 is not None and (clock or time.monotonic)() - t0 < RESYNC_QUIET_MAX_S


def resync_heard(clock=None):
    """resync_running, and it is more than this PC's own stop. That mark ('stopped') comes at every end of a session here:
    the timetable counts from it when the host continues the game, but no resync may ever come."""
    return resync_running(clock) and RESYNC_SEEN != {'stopped'}


def resync_close():
    """The resync this PC heard of will not happen (given up, cancelled): the game goes on, so its timetable closes and
    the report work that waits while a resync runs goes on now, not RESYNC_QUIET_MAX_S after the press."""
    RESYNC_T0[0] = None


def wait_resync_quiet(stop=None, clock=None, sleep=None, poll=None):
    """Waits while a resync runs on this PC (resync_heard); stop (an Event): returns at once once it is set. Returns
    the seconds waited."""
    clock = clock or time.monotonic
    began = clock()
    while resync_heard(clock) and not (stop is not None and stop.is_set()):
        if stop is not None:
            stop.wait(poll or RESYNC_QUIET_POLL_S)
        else:
            (sleep or time.sleep)(poll or RESYNC_QUIET_POLL_S)
    return clock() - began


def desync_save(run_dir):
    """The newest desync save this PC collected in this run (savedgames.entry of RUN/saves/player/desync-t<T>.json, its
    file gzipped and checked), or None."""
    from . import savedgames
    folder = Path(run_dir) / 'saves' / 'player'
    found = []
    for sidecar in folder.glob('*desync-t*.json') if folder.is_dir() else ():
        e = savedgames.entry(sidecar)
        if e is not None and str(e['save']).endswith('.gz'):
            found.append(e)
    return max(found, key=lambda e: e['tick']) if found else None


def fallback_save(run_dir, upto=None):
    """The newest save of this run that is not a desync save (periodic, milestone, a person's), or None: what the restart
    continues when the desync save cannot be made (SAVE_FALLBACK_S). upto: desync saves up to that tick count too (the
    split's save, made before the host's press: the offer to the host)."""
    found = [e for e in run_saves(run_dir) if not ((m := DESYNC_SAVE.search(e['sidecar'].name))
                                                    and (upto is None or int(m.group(1)) > upto))]
    return max(found, key=save_order) if found else None


# Where a run's saves land (saves.Collector, savedgames.save_files): the periodic saves of every client in RUN/saves itself
# (c<K>-t<T>.xml.gz + c<K>-t<T>.json, the list saves.jsonl), the desync and the players' saves in RUN/saves/player, the
# milestones in RUN/saves/milestones. (10 Dec live: the restart looked only in sub-folders and never saw a periodic save.)
RUN_SAVE_PATTERNS = ('*.json', 'player/*.json', 'milestones/*.json')
CLIENT_SAVE = re.compile(r'^(?:[A-Za-z0-9_-]+-)?c(\d+)-t\d+\.json$')


def run_saves(run_dir):
    """Every save of this run that can be continued (savedgames.entry, its file gzipped and checked)."""
    return folder_saves(Path(run_dir) / 'saves')


def folder_saves(folder):
    """Every save of a folder laid out as RUN/saves (RUN_SAVE_PATTERNS; an in-place resync's RUN/saves/earlier-<n> too)
    that can be continued."""
    from . import savedgames
    folder = Path(folder)
    found = []
    for pattern in RUN_SAVE_PATTERNS if folder.is_dir() else ():
        for sidecar in sorted(folder.glob(pattern)):
            e = savedgames.entry(sidecar)
            if e is not None and str(e['save']).endswith('.gz'):
                found.append(e)
    return found


def save_order(e):
    """The newest save first: the latest step; of one step's saves (every client saves it) the host's client's (c1), then
    the one collected last."""
    client = CLIENT_SAVE.match(e['sidecar'].name)
    return (e['tick'], -int(client.group(1)) if client else 0, e.get('saved_at') or 0)


# ---- the host's restart from the newest save (/restart; 10 Dec, the owner: "can we have a similar /restart like command
# for situations like last time where the game breaks") ----
# The resync's steps without its save: the newest save the session has (a periodic, milestone, desync or person's save of
# this run; none yet: the save this round started from) is continued for everyone. It works when the session has STOPPED
# (a stop reason: every gate stopped, the relay gone, nothing can be saved) and when the game is stuck. A double trigger is
# ignored. RESTART_TELL_S: in a live session the relay's end word waits this long, so every client's notice is out first.
RESTART_TELL_S = 3
STOP_SAVE_WAIT_S = 100   # a Restart behind a stop waits at most this long for the save X4 made at the stop: until its file is
#                          there (saves.LOCAL_COMES_S) and has settled; an older save costs everybody what they played since
STOPPED = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=(\S+)')


def newest_save(run_dir, origin=None):
    """The newest save of this run of any kind (savedgames.entry, its file gzipped and checked), else origin (the entry of
    the save this round continued), else None."""
    found = run_saves(run_dir)
    if found:
        return max(found, key=save_order)
    return origin or None


def origin_entry(save, log=None):
    """The savedgames entry of the save this round continued, or None. save: a collected save (its sidecar beside it:
    <stem>.json; a resynced round's restart_origin) or the round's snapshot: a continued session's session-save.xml.gz
    (x4ls continue, milestone.prepare) has no sidecar; its continued-from.json beside it names the save it was made from
    (a resumed one: resumed-from.json). 10 Dec live: every x4ls play of a continued game passed its snapshot, so the
    restart never had the save it started from."""
    from . import savedgames
    if not save or not isinstance(save, (str, os.PathLike)):
        return None
    save = Path(save)
    name = save.name
    for suffix in ('.xml.gz', '.gz', '.xml'):
        if name.endswith(suffix):
            name = name[:-len(suffix)]
            break
    e = savedgames.entry(save.with_name(name + '.json'), save=save)   # a renamed copy: checked by its hash
    if e is not None and Path(e['save']) == save:
        return e
    for marker, key in (('continued-from.json', 'milestone'), ('resumed-from.json', 'save')):
        try:
            made = json.loads((save.parent / marker).read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        source = made.get(key) if isinstance(made, dict) else None
        if not source or Path(str(source)) == save:
            continue
        # The file this marker names by its hash too: where the continued save was, a later game's save of that name may
        # be now (steps count from 0 in every game and periodic saves come at the same steps; 16 Dec, an outside reading)
        sha = made.get('sha256') if isinstance(made.get('sha256'), str) else None
        e = origin_entry(Path(str(source)))
        if e is not None and sha and e['sha256'] != sha:
            e = None
        if e is None and isinstance(made.get('sidecar'), str):   # the sidecar the continue read, and the file it continued
            e = savedgames.entry(Path(made['sidecar']), save=Path(str(source)))
            if e is not None and sha and e['sha256'] != sha:
                e = None
        if e is None:   # a resync in place moved it aside (inplace.archive_saves: RUN/saves/earlier-<n>/)
            e = archived_entry(Path(str(source)), made.get('sha256'))
        if e is None and log is not None:
            log(f'rejoin: the save this game continued ({Path(str(source)).name}, named by {marker}) cannot be continued '
                'again (gone, or no sidecar): a /restart waits for a save of this game')
        return e
    return None


def archived_entry(save, sha=None):
    """The entry of a run's save that a resync in place moved aside (inplace.archive_saves: RUN/saves/<kind>/<name> ->
    RUN/saves/earlier-<n>/<kind>/<name>), the newest archive first; sha: the continue's sha256 (the same save, not one of
    the same name from another round). None when there is none."""
    from . import savedgames
    save = Path(save)
    root = next((p for p in save.parents if p.name == 'saves'), None)
    if root is None or not root.is_dir():
        return None
    rel = save.relative_to(root)
    if rel.parts and rel.parts[0].startswith('earlier-'):
        return None
    stem = save.name.split('.')[0]
    folders = [p for p in root.iterdir() if p.is_dir() and EARLIER.fullmatch(p.name)]
    for folder in sorted(folders, key=lambda p: int(EARLIER.fullmatch(p.name).group(1)), reverse=True):
        e = savedgames.entry(folder / rel.with_name(stem + '.json'))
        if e is not None and (not sha or e['sha256'] == sha):
            return e
    return None


# ---- the saves of this game, newest first (/restart -N; 10 Dec, the owner: "for /restart -1 or -2 it should go back a
# save") ----
# -1 is the newest save that exists (what a bare /restart took before it saved first), -2 the one before it, and so on.
# The list: this round's saves (RUN/saves: periodic, milestone, the players', the /resync and /restart saves), then the
# saves of the round this one continued up to the save it continued (the same session: their sidecars name the same
# session save), and so back while a round was the continue of a resync or restart (its session save in a resync-t<T>
# folder: rejoin.play_continue; or a save named directly: x4ls play's restart_origin); the save the game was first
# continued from is the last one. One entry per step of a round (every client saves the same step: the host's client's).
# Steps count from 0 again in a continued round, so rounds are never mixed by step: a round's saves are all newer than
# the round it continued.
EARLIER = re.compile(r'earlier-(\d+)')
RESYNC_FOLDER = re.compile(r'resync-t\d+')
CHAIN_MAX = 12          # rounds followed back at most
SHARE_SAVES = 12        # the saves every client's chat may name (the state file / the lobby state); 'count' is all


def session_snapshot(sidecar):
    """The session save the session that made this save started from (its sidecar's session.snapshot.path), or None."""
    try:
        data = json.loads(Path(sidecar).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    session = data.get('session') if isinstance(data, dict) and isinstance(data.get('session'), dict) else {}
    snapshot = session.get('snapshot') if isinstance(session.get('snapshot'), dict) else {}
    path = snapshot.get('path')
    if not isinstance(path, str) or not path:
        return None
    path = Path(path)
    if isinstance(data.get('overlay'), str):
        beside = Path(data['overlay']).parent   # a kept session names its save beside its overlay
        if not path.is_absolute():
            path = beside / path
        elif not path.is_file() and (beside / path.name).is_file():   # a hosted continue's: made in <key>.new-<time>, renamed since
            path = beside / path.name
    return path


def same_path(a, b):
    return a is not None and b is not None and os.path.normcase(os.path.abspath(a)) == os.path.normcase(os.path.abspath(b))


def by_restart(origin):
    """True when a round's origin (session.Options.restart_origin or its --snapshot) is a resync's or restart's continue:
    a collected save named directly, or a session save in a resync-t<T> folder (rejoin.play_continue)."""
    if not origin or not isinstance(origin, (str, os.PathLike)):
        return False
    origin = Path(origin)
    return RESYNC_FOLDER.fullmatch(origin.parent.name) is not None or origin.with_name(origin.name.split('.')[0] + '.json').is_file()


def one_per_step(saves, prefer=None):
    """Newest first, one save per step (save_order's choice; prefer: this entry at its step)."""
    best = {}
    for e in saves:
        t, now = e['tick'], best.get(e['tick'])
        if now is None or (now is not prefer and (e is prefer or save_order(e) > save_order(now))):
            best[t] = e
    return [best[t] for t in sorted(best, reverse=True)]


def game_saves(run_dir, origin=None, walk=False, log=None):
    """The saves of this game, newest first (the numbering above). origin: the entry of the save this round continued;
    walk: this round is a resync's or restart's continue (by_restart), so the round of origin is this game's too."""
    out = one_per_step(run_saves(run_dir))
    seen = {os.path.normcase(str(e['sidecar'])) for e in out}
    e = origin
    for _ in range(CHAIN_MAX):
        if e is None or os.path.normcase(str(e['sidecar'])) in seen:
            break
        if not walk:   # the save the game was first continued from: the last one
            out.append(e)
            break
        snapshot = session_snapshot(e['sidecar'])
        root = Path(e['sidecar']).parent
        root = root.parent if root.name in ('player', 'milestones') else root
        mine = [e]
        if snapshot is not None and (root.name == 'saves' or EARLIER.fullmatch(root.name)):
            mine += [x for x in folder_saves(root) if x['tick'] <= e['tick']
                     and same_path(session_snapshot(x['sidecar']), snapshot)]
        part = [x for x in one_per_step(mine, prefer=e) if os.path.normcase(str(x['sidecar'])) not in seen]
        out += part
        seen |= {os.path.normcase(str(x['sidecar'])) for x in part}
        walk = snapshot is not None and RESYNC_FOLDER.fullmatch(snapshot.parent.name) is not None
        e = origin_entry(snapshot, log) if snapshot is not None else None
    return out


def save_when(e, now=None):
    """'16:12 (step 18000, 10 minutes ago)': when the save e was made, in this PC's time of day, its step and how long
    ago."""
    now = time.time() if now is None else now
    at = float(e.get('saved_at') or 0) if isinstance(e, dict) else 0.0
    if at <= 0:
        return f"step {e.get('tick', '?')}" if isinstance(e, dict) else 'an earlier step'
    minutes = max(0, int((now - at) // 60))
    ago = 'just now' if minutes < 1 else '1 minute ago' if minutes == 1 else f'{minutes} minutes ago'
    return f"{failedjoin.clock_time(at)} (step {e.get('tick', '?')}, {ago})"


def save_share(e, now=None):
    """What every client's page and chat say of the save a restart would continue: {label, tick, when, minutes}."""
    if not isinstance(e, dict):
        return None
    now = time.time() if now is None else now
    at = float(e.get('saved_at') or 0)
    return {'label': str(e.get('label') or ''), 'tick': int(e.get('tick') or 0), 'when': save_when(e, now),
            'minutes': max(0, int((now - at) // 60)) if at > 0 else -1,
            'hhmm': failedjoin.clock_time(at) if at > 0 else '', 'at': int(at)}


def saves_text(saves, now=None, n=3):
    """'19:42 (step 1998, 3 minutes ago), 19:30 (step 1640, 15 minutes ago), ...': the newest n of a list."""
    shown = [f'-{i + 1}: {save_when(e, now)}' for i, e in enumerate(saves[:n])]
    return '; '.join(shown) + ('; ...' if len(saves) > n else '')


def own_row(line):
    """The row of ours that begins this line of X4's log, without a text at its end; '' when there is none."""
    row = OWN_ROW.match(line)
    words = ROW_WORDS.search(line, row.end()) if row else None
    return line[:words.start()] if words else line if row else ''


class Watch:
    """One session's restart after a desync on this PC (the module text). role 'host' decides and tells the relay
    (tell(word) -> True when told); 'join' follows. show(phase, text, running) puts the phase on the page (the lobby
    state's resync). monitor_play feeds it every client and relay line, polls it, and ends the session when over()."""

    def __init__(self, role, run_dir, session_start, log=print, tell=None, where=None, show=None, own_relay=False,
                 clock=time.time, off=None, origin=None, share=None, origin_walk=False, echo=False, on_saved=None,
                 join_slots=(), tell_slot=None, join_on=None, player_names=None, hotjoin_auto_on=None, away=(),
                 look=None, census_stride=None, by_itself=False):
        self.role = role
        self.by_itself = bool(by_itself) and role == 'host'   # a game that stays out of sync is resynced by itself
        self.unlike_at = None    # host: the clock since when the games are unlike, None: they are alike (unlike, by_itself_due)
        self.counted = None      # host: the step of this X4 when the server's count of unlike steps last grew
        self.answered = None     # host: the server's newest answer about them
        self.equal_at = None     # host: the clock since when its answers name no unlike step more
        self.braked = False      # host: due, and not done for BY_ITSELF_MAX
        self.census_stride = CENSUS_STRIDE if census_stride is None else census_stride
        self.run_dir = Path(run_dir)
        self.session_start = session_start
        self.log = log
        self.tell = tell
        self.where = where   # host: a function -> where_word's text (the continued game's code and addresses)
        self.show_cb = show
        self.own_relay = own_relay   # direct, LAN: this PC's relay ends the old session (its RESYNC_END row)
        self.off = off               # never restarted (WHY's key)
        self.echo = bool(echo)       # host: the relay's end word must come back to this PC's client (ECHO_S): a game with
                                     # drop-in slots on the master's relay, which a master before 11 Dec does not pass on
        self.clock = clock
        self.on_saved = on_saved   # host: on_saved(entry) once the save the restart continues is written (prepare ahead)
        self.phase = 'play'
        self.inplace = False     # the next game loads in these X4s (session.run): the words say X4 stays open
        self.streamline = False
        self.desync = None       # the first differing step seen
        self.manual = False      # the host's Resync
        self.cancel = False      # the host's Cancel
        self.why = ''
        self.since = None
        self.saved = None        # host: the desync save (savedgames entry), or the fallback save
        self.fallback = None     # host: the fallback save looked for (an entry, or False: none)
        self.offer = None        # host, after a press: the earlier save offered to the host (an entry, or False: none)
        self.seen_word = None    # the relay's word as this PC's client saw it (RESYNC_WORD)
        self.seen_where = None   # join: where the continued game is (RESYNC_END_SEEN)
        self.ended = False       # this PC's client ended its session for the restart
        self.relay_over = False
        self.advised = False     # host: the page's advice named the saves (advice(), once the desync save is here)
        self.before = None       # host: the newest desync save's tick when this restart began (-1: none); only a newer one is its save
        self.times = {}          # phase -> clock: the restart's parts for the report
        self.origin = origin     # host: the entry of the save this round continued (newest_save's last choice)
        self.origin_walk = origin_walk   # host: this round is a resync's or restart's continue (game_saves walks back)
        self.restart_now = False # host: the host's bare /restart: the resync's steps (a save now), its words
        self.share = share       # host: share(state) tells every client the newest save and a restart (x4ls play's file)
        self.restarting = False  # host: the host's /restart (no save step: self.saved is the newest save)
        self.restart_failed = False
        self.stopped = None      # a client of this PC ended its session (a stop, an error, Leave): its cause
        self.waiting = None      # host: the phase a Restart was pressed in that waits for the save made at the stop
        self.stop_save_said = None   # ... and the older save in whose place it was said to be waited for
        self.shared = None       # host: what share() was told last
        self.shared_at = None
        self.split_at = None     # host: the clock of the split's first row (heal_verdict)
        self.split_tick = None   # the step of the relay's newest DESYNC row
        self.healed_tick = None  # the step of the relay's newest RESYNC row (the digests equal again)
        self.healed_at = None
        self.relay_step = None   # the relay's newest step (RELAY_STEP; None: no such row came)
        self.verdict = None      # 'checking', 'healed' or 'apart' (heal_verdict), as the page was last told
        self.splits = 0          # the relay's DESYNC rows (one at a split, then one every 600 steps while apart)
        self.open = None         # the split being judged: {start, at, base (the relay's mismatches before it)}
        self.healed = []         # the first steps of the healed splits (FLAP_SPLITS)
        self.healed_split = None # the newest healed split {start, steps}
        self.backs = []          # when splits told as apart came back (came_back)
        self.sure, self.told_sure = None, False   # the split that is apart for good (surely_apart); whether the page says so
        self.apart = None        # the real desync {start, why}
        self.healed_count = None # the relay's mismatches at its newest RESYNC row
        self.client_split = None # the split rule's newest verdict in this PC's client log (SPLIT_ROW): no relay rows here
        # the join resync (host): the slots sent back into this session (a join game's rejoin slots but the host's),
        # tell_slot(K, word) -> True when this PC's relay was told; join_on: the switch (join_resync_on() by default)
        self.join_slots = tuple(sorted(int(k) for k in join_slots or ()))
        # those of them nobody plays now: a slot still free at the start, a player who left or whose late join failed.
        # Nobody is there to be sent back (asked all the same, the host waited JOIN_WAIT_S for them, 24 Dec).
        self.away = {int(k) for k in away or ()}
        self.handover_at = {}    # slot -> the step its player takes over at (JOIN_HANDOVER): back once this X4 is past it
        self.handed_at = None    # join, late: the step this PC's own join was finished at
        self.tell_slot = tell_slot
        self.join_on = join_resync_on() if join_on is None else bool(join_on)
        self.hotjoin_auto_on = hotjoin_resync_on() if hotjoin_auto_on is None else bool(hotjoin_auto_on)
        self.player_names = {int(k): str(v) for k, v in (player_names or {}).items() if str(k).isdigit() and v}
        self.joins = {}          # slot -> the relay's newest JOIN state of its rejoin ('told' before the first)
        self.join_target_slots = ()   # slots targeted by the active hot-join resync (subset of join_slots)
        self.auto_joining = False     # True when the active hot-join resync was auto-triggered on single-slot desync
        self.sent_back = ()           # join_ends: whoever was sent back and did not come (not_back: who is still out)
        self.not_back = ()            # the slots whose automatic way back failed (join_ends): the next press takes everybody
        self.not_back_news = ''       # the host's chat line of it, until the next press or way back
        self.slot_resync_history = {} # slot -> list of timestamps for per-slot auto hot-join loop guard
        self.diverged_slots = ()      # non-host slots differing from slot 1 in the newest DESYNC / SYNCVIEW_OUT
        self.active_slots = 0         # active slots compared in the newest DESYNC / SYNCVIEW_OUT
        self.host_outlier = False     # True when 3+ players are active and slot 1 is a minority outlier
        self.join_failed = None  # why the join resync gave way to the full resync (once per press)
        self.joined_at = None    # the clock of the last slot's 'joined' (JOIN_CHECK_S counts from it)
        self.server_unequal = 0  # the server's relay: the steps that differed so far, as the server's answer says it
        self.join_unequal = 0    # that count when the last slot joined
        self.join_splits = 0     # self.splits when the last slot joined: a newer DESYNC row is a split after the join
        self.join_count = 0      # join resyncs that brought the game back (the report)
        self.dropped_slots = set()   # slots dropped by the relay during this round (parked on next resync)
        self.removed = set()         # slots whose player the host removed (KICK, the row before its DROP)
        # host: who came into the running game: slot -> None, or the clock until which the player of a join that did not
        # match is waited for. A player of the game from the moment they are let in, also while their X4 loads or catches up
        # (25 Dec: the next round took the slot for a free one and the host played on alone).
        self.came = {}
        self.arrived = set()     # host: the slots of those who came into the running game and play (HostJob.third_waits)
        self.plays = False       # host on the server's relay: its own X4 is past the first step (HostJob.steps_run)
        self.failed_joins = []   # host: the slots whose game did not match the others' on their way in (failedjoin.Failures)
        # x4ls server --stop waits for these (serverkeep.py): slot -> since when its player is on the way in; and the step
        # this PC's own X4 is at
        self.server, self.on_way, self.own_step = None, {}, 0
        # the press's own save (PRESSED): the host's client's rows name it; the request's mark only without its row
        self.press_tick = None   # host: the step of the newest press (its RESYNC_PRESSED row)
        self.press_seen = None   # host: the clock when that row was seen here
        self.press_used = None   # host: the press_tick a press took as its own (a new press needs a newer row)
        self.press_prev = None   # host: press_used when this press was requested
        self.press_mark = -1     # host: the newest desync save's tick when this press was requested (-1: none)
        self.press_clock = None  # host: the clock of this press's request
        self.press_polls = 0     # host: 'saving' polls of this press without its row (own_floor)
        self.again = 0           # host: the number of the newest ask for a save of now (save_again), new at every ask
        self.again_at = None     # host: its clock while that save is waited for, None: it is not
        self.again_row = None    # host: press_tick at that ask: another one is the new save's row
        self.save_talk = ''      # host: whose conversation X4 refuses that save for: a slot, 'own', '' = none or not known
        self.save_word = None    # host: the gate's newest word of a desync save: ('asked'|'saved'|kind, tick, why, clock)
        self.save_said = None    # host: the refusal the page was told (said once a reason)
        self.room = None         # host: the waiting room's letin.Door, once there is one (HostJob.in_session)
        self.reason_known = False   # whether this reload is for a friend (joinwords.begins)
        self.room_no = False     # host: its X4 cannot begin a Resync for the waiting room's friends (letin.Door.refused)
        self.refusal = None      # host: X4's refusal of the press's save in words (save_refusal), once its row came
        self.left_game = False   # host: its X4 left the game and stands at the start menu (LEFT_AT_MENU)
        self.put_off = None      # host: why the game puts its desync save off now (SAVE_PUT_OFF), None: it does not
        self.put_off_at = None   # host: the clock when this press's save was last seen put off (the waits run from there)
        self.collecting = False  # host: the players' sectors are being put together for this press's save (SECTORS_SHUT)
        self.agreed = None       # host: (steps to the save, its step, the clock when X4 said so): the game is on its way there
        self.agreed_step = None  # host: (the newest step a row named since, the clock then)
        self.agreed_at = None    # host: the clock when it was last seen on its way: the waits run from there
        self.slow_said = False
        self.refused_at = None   # host: the clock of X4's last refusal of this press's save: it is tried again (SAVE_WAIT_S)
        self.save_retries = 0    # host: count of X4 save refusal / retry notices during this resync
        self.word_at = None      # join: the clock of the relay's '1' (the host's resync under way: its seconds on the page)
        self.word_said = None    # join: the seconds the page was last told (every WORD_TELL_S)
        self.mod_mismatch = None # plain-English Workshop/mod mismatch reason from relay (EXTENSIONS_MISMATCH / DESYNC_CAUSE)
        self.look = look         # join: look() -> True once the game's code names another game (LOST_LINE)
        self.steps_seen = set()  # join: the first two steps this PC's X4 named; one alone is the join's own: it still loads
        self.lost_at = None      # join: the clock when the relay went while this PC was still loading
        self.look_at = None      # join: the clock of the next look
        self.found = []          # join: what a look found (its thread puts it here)
        self.looking = None      # join: that thread
        self.stood = (0, None)   # join: the last step this PC's X4 named, and the clock when it came
        self.gone = None         # join: gone() -> True once the server says that the game has ended (netlobby.late_join)
        self.gone_at = 0         # join: the clock of its next question
        self.late = False        # join: this PC came into the running game (netlobby.late_join): its game's end is looked
        #                          behind at any step, for it hears of a Resync only once it has caught up (25 Dec)
        self.look_text = 'look'  # join: which of the texts says why it is looked for

    # ---- input ----
    def note_digests(self, line):
        """Parse optional digests=1:<hex>,2:<hex>,... from SYNCVIEW_OUT or SYNCVIEW_SPLIT into diverged_slots / host_outlier."""
        m = DIGESTS_FIELD.search(line)
        if not m:
            return
        digests = {}
        for part in m.group(1).split(','):
            s_txt, sep, hx = part.partition(':')
            if sep and s_txt.isdigit() and hx:
                digests[int(s_txt)] = hx.lower()
        if len(digests) < 2 or 1 not in digests:
            return
        host_d = digests[1]
        differing = tuple(sorted(s for s, d in digests.items() if s != 1 and d != host_d))
        self.active_slots = len(digests)
        self.diverged_slots = differing
        if len(digests) >= 3:
            by_d = {}
            for s, d in digests.items():
                by_d.setdefault(d, []).append(s)
            host_group = len(by_d.get(host_d, ()))
            best_other = max((len(g) for d, g in by_d.items() if d != host_d), default=0)
            self.host_outlier = best_other > host_group
        else:
            self.host_outlier = False

    def client_line(self, k, line):
        # X4 rebuilt its graphics device (a lost device) with NVIDIA Streamline active: the second setup fails (the gate's
        # guard keeps it from the released DLL, lockstep_streamline.h). Streamline being loaded is no reason to restart
        # (plain resyncs stay in place, live 13 Dec P3); nor, by default, is a SEEN lost device (forced rebuilds survived
        # in place, F2): netlobby.hand_over keeps X4 and tells the player once that DLSS stays off, or restarts this PC's
        # X4 with X4MP_LOST_DEVICE_RESTART=1. Said once.
        if not self.streamline and 'SLHelper::Implementation::' in line and ('SetVulkanInfo() error' in line or 'Could not shutdown' in line):
            self.streamline = True
            self.log('rejoin: X4 rebuilt its graphics device with NVIDIA Streamline active (a lost device): Streamline '
                     'is off in this X4 until it restarts')
        if self.server is not None:
            self.server.chat_line(line)   # (a player may ask for a Resync in the chat)
            line = own_row(line)          # (and the limits of that rest on the rows below)
            at = CLIENT_TICK.search(line)
            self.own_step = max(self.own_step, int(at.group(1))) if at else self.own_step
        elif self.by_itself and not self.own_relay and 'NATIVE_GATE ' in line:
            at = CLIENT_TICK.search(line)
            self.own_step = max(self.own_step, int(at.group(1))) if at else self.own_step
        if self.look is not None and 'NATIVE_GATE ' in line:
            at = CLIENT_TICK.search(line)
            if at and int(at.group(1)) > self.stood[0]:
                self.stood = (int(at.group(1)), self.clock())
        if self.role == 'host' and not self.own_relay and 'NATIVE_GATE ' in line:
            if not self.plays:
                at = CLIENT_TICK.search(line)
                self.plays = bool(at) and int(at.group(1)) > 1   # (step 1 is still the load's)
            self.client_join(line)
            lost = CLIENT_LOST.search(line)
            if lost:
                self.may_come_back(int(lost.group(1)))
        if self.late and self.handed_at is None and 'NATIVE_GATE JOIN_HANDOVER ' in line:   # one join at a time: its own
            found = CLIENT_JOIN.search(line)
            self.handed_at = int(found.group(4) or found.group(2)) if found else None
            if self.handed_at is not None and self.lost_at is not None and self.stopped is None:   # the server was wrong: it plays
                self.lost_at = None
                self.tell_ended(None)
        if 'SYNCVIEW_SPLIT' in line:
            found = SPLIT_ROW.search(line)
            if found:
                steps = found.group(4)
                if found.group(1) == 'back':
                    self.came_back(int(found.group(2)), int(steps) if steps.isdigit() else 1)
                    return
                self.client_split = {'kind': found.group(1), 'start': int(found.group(2)),
                                     'steps': int(steps) if steps.isdigit() else 1, 'why': found.group(5) or ''}
                self.note_digests(line)
                if not self.own_relay:
                    self.unlike(found.group(1) in ('checking', 'apart'))
            return
        if 'SYNCVIEW_OUT' in line:
            found = SYNCVIEW_OUT.search(line)
            if found:
                self.note_digests(line)
            if found and self.desync is None:
                self.desync = int(found.group(1))
                self.split_at = self.clock()
                self.unlike(True)
                self.mark('desync')
        if self.role == 'host' and ('_SAVE' in line or 'RESYNC_PRESSED' in line):
            self.save_line(line)
        if self.role == 'host' and 'ROOM_PRESS' in line and ROOM_NO.search(line):
            self.room_no = True
        if self.agreed is not None:
            found = STEP_ROW.search(line)
            step = int(found.group(1) or found.group(2)) if found else 0
            if step > self.agreed_step[0]:
                self.agreed_step = (step, self.clock())
        if self.role == 'host' and LEFT_AT_MENU in line:
            self.left_game = True
        if self.look is not None and len(self.steps_seen) < 2:
            at = CLIENT_TICK.search(line)
            if at:
                self.steps_seen.add(int(at.group(1)))
                # it plays after all; a late joiner's steps are its catching up, which goes on without a game: JOIN_HANDOVER
                if len(self.steps_seen) > 1 and self.lost_at is not None and self.stopped is None and not self.late:
                    self.lost_at = None
                    self.tell_ended(None)
        if self.lost_at is not None and CHOSE in line:
            self.lost_at = None   # they do not wait for the host
        if 'RESYNC_' not in line and 'SESSION_ENDED' not in line:
            return
        stopped = STOPPED.search(line)
        if stopped and stopped.group(1) != 'resync' and self.stopped is None:
            self.stopped = stopped.group(1)   # the session is over here: a restart needs no relay and no wait
            self.mark('stopped')
            begun = len(self.steps_seen) > 1
            if stopped.group(1) == 'server_stop' and self.look is not None:
                self.lost('look_left')
            gone = GONE_LINE.search(line) if self.look is not None else None
            if gone and (begun or ' reason=193 ' in line) and (not self.late or self.handed_at is not None and not LOST_LINE.search(line)):
                self.lost('look_left' if gone.group(1) else 'look_gone')
            elif gone and not gone.group(1) and (not begun or LOST_LINE.search(line)) and not (self.late and ' reason=193 ' in line):
                self.lost('look_on' if begun else 'look')
            elif self.look is not None and self.late:
                refused = REFUSED_LINE.search(line)   # behind the finished join the relay's stop is everybody's
                if refused and (self.handed_at is None or int(refused.group(1)) < self.handed_at):
                    self.lost('look_apart')
                elif not refused and self.handed_at is None and stopped.group(1) in ('stop', 'error'):
                    self.lost('look_out')   # the ended page asks LEAVE by itself: its player has not left (193: the relay ended the join)
        found = WORD.search(line)
        if found:
            before, self.seen_word = self.seen_word, None if found.group(2) == '-' else found.group(2)
            if self.role == 'join':
                if self.seen_word == '1' or str(self.seen_word or '').startswith('2') and before != '1':
                    why = WORD_JOIN.search(line)
                    self.reload_for(why is not None and why.group(1) == 'hot', () if why else None)
                if self.seen_word == '1':
                    self.mark('saving')
                    self.word_at, self.word_said = self.clock(), 0
                    self.show('saving', TEXT['saving'], True)
                elif self.seen_word is None and self.phase == 'play' and 'saving' in self.times:
                    self.show('cancelled', self.text('cancelled'))
        found = END_SEEN.search(line)
        if found:
            self.seen_where = parse_where(found.group(2))
            if self.role == 'join' and self.seen_where.get('stopped'):
                self.show('cancelled', TEXT['server_stopped'])   # no next round: the ended page is this player's to leave
            else:
                self.ended = True
                self.mark('ended')
        if ENDED.search(line):
            self.ended = True
            self.mark('ended')

    def client_join(self, line):
        """The host on the server's relay: who comes and goes, as this PC's own X4 says it (CLIENT_JOIN)."""
        found = CLIENT_JOIN.search(line) if 'NATIVE_GATE JOIN_' in line else None
        if found is None:
            if self.handover_at:
                at = CLIENT_TICK.search(line)
                for slot in [k for k, tick in self.handover_at.items() if at and int(at.group(1)) > tick]:
                    del self.handover_at[slot]
                    self.arrived.add(slot)
                    self.is_back(slot)
                    self.on_way.pop(slot, None)
                    self.join_state(slot, 'joined')
            return
        what, slot = found.group(1), int(found.group(3))
        self.note_came(slot, CLIENT_JOIN_STEP.get(what, 'failed'), found.group(5) == 'mismatch')
        if what == 'HANDOVER':
            self.away.discard(slot)
            self.handover_at[slot] = int(found.group(4) or found.group(2))
        elif what == 'ABORT':
            self.away.add(slot)
            self.handover_at.pop(slot, None)
        self.join_state(slot, CLIENT_JOIN_STEP.get(what) or ('dropped' if found.group(5) == 'dropped' else 'failed'))

    def note_came(self, slot, state, unlike=False):
        """Host: a step of a player's way into the running game (self.came). unlike: the join ended because its game did not
        match: the server tells the host to press Resync, and that player's launcher looks for the continued game so long."""
        (self.arrived.add if state == 'joined' else self.arrived.discard)(slot)
        if state in ON_WAY:
            self.on_way.setdefault(slot, self.clock())
        elif state in ('joined', 'failed', 'dropped'):
            self.on_way.pop(slot, None)
        if state in LET_IN:
            self.came[slot] = None
        elif state in ('failed', 'dropped') and self.phase == 'play' and not (self.manual or self.restarting or self.relay_over):
            if unlike:   # (a Resync that ends a join, too: its player comes along)
                self.failed_joins.append(slot)
                self.came[slot] = self.clock() + LOOK_APART_S
            elif state == 'dropped' or self.came.get(slot, 0) is None:   # not the row behind a mismatch
                self.came.pop(slot, None)

    def may_come_back(self, slot):
        """Host: slot's player went. After a lost line their launcher looks for the continued game (GONE_LINE), after a crash or
        Leave they join it again themselves, so a Resync waits for them as for the others (rejoin.START_AFTER_S at most, when
        nothing is heard of them)."""
        self.arrived.discard(slot)
        if self.phase == 'play' and not (self.manual or self.restarting or self.relay_over):
            self.came[slot] = self.clock() + LOOK_GONE_S

    def came_now(self):
        """Host: the slots whose players came into the running game, or lost their line, and are waited for in the next round."""
        return sorted(k for k, until in self.came.items() if until is None or until > self.clock())

    def came_back(self, start, steps):
        """The split told as out of sync is equal again (SPLIT_ROW kind=back): in sync from here on; a later one is judged anew."""
        self.apart = self.open = self.split_at = None
        self.verdict = 'checking'   # (no longer 'apart'; step() tells the page what heal_verdict() says now)
        self.healed.append(start)
        self.backs.append(self.clock())
        self.healed_split = {'start': start, 'steps': max(1, steps)}
        self.client_split = {'kind': 'healed', 'start': start, 'steps': max(1, steps), 'why': ''}
        self.unlike(False)   # (X4 looked at a whole round and at the world)
        self.diverged_slots, self.host_outlier = (), False
        self.log(f'rejoin: the split from step {start} is equal again: the game is in sync')

    def server_desync(self, desync):
        """The server's answer for its relay's game: {tick, mismatches}. This PC's X4 says 'apart' once a game only."""
        count = desync.get('mismatches') if isinstance(desync, dict) else None
        if isinstance(count, int) and not self.own_relay:
            if count > self.server_unequal:
                self.counted, self.equal_at = self.own_step, None
                self.unlike(True)
            elif desync is not self.answered and self.counted is not None and self.own_step - self.counted >= 2 * HEAL_STEPS:
                self.equal_at = self.equal_at or self.clock()   # no step more was unlike since an answer before, and the game went on
                if self.own_step - self.counted >= self.alike_steps() + HEAL_STEPS:
                    self.unlike(False)
            self.server_unequal, self.answered = max(self.server_unequal, count), desync   # (the same answer is read every second)

    # ---- a game that stays out of sync ----
    def unlike(self, yes):
        """The players' games are unlike now, or alike again."""
        if not yes:
            self.unlike_at = None
        elif self.unlike_at is None:
            self.unlike_at = self.clock()

    def alike_steps(self):
        """So many equal steps in a row make the games equal: a round of the ships' places, and a census step of the whole world. An
        unlike world shows at its census steps alone, and every step between two of them is equal."""
        return HEAL_STEPS + max(0, self.census_stride)

    def alike_again(self, step):
        """This PC's relay: whether enough steps were equal behind its RESYNC row, at this step of the relay's."""
        if self.healed_tick is not None and (self.split_tick is None or self.healed_tick > self.split_tick) and (
                self.clock() - self.healed_at >= self.alike_steps() / 15 if step is None
                else step - (self.healed_tick - 1) >= self.alike_steps()):
            self.unlike(False)

    def unlike_for(self, now):
        """The seconds the games are known to be unlike. While the steps are equal it stands still: in a slow game a census step is
        more than five minutes away, and a short split that is over would have everybody load. An unlike step more counts it all."""
        if self.unlike_at is None:
            return 0.0
        world = any(split is not None and split['why'] == 'census' for split in (self.apart, self.client_split))
        over = self.equal_at if not self.own_relay else self.healed_at if (
            self.healed_tick is not None and (self.split_tick is None or self.healed_tick > self.split_tick)) else None
        return (now if world or over is None else over) - self.unlike_at

    def by_itself_due(self, now):
        """Out of sync for BY_ITSELF_S without a break, and nothing under way: the launcher starts the Resync. It waits for a player
        on the way in, a save, a Resync. Mods that differ would only part the game again."""
        if not self.by_itself or self.off or self.tell is None or self.mod_mismatch:
            return False
        if self.own_relay:
            self.alike_again(self.relay_step)
        elif self.client_split is not None and self.client_split['kind'] == 'healed':
            self.unlike(False)   # this X4's newest word of it
        if self.unlike_for(now) < BY_ITSELF_S:
            return False
        if (self.phase not in ('play', 'off', 'failed', 'cancelled') or self.phase == 'play' and self.manual or self.restarting
                or self.left_game or self.stopped is not None or self.ended or self.relay_over
                or any(now - since < ON_WAY_S for since in self.on_way.values())):
            return False
        braked, self.braked = self.braked, len(unasked(now)) >= BY_ITSELF_MAX
        if self.braked and not braked:
            self.log(f'rejoin: out of sync for {int(BY_ITSELF_S / 60)} minutes: no Resync by itself, there were {BY_ITSELF_MAX} within '
                     f'{int(BY_ITSELF_WITHIN_S / 60)} minutes')
            if self.phase == 'off' and self.why == 'manual':
                self.advise('flagged', 'manual')
        return not self.braked

    def by_itself_soon(self):
        return self.by_itself and not (self.off or self.tell is None or self.mod_mismatch or self.braked)

    def by_itself_words(self):
        if self.by_itself_soon():
            return f'The game resyncs by itself after {int(BY_ITSELF_S / 60)} minutes, or now when you press Resync.'
        if self.braked:
            return (f'It was resynced {BY_ITSELF_MAX} times within {int(BY_ITSELF_WITHIN_S / 60)} minutes, so nothing happens by itself '
                    'for a while: press Resync when you are ready.')
        return 'Nothing restarts by itself: press Resync when you are ready.'

    def join_state(self, slot, state):
        """A step of a slot's way back into the kept game: its wait starts again (JOIN_WAIT_S)."""
        if self.phase in ('joining', 'joincheck') and slot in self.joins and state != self.joins[slot]:
            self.joins[slot] = state
            self.mark(f'slot{slot}_{state}')
            self.join_moved = self.clock()
            self.log(f'rejoin: join resync: slot {slot} {JOIN_STEP.get(state, state)}')
            self.join_progress()

    def relay_line(self, line):
        ext_mm = RELAY_EXT_MISMATCH.search(line)
        if ext_mm:
            self.mod_mismatch = ext_mm.group(1).strip()
        found = RELAY_STEP.match(line)
        if found:
            self.relay_step = int(found.group(1))
            return
        found = RELAY_DESYNC.match(line)
        if found:
            self.alike_again(int(found.group(1)))   # (the split before it may have ended, and nobody asked since)
            self.unlike(True)
            self.split_tick = int(found.group(1))
            self.splits += 1
            sm = DESYNC_SLOTS.search(line)
            if sm:
                self.diverged_slots = tuple(sorted(int(s) for s in sm.group(1).split(',') if s.isdigit()))
            am = DESYNC_ACTIVE.search(line)
            if am:
                self.active_slots = int(am.group(1))
            self.host_outlier = bool(DESYNC_HOST_OUTLIER.search(line))
            if self.split_at is None:
                self.split_at = self.clock()
            if self.open is not None and self.healed_tick is not None and self.healed_tick >= self.open['start'] \
                    and self.split_tick - (self.healed_tick - 1) >= HEAL_STEPS:   # it healed, but nobody asked in between
                self.healed.append(self.open['start'])
                self.open = None
            if self.open is None and self.verdict != 'apart':   # a new split (an unsettled one goes on: CHECK_MAX_S)
                count = MISMATCHES.search(line)
                first = int(found.group(2))   # the session's first differing step: the first split's own
                self.open = {'start': first if not self.healed and self.healed_split is None else self.split_tick, 'at': self.clock(),
                             'base': int(count.group(1)) - 1 if count else None}
            elif self.open is not None and self.split_tick - self.open['start'] >= CHECK_STEPS:
                self.open['again'] = True   # it differs again before it healed: the ships' places, a round later
        if found and self.desync is None:
            self.desync = int(found.group(2))
            self.mark('desync')
        found = RELAY_RESYNC.match(line)
        if found:
            self.healed_tick, self.healed_at = int(found.group(1)), self.clock()
            count = MISMATCHES.search(line)
            self.healed_count = int(count.group(1)) if count else None
        if RELAY_END.match(line):
            self.relay_over = True
            self.mark('relay_end')
        removed = RELAY_KICK.match(line)
        if removed:
            self.removed.add(int(removed.group(1)))
        dropped = RELAY_DROP.match(line)
        if dropped and self.phase == 'play' and not self.manual and not self.restarting and not self.relay_over:
            self.dropped_slots.add(int(dropped.group(1)))
        if dropped:
            self.note_came(int(dropped.group(1)), 'dropped')
            # However the player went (25 Dec: their line, their X4's crash, Leave): the host's Resync is how they come back
            # into their own place, so its lobby waits for them, as the server's does. Only a lost line did before, and a
            # game of two started again at once without the player whose X4 had crashed. Who left while still coming in
            # (away) finds their place open in the next round, too, and comes in while it runs.
            slot = int(dropped.group(1))
            if slot not in self.removed and (slot not in self.away or RELAY_LOST.match(line)):
                self.may_come_back(slot)
        joined_back = RELAY_JOIN.match(line)
        if joined_back:
            self.note_came(int(joined_back.group(1)), joined_back.group(2), 'reason=mismatch' in line)
        if joined_back and joined_back.group(2) == 'joined':
            self.removed.discard(int(joined_back.group(1)))
            self.dropped_slots.discard(int(joined_back.group(1)))
            self.away.discard(int(joined_back.group(1)))
            if not UNEQUAL_JOIN.search(line):
                self.is_back(int(joined_back.group(1)))
        elif dropped:
            self.away.add(int(dropped.group(1)))
        if self.phase in ('joining', 'joincheck'):
            found = RELAY_JOIN.match(line) or RELAY_DROP.match(line) or RELAY_REJOIN.match(line)
            slot = int(found.group(1)) if found else None
            if slot in self.joins:
                state = found.group(2) if found.re is RELAY_JOIN else ('dropped' if found.re is RELAY_DROP else 'told')
                bad = UNEQUAL_JOIN.search(line) if state == 'joined' else None
                if bad:   # J6 14 Dec: a join only observed (join_observe) whose digests differed is no join of this game
                    state = 'failed'
                    self.log(f'rejoin: join resync: slot {slot} joined with {bad.group(1)} digests unlike the '
                             f"session's (the first at step {bad.group(2) or '?'})")
                self.join_state(slot, state)

    def reload_for(self, hot, names=None):
        """What the reload that begins now is for (joinwords.begins)."""
        self.reason_known = True
        joinwords.begins(hot, names)

    def request(self, on, restart=False, asked=True, joining=False):
        """The host's Resync (on) or Cancel (not on). restart: the host's bare /restart (RESYNC|restart): the same steps
        (the game saved now and continued), told as a restart. asked=False: nobody pressed it (by_itself_due). joining: for the
        friends in the waiting room (RESYNC|join). A game out of sync needs the Resync with or without them."""
        if self.role != 'host':
            return
        if on:
            if self.phase in ('play', 'off', 'failed', 'cancelled'):
                # a new press: the join path again (join_possible), but not for a player who just did not come back by it
                still = [k for k in self.not_back if k in self.away or k in self.diverged_slots]
                self.join_failed = f'player {", ".join(map(str, still))} did not come back by it before' if still else None
                self.not_back, self.not_back_news = (), ''
                self.reload_for(joining and self.in_sync(), self.room.names() if self.room is not None else None)
                if asked:
                    self.log('rejoin: the host ' + ('typed /restart: the game is saved now and restarted for everyone from that '
                                                    'save' if restart else 'pressed Resync: the game is saved and restarted for everyone'))
                self.restart_now = bool(restart)
                self.manual = True
                RESYNC_T0[0] = None   # a new press: a new timetable
                self.mark('pressed')
                self.phase = 'play'
                self.before = None   # a desync save from before the press (the split's) is not this restart's
                self.offer = None
                # the mark AT the request (not at the first 'saving' visit, which a held session loop can make after the
                # press's own save was collected); the press's row, when seen, names its save better (own_floor)
                newest = desync_save(self.run_dir)
                self.press_mark = newest['tick'] if newest is not None else -1
                self.press_clock, self.press_prev, self.press_polls = self.clock(), self.press_used, 0
                self.save_said, self.refusal, self.left_game = None, None, False
                self.save_retries = 0
                self.again_at = None
        elif self.phase in ('joining', 'joincheck'):
            self.log('rejoin: the host cancelled the join resync: the players sent back join on by themselves; nothing more')
            self.phase, self.manual, self.cancel = 'cancelled', False, True
            self.why = 'cancel'
        elif self.phase == 'saving' and self.collecting and not self.left_game and self.stopped is None:
            self.log("rejoin: the host's Cancel comes too late: the players' sectors are being put together already")
            self.show('saving', TEXT['too_late'], True, news=TEXT['too_late'])
        elif self.phase == 'saving':
            self.log('rejoin: the host cancelled the restart')
            self.cancel = True

    # ---- the press's own save (PRESSED) ----
    def save_line(self, line):
        """The host's client's rows of a press and of its save: the press's step, the gate's newest word of the save."""
        now = self.clock()
        found = PRESSED.search(line)
        if found:
            self.press_tick, self.press_seen, self.save_word = int(found.group(2)), now, None
            self.left_game = False   # (pressed in the running game: a row from before it says nothing of this press)
            self.no_call()
            return
        found = SAVE_ASKED.search(line)
        if found:
            if found.group(2) != 'true':
                self.save_word = ('not_asked', None, found.group(3) or 'not asked', now)
            elif self.save_word is None:
                self.save_word = ('asked', None, '', now)
            self.no_call()
            self.collecting = self.collecting or bool(SECTORS_ASKED.search(line))
            return
        if 'SECTOR_SAVES' in line:
            self.collecting = bool(SECTORS_SHUT.search(line)) or self.collecting and not SECTORS_OPEN.search(line)
            return
        found = SAVE_AGREED.search(line)
        if found:
            due, at = int(found.group(1)), int(found.group(2))
            self.agreed, self.agreed_step = (max(0, due - at), due, now), (at, now)
            return
        found = SAVE_PUT_OFF.search(line)
        if found:
            self.put_off = found.group(1)
            return
        if SAVE_ARMED.search(line):   # the save (put off, or agreed) is made now: from here its word is due again
            if self.agreed is not None:
                self.agreed, self.agreed_at = None, now
            self.put_off = None
            return
        found = SAVE_DONE.search(line)
        if found:
            self.put_off, self.agreed, self.save_word = None, None, ('saved', int(found.group(1)), '', now)
            return
        found = SAVE_TROUBLE.search(line)
        if found:
            self.put_off, self.agreed, self.collecting = None, None, False
            if found.group(1) in ('FAILED', 'RETRY', 'WAITS'):
                self.save_retries += 1
            self.save_word = ('gave_up' if found.group(1) == 'GAVE_UP' else 'refused', int(found.group(2)), found.group(3), now)
            self.save_talk = found.group(4) or ''

    def no_call(self):
        """A press whose save waits for the end of a call is asked for behind it, so the call named before is over. No row
        says so by itself, and while a reason stands nothing runs out. The other reasons are of a save already asked for."""
        if self.put_off == 'call':
            self.put_off = None

    def save_from(self, now):
        """The clock the waits for the save run from at the earliest: now, while the game is on its way to the step its
        save is agreed for (SAVE_AGREED); 0 when nothing holds them."""
        if self.agreed is not None:
            steps, due, seen = self.agreed
            step, step_at = self.agreed_step
            if step >= due or now - step_at > STEP_GAP_S:
                self.agreed = None   # it is there, or it stands still: the waits run
            else:
                self.agreed_at = now
                if now - seen > SLOW_TELL_S and not self.slow_said and not self.collecting and self.put_off is None:
                    self.slow_said = True
                    self.log(f'rejoin: the game runs slowly: its save is agreed {steps} steps after the word of it, {now - seen:.0f} s '
                             'ago; it is waited for')
                    self.show('saving', TEXT['save_slow'], True)
        return max(self.put_off_at or 0, self.agreed_at or 0)

    def own_floor(self, now):
        """A press in 'saving': its own save is the newest desync save NEWER than this step; None while not known. Its
        row names it (its step: X4 saves after it). The row comes before the request's row in the same X4 log, so the
        session loop's next full read of that log has it: a second 'saving' poll still without it is a request made
        without the row (a test rig's line), whose save is the first one newer than the newest at the request
        (Watch.request). An automatic restart: as before (self.before)."""
        if not self.manual:
            return self.before
        if self.again_at is not None and self.press_tick == self.again_row:
            return None   # a save of now is asked (save_again): its row is still to come
        if self.press_tick is not None and self.press_tick != self.press_prev:
            self.press_used = self.press_tick
            return self.press_tick - 1
        self.press_polls += 1
        if self.press_polls >= 2:
            return self.press_mark if self.before is None else max(self.before, self.press_mark)
        return None

    def save_again(self, now):
        """The join resync is given up long after the press: X4 is asked for a save of now (the number in the page's state,
        X4LAN_RESYNC_UI: mp_menu.save_again; it answers with a new RESYNC_PRESSED row, which names that save as a press's)."""
        self.again, self.again_at, self.again_row = max(self.again + 1, int(now)), now, self.press_tick
        self.save_word, self.save_said, self.refusal = None, None, None
        self.log('rejoin: the host played on since the press: its game is saved again now' if self.press_tick is not None
                 else 'rejoin: X4 is asked for a save of now')

    def again_over(self, now, floor):
        """The save of now is not to be had (no row of it, X4's refusal for good, nothing in SAVE_FALLBACK_S): the save of
        the press, as before. A save the game itself puts off is waited for, as a press's is."""
        if self.press_tick == self.again_row:
            why = 'its X4 did not answer' if now - self.again_at > SAVE_AGAIN_ROW_S else None
        else:
            why = self.save_trouble(now, floor)
            if why is None and self.put_off is None and now - max(self.again_at, self.save_from(now)) > SAVE_FALLBACK_S:
                why = 'not saved in time'
        if why is None:
            return False
        self.log(f'rejoin: no save of now ({why}): the save of the press is taken')
        self.again_at, self.press_tick = None, self.again_row
        self.save_word, self.refusal = None, None
        return True

    def save_trouble(self, now, floor):
        """A press in 'saving' still without its save: 'save_missing' or 'save_refused' when it is let go now, else None.
        X4's refusal (its retry rows) is said on the host's page at once, with its reason and what to do; a press with no
        word of its save from X4 SAVE_WORD_S after its row is let go (the next press works at once, a /restart too). A
        host who left the game (LEFT_AT_MENU, or its session ended) makes no save: let go at once."""
        if self.manual and (self.left_game or (self.put_off is not None and self.stopped is not None)):
            self.put_off = None
            return 'left' if self.left_game or self.stopped == 'leave' else 'ended'
        if not self.manual or self.press_seen is None or self.press_used is None or self.press_used != self.press_tick:
            return None   # no row of this press here: the waits as before (SAVE_FALLBACK_S, SAVE_WAIT_S)
        if self.put_off is not None:   # the game waits with it and says so: nothing runs out here
            reason, when = save_put_off(self.put_off)
            self.refusal, self.put_off_at = reason, now
            if self.save_said != reason:
                self.save_said = reason
                self.log(f"rejoin: the game puts the resync's save off ({self.put_off}): {reason}; the resync goes on {when}")
                self.show('saving', TEXT['save_put_off'].format(why=reason, when=when), True)
            return None
        word = self.save_word
        if word is not None and word[1] is not None and floor is not None and word[1] <= floor:
            word = None   # a row of an older save (the split's)
        if word is not None and word[0] in ('refused', 'gave_up', 'not_asked'):
            if word[2] == 'sectors':   # the game itself called it off, on every PC (the probe's sectors_off), and goes on
                return 'sectors'
            talks = self.save_talk if self.save_talk.isdigit() else ''
            reason, _ = save_refusal(word[2], talks and f'player {talks}', self.save_talk == 'own')   # the log's: no names
            shown, act = save_refusal(word[2], talks and self.slot_label(talks), self.save_talk == 'own')
            self.refusal = reason
            if word[0] != 'refused':
                return 'save_refused'
            self.refused_at = word[3]
            if self.save_said != reason:
                self.save_said = reason
                self.log(f"rejoin: X4 refused the resync's save ({word[2]}): {reason}; it is tried again every second")
                self.show('saving', TEXT['save_refused'].format(why=shown, act=act).strip(), True)
            return None
        if (word is None or word[0] == 'asked') and now - max(self.press_seen, self.save_from(now)) > SAVE_WORD_S:
            return 'save_missing'
        return None

    def why_words(self, why):
        """WHY's words; X4's refusal with its reason."""
        text = WHY.get(why, why)
        refusal = self.refusal
        return f'{text}: {refusal}' if why == 'save_refused' and refusal else text

    def saves(self):
        """The saves of this game, newest first (game_saves): /restart -N takes the N-th."""
        return game_saves(self.run_dir, self.origin, self.origin_walk, self.log)

    def restart(self, back=None, waited=False):
        """The host's /restart -N (back N: the N-th save of game_saves, no save made now), or RESTART without a number
        (the page's Restart from the last save; the chat's /restart when the session cannot save any more): the newest
        save of the game. True when it starts; a second one while a restart or resync runs is ignored; an N beyond the
        list changes nothing and tells the host the list. A session that ended before its first save is home: the press
        waits for that save (waited: it did)."""
        if self.role != 'host':
            return False
        if self.restarting or self.phase not in ('play', 'off', 'failed', 'cancelled'):
            self.log('rejoin: the host asked a restart while one is under way: ignored')
            return False
        saves = self.saves()
        if not saves and back is None and self.stopped is not None and not waited:
            # The ended page is up before the save X4 made at the stop is home (9 to 12 s, 27 Dec): the first press was
            # answered 'no save', and the page took no other one for 30 s. The press is kept (poll).
            self.waiting, self.phase, self.since = self.phase, 'restart', self.clock()
            self.log('rejoin: the host asked a restart: the save made at the stop is not here yet: waited for')
            self.show('restarting', TEXT['restart_waits'], True)
            return True
        if not saves:
            self.log('rejoin: the host asked a restart: this game has no save to restart from yet')
            self.show('failed', TEXT['restart_none'], news=TEXT['restart_none'])
            self.tell_clients('none', TEXT['restart_none'])
            return False
        now = self.clock()
        if back is not None and not 1 <= back <= len(saves):
            text = TEXT['restart_beyond'].format(n=len(saves), s='' if len(saves) == 1 else 's',
                                                 range='-1' if len(saves) == 1 else f'-1 .. -{len(saves)}',
                                                 saves=saves_text(saves, now))
            self.log(f'rejoin: the host asked /restart -{back}: {text}')
            self.tell_clients('none', text)
            return False
        e = saves[(back or 1) - 1]
        self.restarting, self.restart_failed, self.manual, self.cancel = True, False, True, False
        self.restart_back = back
        self.saved, self.offer = e, None
        self.phase, self.since = 'restart', now
        self.reload_for(False)
        self.mark('restart')
        words = save_share(e, now)
        text = TEXT['restart_stopped' if back is None and self.stopped else 'restart'].format(when=words['when'])
        self.log(f"rejoin: the host restarts the game from {e['save'].name} (step {e['tick']}, {words['when']}"
                 + (f', /restart -{back} of {len(saves)} saves' if back is not None else '') + ')'
                 + (f'; the session had ended ({self.stopped})' if self.stopped else '') + ': every player comes back in it')
        self.show('restarting', text, True, news=text, restart=words)
        self.tell_clients('restarting', text)
        return True

    def tell_clients(self, phase, text=''):
        """share(): the newest save and the restart's phase for every client's page and chat (x4ls play's state file)."""
        if self.share is None or self.role != 'host':
            return
        now = self.clock()
        saves = self.saves()
        e = self.saved if self.restarting else (saves[0] if saves else None)
        state = {'phase': phase, 'text': inplace_words(text, self.inplace), 'save': save_share(e, now) if e else None,
                 'saves': [save_share(x, now) for x in saves[:SHARE_SAVES]], 'count': len(saves)}
        self.shared, self.shared_at = (phase, e['tick'] if e else None, len(saves)), now
        self.shared_state = state
        try:
            self.share(state)
        except Exception as error:   # noqa: BLE001 - the clients' line is never worth the restart
            self.log(f'rejoin: the clients were not told: {type(error).__name__}: {error}')

    def progress(self, step, **fields):
        """A step of the change in place for every client's page (RUN/restart-state.lua inplace={step, ...}): the last
        shared state with it."""
        if self.share is None or self.role != 'host':
            return
        state = dict(getattr(self, 'shared_state', None) or {'phase': self.phase, 'text': ''})
        state['inplace'] = {'step': step, **{k: v for k, v in fields.items() if v is not None}}
        self.shared_state = state
        try:
            self.share(state)
        except Exception as error:   # noqa: BLE001 - the clients' line is never worth the change
            self.log(f'rejoin: the clients were not told the step: {type(error).__name__}: {error}')

    def take_offer(self):
        """The host's 'Restart from that save' (RESYNC|offer): the restart continues the offered earlier save."""
        if self.role != 'host' or self.phase != 'saving' or not self.offer or self.fallback:
            return False
        self.fallback = self.offer
        self.mark('fallback')
        self.log(f"rejoin: the host chose the earlier save {self.offer['save'].name} (tick {self.offer['tick']}): the "
                 f"restart continues it")
        self.show('saving', TEXT['fallback'].format(label=self.offer['label'], tick=self.offer['tick']), True)
        return True

    # ---- the steps ----
    def mark(self, what):
        self.times.setdefault(what, self.clock())
        if what in RESYNC_START_MARKS and not self.reason_known:
            self.reload_for(False)   # (an end nobody announced is no friend's)
        if what in RESYNC_START_MARKS:
            resync_begin()
        resync_step(self.log, what)

    def text(self, key):
        """TEXT[key], or its in-sync form when no split is known or it matched again (the host's resync of a game in sync)."""
        return TEXT.get(f'{key}_in_sync', TEXT[key]) if self.in_sync() else TEXT[key]

    def in_sync(self):
        """No split is known, or it matched again, as the page was last told."""
        return self.desync is None or self.verdict in ('healed', 'checking')

    def show(self, phase, text, running=False, **extra):
        text = joinwords.of(inplace_words(text, self.inplace))
        if phase == 'saving' and self.again_at is not None:
            extra['save_again'] = self.again
        if 'news' in extra:
            extra['news'] = joinwords.of(inplace_words(extra['news'], self.inplace))
        if joinwords.hot() and phase not in ('flagged', 'checking', 'healed'):
            extra['join'] = True   # (the page X4 draws anew once the game is over: native_gate_probe.lua mp_menu.for_a_friend)
        if self.not_back and phase == 'flagged':
            extra.setdefault('news', self.not_back_news)
        if self.show_cb is not None:
            try:
                self.show_cb({'phase': phase, 'text': text, 'running': bool(running), **extra})
            except Exception as error:   # noqa: BLE001 - the page's line is never worth the restart
                self.log(f'rejoin: the page was not told: {type(error).__name__}: {error}')

    def told(self, word):
        if self.tell is None:
            return False
        try:
            return bool(self.tell(word))
        except Exception as error:   # noqa: BLE001 - a relay that cannot be told: no restart
            self.log(f'rejoin: the relay was not told {word[:1]}: {type(error).__name__}: {error}')
            return False

    def heal_verdict(self, now=None):
        """Where the newest split stands (the module's split rule): 'checking', 'healed' or 'apart' (sticky)."""
        now = self.clock() if now is None else now
        if self.verdict == 'apart' or self.apart is not None or self.desync is None:
            return 'apart'
        if self.splits == 0 and self.client_split is not None:   # no relay rows on this PC: its client's verdict
            c = self.client_split
            if c['kind'] == 'apart':
                self.apart = self.apart or {'start': c['start'], 'why': c['why'] or 'apart'}
                return 'apart'
            if c['kind'] == 'healed':
                if self.healed_split is None or self.healed_split['start'] != c['start']:   # (a new one is told; the same one once)
                    self.healed_split = {'start': c['start'], 'steps': c['steps']}
                return 'healed'
            return 'apart' if self.split_at is not None and now - self.split_at >= CHECK_MAX_S else 'checking'
        o = self.open
        if o is None:
            if self.healed_split is not None:
                return 'healed'
            if self.splits == 0 and self.split_at is not None:   # only this client's word (SYNCVIEW_OUT), no verdict
                o = self.open = {'start': self.desync, 'at': self.split_at, 'base': None}
            else:
                return self.verdict or 'checking'
        if o['start'] and self.census_stride > 0 and o['start'] % self.census_stride == 0:
            self.apart = {'start': o['start'], 'why': 'census'}
            return 'apart'
        if o.get('again'):
            self.apart = {'start': o['start'], 'why': 'stays'}
            return 'apart'
        healed = self.healed_tick is not None and (self.split_tick is None or self.healed_tick > self.split_tick)
        # equal, but not yet through one whole round of the ships' places: a slow or waiting game is checked for longer
        waits = healed and self.relay_step is not None and self.relay_step - (self.healed_tick - 1) < HEAL_STEPS
        if healed and not waits and now - self.healed_at >= HEAL_S:
            self.healed.append(o['start'])
            steps = self.healed_count - o['base'] if self.healed_count is not None and o['base'] is not None else 1
            self.healed_split = {'start': o['start'], 'steps': max(1, steps)}
            self.open = None
            if sum(1 for start in self.healed if o['start'] - start < FLAP_STEPS) >= FLAP_SPLITS:
                self.apart = {'start': o['start'], 'why': 'often'}
                return 'apart'
            return 'healed'
        since = now - o['at']
        if (since >= CHECK_MAX_S and not waits) or (since >= CHECK_S and not healed):
            self.apart = {'start': o['start'], 'why': 'flicker' if since >= CHECK_MAX_S and healed else 'stays'}
            return 'apart'
        return 'checking'

    def split_words(self):
        """'One step differed at step 577 and matched again' (the newest healed split)."""
        s = self.healed_split or {'start': self.desync, 'steps': 1}
        if s['steps'] <= 1:
            return f"One step differed at step {s['start']} and matched again"
        return f"{s['steps']} steps differed from step {s['start']} and matched again"

    def advice(self, why):
        """The host's page line while the game goes on out of sync without a restart: what happened and what to do. A
        split refused for coming soon after a restart or the third in 30 minutes is a game that splits again from its desync
        save: the newest save of the game from before a split (savedgames.in_sync_save) is the one to continue."""
        step = f' since step {self.desync}' if self.desync is not None else ''
        if why == 'server':   # said once: pressing again would do the same (never "press Resync" here)
            saved = desync_save(self.run_dir)
            name = (f"{saved['save'].name.split('.')[0]} (step {saved['tick']})" if saved is not None
                    else "this game's newest save")
            state = f'Out of sync{step}: the' if self.desync is not None else 'The'
            return (f"{state} restart did not happen: {WHY['server']}. The game goes on. To restart it: stop the game and "
                    f"host it again with Continue from {name}; the other players join it with the code.")
        if why in ('left', 'ended'):   # said at the start menu: what the page's Restart does from here
            return (f"The resync did not happen: {WHY[why]}. " +
                    ('Restart brings everyone back in the last save.' if self.saves() else TEXT['restart_none']))
        if self.restart_failed:   # the host's /restart that could not end the session
            return f"The restart did not happen ({WHY.get(why, why)}): the game goes on. Try /restart again."
        if self.desync is None and self.manual:   # the host's resync of a game in sync: it goes on as it was
            if why == 'cancel':
                return TEXT['cancelled_in_sync']
            again = ' Press Resync to try again.' if why in ('save', 'relay', 'save_missing', 'save_refused', 'sectors') else ''
            return f"The resync did not happen ({self.why_words(why)}): the game goes on.{again}"
        saved = desync_save(self.run_dir)
        verdict = self.heal_verdict() if why == 'manual' else 'apart'
        if verdict == 'checking':
            start = (self.open or {}).get('start', self.desync)
            return f"In sync so far: checking a difference at step {start}."
        if verdict == 'healed':
            return f"{self.split_words()}: the game is in sync."
        if self.apart and self.apart.get('start'):
            step = f" since step {self.apart['start']}"
        if self.mod_mismatch:
            return (f"Out of sync{step}: {self.mod_mismatch}: this is why the game desynced. "
                    f"Match every player's Workshop mods to the host and restart the session.")
        if why == 'manual':
            differ = ('differ and will not come back together' if self.surely_apart() else
                      'differ and are being compared. Some differences put themselves right within half a minute')
            text = (f"Out of sync{step}: the players' games {differ}. {self.by_itself_words()} "
                    f"The game is then saved and restarted for everyone, everyone where they are (X4 closes and comes back by itself).")
            if HISTORY and self.clock() - max(HISTORY) < RECENT_S and saved is not None:
                older = None
                try:
                    from . import savedgames
                    older = savedgames.in_sync_save(self.run_dir.parent, saved['game'])
                except Exception as error:   # noqa: BLE001 - the advice without the save's name
                    self.log(f'rejoin: no older save found: {type(error).__name__}: {error}')
                if older:
                    text += (f" It split again soon after the last restart: if it splits again, stop and Continue "
                             f"'{older['label']}' (step {older['tick']}), the newest save from before the split.")
            return text
        head = f"Out of sync{step}: the players' games differ and stay apart. No restart ({self.why_words(why)})."
        if why in ('recent', 'often'):
            older = None
            if saved is not None:
                try:
                    from . import savedgames
                    older = savedgames.in_sync_save(self.run_dir.parent, saved['game'])
                except Exception as error:   # noqa: BLE001 - the advice without the save's name
                    self.log(f'rejoin: no older save found: {type(error).__name__}: {error}')
            what = (f"Continue '{older['label']}' (step {older['tick']}), the newest save from before the split"
                    if older else 'Continue a save from before the first split')
            return f'{head} Stop the game and host it again: {what}. Its desync save would split again.'
        name = saved['save'].name.split('.')[0] if saved is not None else 'its desync save'
        return f'{head} Press Resync, or stop the game and host it again with Continue from {name}.'

    def surely_apart(self, now=None):
        """The split told as apart will not put itself right: the world itself was unlike at a census step, it keeps parting, or it has
        stayed for SURE_S. Once said of a split it stays said."""
        split = self.apart
        if split is None:
            return False
        now = self.clock() if now is None else now
        if (split.get('why') in ('census', 'often') or self.unlike_for(now) >= SURE_S
                or sum(now - at < BACK_WITHIN_S for at in self.backs) >= BACK_MAX):
            self.sure = split
        return self.sure is split

    def advise(self, phase, why):
        if why == 'manual':
            self.verdict = self.heal_verdict()
            if self.verdict in ('checking', 'healed'):
                phase = self.verdict   # not 'flagged': the page offers no Resync for it (native_gate_lobby.lua)
        text = self.advice(why)
        self.told_split, self.told_sure = self.healed_split, self.surely_apart()
        self.log(f'rejoin: told the page: {inplace_words(text, self.inplace)}')   # (as show says it: X4 may stay open)
        soon = phase == 'flagged' and why == 'manual' and self.by_itself_soon()
        self.show(phase, text, **({'by_itself': int(BY_ITSELF_S / 60)} if soon else {}))   # (the host's X4: native_gate_lobby.lua)

    # ---- the join resync (host) ----
    def join_possible(self):
        """Hot-join resync is available: switch on, joinable non-host slots exist, tell_slot callable (own relay or
        master relay), not a /restart, and not already fallen back for this split. Nor with a friend ready in the waiting room:
        he comes in by the reload of everybody, and by the players who are sent back into the running game he never would."""
        return bool(self.role == 'host' and self.join_on and self.join_slots and callable(self.tell_slot)
                    and not (self.manual and self.room is not None and self.room.waits())
                    and not self.restart_now and not self.restarting and self.join_failed is None)

    def to_send_back(self):
        """The host's press: the slots sent back into the kept game, () when nobody but the host plays (then the full
        resync, at once): those that differ when they are few, else everybody there."""
        here = tuple(k for k in self.join_slots if k not in self.away)
        differ = tuple(k for k in self.diverged_slots if k not in self.away)
        if differ and not self.host_outlier and all(k in here for k in differ):
            active = self.active_slots or (len(here) + 1)
            if active <= 2 or len(differ) * 2 < active:
                return differ
        return here

    def slot_resync_allowed(self, slot, now):
        """Per-slot loop guard for automatic hot-join resync: max SLOT_RESYNC_MAX per SLOT_RESYNC_WINDOW_S + cooldown."""
        hist = [t for t in self.slot_resync_history.get(slot, ()) if now - t < SLOT_RESYNC_WINDOW_S]
        self.slot_resync_history[slot] = hist
        if len(hist) >= SLOT_RESYNC_MAX:
            return False
        if hist and now - max(hist) < SLOT_RESYNC_COOLDOWN_S:
            return False
        return True

    def single_slot_targets(self, now):
        """Confirmed non-host diverged slot(s) eligible for automatic instant hot-join resync, or () if ineligible.
        Ineligible on: unconfirmed/healed 1-tick blips, host minority outlier (3+ players), all-player split,
        per-slot loop guard tripped, or hotjoin_auto_on disabled."""
        if not self.hotjoin_auto_on or not self.join_possible() or self.off:
            return ()
        if self.desync is None or self.heal_verdict(now) != 'apart':
            return ()
        if self.host_outlier:
            return ()
        differ = tuple(k for k in self.diverged_slots if k not in self.away)
        targets = tuple(k for k in differ if k in self.join_slots)
        if not targets or len(targets) != len(differ) or any(k in self.not_back for k in targets):
            return ()
        active = self.active_slots or (len(self.join_slots) + 1)
        if active >= 3 and len(targets) * 2 >= active:
            return ()   # half or more diverged (everyone split or no clear in-sync majority): fall back to full resync
        if not all(self.slot_resync_allowed(k, now) for k in targets):
            return ()
        return targets

    def slot_label(self, slot):
        return self.player_names.get(int(slot)) or f'Player {int(slot)}'

    def join_start(self, now, slots=None, auto=False):
        targets = tuple(sorted(int(k) for k in (self.join_slots if slots is None else slots)))
        if not targets:
            return
        word = kept_word(self.where() if callable(self.where) else where_word())
        # the press's own save (X4 makes it at the press, rejoin.lua start) is newer than this: a full resync after a
        # failed join takes it (J1 13 Dec: taken only after the fallback, it counted as an older save and no new one came)
        if self.before is None:
            self.before = self.press_mark   # the newest desync save at the request (own_floor: the press's row first)
        self.join_target_slots = targets
        self.not_back, self.not_back_news = (), ''
        self.auto_joining = bool(auto)
        self.joins = {k: 'told' for k in targets}
        self.join_moved = None
        self.handover_at = {}
        self.phase, self.since, self.joined_at = 'joining', now, None
        self.mark('join_told')
        for k in targets:
            try:
                ok = bool(self.tell_slot(k, word))
            except Exception as error:   # noqa: BLE001 - a relay that cannot be told: the full resync
                self.log(f'rejoin: join resync: the relay was not told for slot {k}: {type(error).__name__}: {error}')
                ok = False
            if not ok:
                self.join_fall_back(f'the relay was not told for player {k}')
                return
        names = ', '.join(map(str, targets))
        who = ', '.join(self.slot_label(k) for k in targets)
        self.log(f'rejoin: join resync{" (auto)" if auto else ""}: the host keeps playing; '
                 f'player{"s" if len(targets) > 1 else ""} {names} leave{"" if len(targets) > 1 else "s"} '
                 f'and load the host\'s game ({word})')
        extra = {'join': {str(k): 'told' for k in targets}}
        if auto:
            extra['news'] = f'{who} desynced, rejoining automatically...'
        self.show('joining', TEXT['join_resync'].format(players=names), True, **extra)

    def join_progress(self):
        targets = self.join_target_slots or self.join_slots
        self.show(self.phase, TEXT['join_resync'].format(players=', '.join(map(str, targets))), True,
                  join={str(k): v for k, v in sorted(self.joins.items())})

    def join_fall_back(self, why):
        """The join resync did not bring the game back: today's full resync runs now (the press stands). Nobody pressed: the
        others play on (join_ends)."""
        if self.auto_joining:
            self.join_ends(why)
            return
        self.join_failed = why
        now = self.clock()
        if now - (self.press_clock or self.since or now) > SAVE_AGAIN_AFTER_S:
            self.save_again(now)
        self.join_target_slots = ()
        self.mark('join_fallback')
        self.log(f'rejoin: join resync: {why}: the full resync runs now')
        self.show('saving', TEXT['join_fallback'].format(why=why), True)
        self.phase, self.manual, self.since = 'play', True, None

    def join_ends(self, why):
        """A parted player's way back that began by itself did not work: the others play on, for only the host's Resync reloads
        everybody (owner, 9 Dec). The host reads one line; who is out counts as a player who left (relay_line's DROP)."""
        targets, self.join_target_slots, self.auto_joining = self.join_target_slots, (), False
        targets = (tuple(k for k in targets if self.joins.get(k) != 'joined') or tuple(k for k in targets if k in self.diverged_slots)
                   or targets)
        out = [k for k in targets if k in self.away]
        self.phase, self.manual, self.since, self.joins, self.handover_at = 'play', False, None, {}, {}
        self.before = None   # a later press waits for its own save
        for k in out:
            self.dropped_slots.add(k)
            self.may_come_back(k)
        if len(out) == len(targets):   # those who play are in step
            self.in_step()
        self.sent_back = self.not_back = targets
        if self.server is not None:   # nobody sits there to press Resync (failedjoin.py)
            self.send_out([k for k in targets if k not in out])
        self.not_back_news = TEXT['not_back'].format(who=' and '.join(self.slot_label(k) for k in targets))
        self.mark('join_ended')
        self.log(f'rejoin: join resync (auto): {why}: the others play on, nobody is reloaded; the host can press Resync')
        self.show('flagged', self.not_back_news)

    def send_out(self, slots):
        """A server: these players' games still part from the others', and the way back into the running game did not help: their
        X4s leave it, and their launchers look the code up again, which leads to the waiting room."""
        word = marked_word(self.where() if callable(self.where) else where_word(), OUT_MARK)
        for slot in slots:
            try:
                told = bool(self.tell_slot(slot, word))
            except Exception as error:   # noqa: BLE001 - he plays on beside the others, as before
                told = False
                self.log(f'rejoin: player {slot} was not told to leave: {type(error).__name__}: {error}')
            if told:
                self.failed_joins.append(slot)
                self.log(f'rejoin: player {slot} leaves the running game and comes back by the waiting room')

    def is_back(self, slot):
        """A player whose way back had failed (join_ends) is in the game again after all: the host's page says so."""
        if slot not in self.not_back:
            return
        self.not_back = tuple(k for k in self.not_back if k != slot)
        if not self.not_back and self.phase in ('play', 'off') and not self.manual and set(self.diverged_slots) <= {*self.sent_back}:
            self.phase = 'play'
            self.in_step()
            self.show('back', TEXT['join_back'], news=TEXT['join_back'])

    def in_step(self):
        """Everybody who plays is in step: a new split is judged as the first one was."""
        self.desync = self.verdict = self.open = self.apart = self.split_at = None
        self.diverged_slots, self.host_outlier = (), False

    def join_poll(self, now):
        if self.phase == 'joining':
            failed = [k for k, v in self.joins.items() if v == 'failed']
            if failed:
                self.join_fall_back(f'the join of player {failed[0]} failed')
                return
            if all(v == 'joined' for v in self.joins.values()):
                self.phase, self.joined_at, self.join_splits = 'joincheck', now, self.splits
                self.join_unequal = self.server_unequal
                self.mark('joined')
                self.log(f'rejoin: join resync: every player is back in the host\'s game after {now - self.since:.0f} s '
                         f'(their digests equal the session\'s from the join step on); checking {JOIN_CHECK_S} s')
                self.join_progress()
                return
            moved = max(self.since, getattr(self, 'join_moved', None) or self.since)
            if now - moved > JOIN_WAIT_S or now - self.since > JOIN_WAIT_MAX_S:
                late = [k for k, v in self.joins.items() if v != 'joined']
                self.join_fall_back(f'player {late[0]} was not back within {int(now - self.since)} s (its join '
                                    f'{self.joins[late[0]]} for {int(now - moved)} s)')
            return
        if self.phase == 'joincheck':
            if self.splits > self.join_splits or self.server_unequal > self.join_unequal:
                self.join_fall_back('the game split again after the join')
                return
            failed = [k for k, v in self.joins.items() if v == 'failed']
            if failed:   # the server's relay: refused at its first steps
                self.join_fall_back(f'the join of player {failed[0]} failed')
                return
            if now - self.joined_at >= JOIN_CHECK_S:
                self.join_count += 1
                self.mark('join_done')
                self.log(f'rejoin: join resync: back in sync ({self.join_count}); the host\'s game was kept')
                self.show('back', TEXT['join_back'], news=TEXT['join_back'])
                self.tell_clients('play')
                # a new press, a new split: as from the start (the join path again)
                self.phase, self.manual, self.since = 'play', False, None
                self.join_failed, self.joins, self.join_target_slots, self.auto_joining = None, {}, (), False
                self.in_step()

    def give_up(self, why):
        self.phase = 'failed'
        self.why = why
        self.unlike_at = self.unlike_at and self.clock()   # not tried again at once
        self.told('0')
        resync_close()
        # (a press made in sync: the game goes on in sync, there is no desync save; soak 17 Dec said 'out of sync' there)
        goes_on = 'in sync, as it was' if self.desync is None else 'out of sync, the desync save is kept'
        self.log(f'rejoin: no restart ({self.why_words(why)}): the game goes on {goes_on}')
        self.advise('failed', why)
        self.advised = desync_save(self.run_dir) is not None

    def look_for(self):
        """Seconds the continued game is looked for."""
        return LOOK_GONE_S if self.look_text in BESIDE else LOOK_APART_S if self.look_text in ('look_apart', 'look_out') else LOOK_S

    def lost(self, text='look'):
        """The game is gone for this PC (text: why): the one its host continues is looked for (look_again)."""
        if self.lost_at is None:
            self.lost_at, self.look_at, self.look_text = self.clock(), self.clock(), text
            why = {'look_on': 'the game ended for this PC, which had joined it late',
                   'look_apart': "the relay ended this PC's join: its game did not match the others'",
                   'look_out': "this PC's X4 ended its join before it was finished",
                   'look_gone': 'this PC fell out of the running game',
                   'look_left': 'the host left the game'}.get(
                       text, 'the game ended while this PC was still loading it')
            self.log(f'rejoin: {why}: if the host continues it within {self.look_for()} s, this PC joins it by itself')
            self.tell_ended(text)

    def ask_gone(self, now):
        """X4 still loads the running game, or catches up with it: its gate would hear of the game's end minutes later (25 Dec:
        five; 27 Dec, a server cut off while its player caught up: six)."""
        if self.gone is None or self.look is None or now < self.gone_at:
            return
        self.gone_at = now + GONE_EVERY_S
        if self.stopped is not None or (self.handed_at is not None if self.late else len(self.steps_seen) > 1):
            self.gone = None   # it plays, or its own rows have said it
        elif self.gone():
            self.gone = None
            self.lost()

    def tell_ended(self, key):
        """A joiner's ended page says TEXT[key] in place of its own words (the probe's X4LAN_RESTART_UI.watch), or beside them
        (BESIDE: the state's `wait`); None: its own again."""
        if self.share is None:
            return
        try:
            text = TEXT[key].format(minutes=self.look_for() // 60) if key else ''
            self.share({'phase': 'play', 'wait': text} if self.look_text in BESIDE else
                       {'phase': 'restarting', 'text': text} if key else {'phase': 'play'})
        except Exception as error:   # noqa: BLE001 - the page's line is never worth the session
            self.log(f'rejoin: the ended page was not told: {type(error).__name__}: {error}')

    def look_again(self, now):
        """The game is gone and this PC had not begun to play it (LOST_LINE): does its code name the continued one? Asked in a
        thread, for a server that answers late must not hold this loop."""
        if self.found:
            self.log(f'rejoin: the host continued the game: this PC joins it ({now - self.lost_at:.0f} s after its end)')
            self.lost_at, self.ended = None, True
            self.mark('ended')
        elif self.looking is not None and self.looking.is_alive():
            return
        elif now - self.lost_at > self.look_for():
            self.lost_at = None
            self.log(f'rejoin: no continued game in {self.look_for()} s')
            self.tell_ended(f'{self.look_text}_over')
        elif now >= self.look_at:
            self.look_at = now + (LOOK_EVERY_S if now - self.lost_at < LOOK_S else LOOK_LATER_S)
            self.ask_look()

    def ask_look(self):
        def ask():
            try:
                if self.look():
                    self.found.append(True)
            except Exception as error:   # noqa: BLE001 - the next look asks again
                self.log(f'rejoin: the server was not asked for the continued game: {type(error).__name__}: {error}')
        self.looking = threading.Thread(target=ask, name='rejoin-look', daemon=True)
        self.looking.start()

    def ask_standing(self, now):
        """The game stands for this PC, and nothing says why. A host whose PC was cut off and who goes on with the game leaves
        the old one behind, where the relay waits minutes for him (27 Dec, a test game: six): the code then names the new one."""
        step, at = self.stood
        if at is None or now - at < STANDS_S or self.stopped is not None:
            self.found.clear()   # it goes on, or its own rows say what is
        elif self.found:
            self.log(f'rejoin: the game stands at step {step} for {now - at:.0f} s and its host has continued it: this PC joins it')
            self.ended = True
            self.mark('ended')
        elif (self.looking is None or not self.looking.is_alive()) and now >= (self.look_at or 0):
            self.look_at = now + LOOK_LATER_S
            self.ask_look()

    def poll(self, keeper=None):
        now = self.clock()
        if self.role == 'join':
            if self.phase == 'play' and not self.ended:
                self.ask_gone(now)
            if self.lost_at is not None and self.phase == 'play' and not self.ended:
                self.look_again(now)
            elif self.look is not None and self.phase == 'play' and not self.ended:
                self.ask_standing(now)
            if self.phase == 'play' and self.seen_word == '1' and not self.ended and self.word_at is not None:
                # the host's save under way: its seconds on this page (the chat's 'A resync is under way already' says them)
                secs = int(now - self.word_at)
                if secs - (self.word_said or 0) >= WORD_TELL_S:
                    self.word_said = secs
                    self.show('saving', f"{TEXT['saving']} (the host's game saves: {secs} s so far)", True)
            if self.ended and self.phase == 'play':
                self.phase, self.since = 'ending', now
                self.log('rejoin: the session ended for the restart after the desync: '
                         + ('X4 stays open: this PC joins the continued game by itself' if self.inplace else
                            'X4 closes, then this PC joins the continued game by itself'))
                self.show('restarting', self.text('ending'), True)
            if self.phase == 'ending':
                pending = bool(keeper is not None and (keeper.milestone_pending or keeper.zipping()))
                if not pending or now - self.since > JOIN_SAVE_WAIT_S:
                    perflog.record('resync', 'end_session_ms', max(0.0, (now - self.since) * 1000.0),
                                   role='join', inplace=bool(self.inplace))
                    self.phase = 'over'
            return
        if self.share is not None and self.phase == 'play' and (self.shared_at is None or now - self.shared_at >= 10):
            saves = self.saves()   # every client's page names the save a /restart would take, the chat the list
            if self.shared is None or self.shared[1:] != (saves[0]['tick'] if saves else None, len(saves)) \
                    or now - self.shared_at >= 60:
                self.tell_clients('play')
            else:
                self.shared_at = now
        if self.phase == 'restart' and self.waiting is not None:   # pressed before the save made at the stop was here
            if (not self.saves() and now - self.since < STOP_SAVE_WAIT_S
                    and any(item.get('local') for item in getattr(keeper, 'milestone_pending', ()))):
                return
            self.phase, self.waiting = self.waiting, None
            self.restart(waited=True)
        if self.phase == 'restart':
            if self.stopped is None and now - self.since < RESTART_TELL_S:
                return   # every client's notice first
            if self.stopped is not None and getattr(self, 'restart_back', None) is None and keeper is not None:
                local_pending = any(item.get('local') for item in getattr(keeper, 'milestone_pending', ()))
                if local_pending and now - self.since < STOP_SAVE_WAIT_S:
                    if self.stop_save_said is not self.saved:   # once a restart
                        self.stop_save_said = self.saved
                        self.log(f'rejoin: X4 still writes the save made at the stop: waited for, {STOP_SAVE_WAIT_S} s at most')
                    return   # wait for the host's fresh stop/restart local save to finish settling
                fresh_saves = self.saves()
                # (newest first; not by the step: every round counts from 0, the save it began with may have a higher one)
                if fresh_saves and (self.saved is None or fresh_saves[0]['sidecar'] != self.saved['sidecar']):
                    self.saved = fresh_saves[0]
                    self.log(f"rejoin: fresh stop save {self.saved['save'].name} (tick {self.saved['tick']}) ready: "
                             'using it for restart instead of older autosave')
                elif local_pending:
                    self.log(f'rejoin: the save made at the stop is not finished after {STOP_SAVE_WAIT_S} s: an older one is '
                             'taken')
            word = self.where() if callable(self.where) else where_word()
            if not self.told(word) and self.stopped is None:
                self.restarting, self.restart_failed, self.saved = False, True, None
                self.give_up('relay')
                return
            save_elapsed_ms = max(0.0, (now - self.since) * 1000.0)
            perflog.record('resync', 'save_ms', save_elapsed_ms,
                           retries=self.save_retries, fallback=bool(self.fallback), manual=bool(self.manual))
            self.phase, self.since = 'ending', now
            self.mark('told_end')
            self.log(f"rejoin: restart from {self.saved['save'].name} (save {self.saved['id']}, tick {self.saved['tick']}): "
                     + ('the session had ended: this PC continues it now' if self.stopped else
                        'every client ends its session now, then this PC continues it'))
            if callable(self.on_saved):   # the continued game prepared beside the leave (same as resync saving)
                try:
                    self.on_saved(self.saved)
                except Exception as error:   # noqa: BLE001 - the continue prepares it itself then
                    self.log(f'rejoin: the continued game was not prepared ahead: {type(error).__name__}: {error}')
        if self.phase in ('joining', 'joincheck'):
            self.join_poll(now)
            return
        if self.server is None and self.by_itself_due(now):   # (at a server its own keeper does it: serverkeep.py)
            UNASKED.append(now)
            self.log(f'rejoin: out of sync for {int(BY_ITSELF_S / 60)} minutes: the Resync starts by itself ({len(UNASKED)} of '
                     f'{BY_ITSELF_MAX} within {int(BY_ITSELF_WITHIN_S / 60)} minutes)')
            self.request(True, asked=False)
            self.save_again(now)   # nobody pressed the button in X4 that asks for the save: X4 is asked here
        if self.phase == 'play' and self.manual and self.join_possible() and not self.off:
            targets = self.to_send_back()
            if targets:
                self.join_start(now, slots=targets, auto=False)
                return
            coming = [k for k in self.came_now() if k in self.away]
            gone = [k for k in coming if k in self.dropped_slots and self.came[k] is not None]   # not on its way in again
            self.join_failed = (f'player {", ".join(map(str, gone))} is gone and is waited for, in case they come back' if gone else
                                f'player {", ".join(map(str, coming))} came in late, does not play yet and comes along'
                                if coming else 'nobody plays the slots that can be joined')
            self.log(f'rejoin: join resync: {self.join_failed} ({", ".join(map(str, self.join_slots))}): the full resync '
                     'runs at once')
        # Automatic instant single/minority non-host hot-join resync once a split is confirmed 'apart'
        if self.phase in ('play', 'off') and not self.manual and self.desync is not None and not self.off:
            targets = self.single_slot_targets(now)
            if targets:
                for k in targets:
                    self.slot_resync_history.setdefault(k, []).append(now)
                self.join_start(now, slots=targets, auto=True)
                return
        if self.phase == 'play' and (self.desync is not None or self.manual):
            ok, why = (False, self.off) if self.off else allowed(now, self.session_start, manual=self.manual)
            if not ok:
                self.phase, self.why = 'off', why
                then = (f'out of sync for {int(BY_ITSELF_S / 60)} minutes it resyncs by itself' if why == 'manual' and self.by_itself_soon()
                        else f'no automatic restart ({WHY[why]})')
                self.log(f'rejoin: a step differed at {self.desync}: the split rule judges it, the host can press Resync; {then}')
                self.advise('flagged', why)
                self.advised = desync_save(self.run_dir) is not None
                return
            if not self.told('1'):
                self.phase, self.why = 'off', 'relay' if self.tell is not None else 'master'
                self.log(f'rejoin: out of sync: no restart ({WHY[self.why]})')
                self.advise('flagged', self.why)
                self.advised = desync_save(self.run_dir) is not None
                return
            self.phase, self.since, self.cancel = 'saving', now, False
            if self.before is None:
                if self.manual:   # the press's mark is the request's (own_floor), never this later visit's
                    self.before = self.press_mark
                else:
                    newest = desync_save(self.run_dir)
                    self.before = newest['tick'] if newest is not None else -1
            self.mark('saving')
            ref_t = self.times.get('desync') if 'desync' in self.times else self.times.get('pressed')
            if ref_t is not None:
                perflog.record('resync', 'desync_to_save', max(0.0, (now - ref_t) * 1000.0), manual=bool(self.manual))
            self.log(f'rejoin: out of sync at step {self.desync}: the game is saved and restarted for everyone' if self.desync is not None
                     else 'rejoin: in sync, the host asked a resync: the game is saved and restarted for everyone')
            self.show('saving', TEXT['saving_restart' if self.restart_now else 'saving'], True)
        if self.phase == 'off' and self.why == 'manual' and self.desync is not None and \
                (self.heal_verdict(now) != self.verdict or self.healed_split is not getattr(self, 'told_split', None)
                 or self.surely_apart(now) != self.told_sure):
            self.advise('flagged', 'manual')   # the split matched again, a new one is checked, it is apart now, or for good
        if self.phase in ('off', 'failed', 'cancelled') and not self.advised and desync_save(self.run_dir) is not None:
            self.advised = True   # the desync save came after the line: the line again, with the saves named
            self.advise({'off': 'flagged'}.get(self.phase, self.phase), self.why)
        if self.phase == 'saving':
            if self.cancel:
                self.phase = 'cancelled'
                self.unlike_at = self.unlike_at and now   # its time begins anew
                self.told('0')
                resync_close()
                self.why = 'cancel'
                self.advise('cancelled', 'cancel')
                self.advised = desync_save(self.run_dir) is not None
                return
            self.saved = desync_save(self.run_dir)
            floor = self.own_floor(now)
            if self.saved is not None and (floor is None or self.saved['tick'] <= floor):
                self.saved = None   # the split's save (or an older press's): the press waits for its own
            if self.again_at is not None and (self.saved is not None or self.again_over(now, floor)):
                self.again_at = None
                if self.saved is None:   # (the press's own, collected long ago)
                    floor, self.saved = self.own_floor(now), desync_save(self.run_dir)
                    if self.saved is not None and (floor is None or self.saved['tick'] <= floor):
                        self.saved = None
            if self.saved is None and self.fallback is None:
                trouble = self.save_trouble(now, floor)
                if trouble:
                    self.give_up(trouble)
                    return
            shares = self.put_off == 'sectors'   # that ends by itself, and an earlier save costs play: none is taken or offered
            if self.saved is None and self.fallback is None and not self.manual and not shares and \
                    now - max(self.since, self.save_from(now)) > SAVE_FALLBACK_S:
                self.fallback = fallback_save(self.run_dir) or False
                if self.fallback:
                    self.mark('fallback')
                    self.log(f"rejoin: no desync save after {SAVE_FALLBACK_S} s (X4 refused it): the restart continues the "
                             f"newest earlier save {self.fallback['save'].name} (tick {self.fallback['tick']}) instead")
                    self.show('saving', TEXT['fallback'].format(label=self.fallback['label'], tick=self.fallback['tick']), True)
            if self.saved is None and self.manual and self.offer is None and floor is not None and not shares and \
                    now - max(self.since, self.agreed_at or 0) > SAVE_FALLBACK_S:
                # after the host's press no earlier save is taken by itself: it is offered to the host (never the press's
                # own save: every desync save after the floor is the press's)
                self.offer = fallback_save(self.run_dir, upto=floor) or False
                if self.offer:
                    why = (f'X4 refused it: {self.refusal}' if self.refusal else
                           'X4 has not finished it')
                    self.log(f"rejoin: no desync save after {SAVE_FALLBACK_S} s ({why}): the host may restart from "
                             f"the earlier save {self.offer['save'].name} (tick {self.offer['tick']}) instead")
                    words = {'label': self.offer['label'], 'tick': self.offer['tick']}
                    text, news = TEXT['offer'].format(why=self.refusal or 'its save is not done', **words), \
                        TEXT['offer_news'].format(**words)
                    if self.put_off is not None:
                        why, when = save_put_off(self.put_off)
                        text, news = (TEXT[k].format(why=why, when=when, **words) for k in ('offer_put_off', 'offer_news_put_off'))
                    self.show('saving', text, True, offer=dict(words), news=news)
            if self.saved is None and self.fallback:
                self.saved = self.fallback
            if self.saved is None:
                if now - max(self.since, self.save_from(now), self.refused_at or 0) > SAVE_WAIT_S:
                    self.give_up('save')
                return
            word = self.where() if callable(self.where) else where_word()
            if not self.told(word):
                self.give_up('relay')
                return
            save_elapsed_ms = max(0.0, (now - self.since) * 1000.0)
            perflog.record('resync', 'save_ms', save_elapsed_ms,
                           retries=self.save_retries, fallback=bool(self.fallback), manual=bool(self.manual))
            self.phase, self.since = 'ending', now
            self.mark('told_end')
            self.log(f"rejoin: saved as {self.saved['save'].name} (save {self.saved['id']}, tick {self.saved['tick']}): "
                     f'every client ends its session now, then this PC continues it')
            self.show('restarting', self.text('ending'), True)
            if callable(self.on_saved):   # the continued game prepared beside the leave (fastsync-1, 13 Dec)
                try:
                    self.on_saved(self.saved)
                except Exception as error:   # noqa: BLE001 - the continue prepares it itself then
                    self.log(f'rejoin: the continued game was not prepared ahead: {type(error).__name__}: {error}')
        if self.phase == 'ending':
            # a session that had ended already (a stop): no client ends for the word, its relay may be gone
            gone = self.stopped is not None and self.restarting and now - self.since >= RESTART_TELL_S
            if self.echo and not (self.ended or gone or self.stopped is not None):
                # the master's relay of a drop-in game: the word reaches every client through it, this PC's too; a
                # master before 11 Dec drops it: nobody ends, so this PC does not end alone either (the others would
                # be left in a game without their host)
                if now - self.since <= ECHO_S:
                    return
                self.log(f"rejoin: the server's relay did not pass the end word on within {ECHO_S} s (a game with drop-in "
                         f"slots on a server before 11 Dec): nothing is restarted")
                self.restarting, self.saved = False, None
                self.give_up('server')
                return
            client_done = self.ended or gone or now - self.since > 20
            relay_done = self.relay_over or not self.own_relay or gone or now - self.since > END_WAIT_S
            if client_done and relay_done:
                perflog.record('resync', 'end_session_ms', max(0.0, (now - self.since) * 1000.0),
                               role='host', inplace=bool(self.inplace))
                self.phase = 'over'
                HISTORY.append(now)

    def over(self):
        return self.phase == 'over'

    def busy(self):
        """A restart or resync told to end the session (its notice, its end): the session is held until over() (both
        phases end by themselves within seconds once the session has ended)."""
        return self.phase in ('restart', 'ending')

    def result(self):
        """What the next round needs (next_round) and the report's parts."""
        start = self.times.get('desync') or self.times.get('saving') or self.times.get('restart')
        parts = {k: round(v - start, 1) for k, v in sorted(self.times.items(), key=lambda kv: kv[1])} if start else {}
        out = {'role': self.role, 'desync': self.desync, 'manual': self.manual, 'restart': self.restarting, 'parts_s': parts,
               'restarts': len(HISTORY), 'ended_at': self.clock()}
        if self.streamline:
            out['streamline'] = True
        if self.saved is not None:
            saved = self.saved
            if saved.get('sidecar'):
                from . import savedgames
                fresh = savedgames.entry(saved['sidecar'])
                if fresh is not None:
                    saved = fresh
            out.update(save_id=saved['id'], save=str(saved['save']), tick=saved['tick'], save_players=int(saved.get('players') or 0))
        if self.seen_where is not None:
            out['where'] = self.seen_where
        if self.join_count or self.join_failed:
            out['join_resync'] = {'back': self.join_count, 'fallback': self.join_failed}
        came = self.came_now()
        if came:
            out['came'] = came
        if self.dropped_slots - set(came):
            out['dropped'] = sorted(self.dropped_slots - set(came))
        return out


# ---- the next round (netlobby.run) ----
def next_round(result, info):
    """The first request of the lobby round after a restart, or None: the host continues its desync save, a joiner joins
    again. result: the round's (its 'rejoin' from Watch.result); info: the job's session_info['rejoin']."""
    r = (result or {}).get('rejoin') if isinstance(result, dict) else None
    if not isinstance(r, dict) or not isinstance(info, dict):
        return None
    if r.get('role') == 'host':
        if not r.get('save_id'):
            return None
        from . import netplay
        name = netplay.clean_name(info.get('name') or '')
        slot = int(info.get('slot') or 1)
        # A game with drop-in slots continues in its own shape (10 Dec): its slot count and its open slots. A slot nobody
        # joined is no player of the save (savedgames: left out) and is open again; one a player dropped into is an
        # ordinary slot of the save, its player a returning one (nethost.continue_plan opens new players' slots only).
        opened = [int(k) for k in info.get('open') or () if str(k).isdigit()]
        if server_opens(info):
            return f"CONTINUE|{1 if info.get('public') else 0}|{r['save_id']}|{name}|slot={slot}{server_shape(r, info)}"
        came = set(r.get('came') or ())
        free = [k for k in opened if k not in came]   # one whose player still loaded is no free one: it
        #   starts with the others. Only while no other slot is open: a game with an open one waits for its players for good
        shape = f"|players={int(info['players'])}" + (f"|open={','.join(map(str, sorted(opened)))}" if free else '') \
            if opened and int(info.get('players') or 0) > 1 else ''
        new = {k: one for k, one in new_friends(r).items() if k > int(r['save_players'])}
        if new:   # the safe way to join: the save's players and those from the waiting room (no place of such a game is open)
            starts = ','.join(f"{k}:{one['start']}" for k, one in new.items() if one.get('start') and not one.get('card'))
            shape = f'|players={max(new)}' + (f'|starts={starts}' if starts else '')
        return f"CONTINUE|{1 if info.get('public') else 0}|{r['save_id']}|{name}|slot={slot}{shape}"
    where = r.get('where') or {}
    return join_text(info, where)


def server_opens(info):
    """x4ls server whose friends come into the running game (the fast way): its later rounds park nobody, a place whose player
    does not come back stays open. With the common reload (joinchoice.SAFE) no place of a running game is open, and a server's
    next round is any other host's (28 Dec, srv-179-kill: it opened them all the same and could not start)."""
    from . import joinchoice
    return bool((info or {}).get('server')) and info.get('join_way') != joinchoice.SAFE


def server_waits(r, info):
    """x4ls server: the places its next round waits for. Behind a round with players (a Resync, a reload for the waiting
    room) those who played, those who came in while it ran and the room's friends load together (28 Dec: with every place
    open the third player's reload would have sent the second back through the running game, and the third to the room
    again). Behind a crash or a stop nobody is known (serverkeep.options: every place is open) and it waits for nobody."""
    def slots(name, of):
        return {int(k) for k in of.get(name) or () if str(k).isdigit()}
    played = set(range(1, int(info.get('players') or 0) + 1)) - slots('open', info) - slots('parked', info)
    friends = {*friends_back(r), *new_friends(r)}
    return ((played | slots('came', r)) - slots('dropped', r) | friends) - {int(info.get('slot') or 1)}


def server_shape(r, info):
    """next_round's shape for x4ls server: every place but those it waits for stays open."""
    waits, new = server_waits(r, info), {k: one for k, one in new_friends(r).items() if k > int(r['save_players'])}
    players = max(int(info.get('players') or 0), *waits, 1)
    if players < 2:
        return ''
    free = [k for k in range(2, players + 1) if k not in waits]
    starts = ','.join(f"{k}:{one['start']}" for k, one in new.items() if one.get('start') and not one.get('card'))
    return f'|players={players}' + (f'|starts={starts}' if starts else '') + (f"|open={','.join(map(str, free))}" if free else '')


def played_since(r, info, waiting=()):
    """The players of the ended round whom the save it goes on from does not know (the host's X4 fell, or could not save, before
    there was a newer one), as the waiting room's friends are told (new_friends): they load with the next round once more, with
    the start they brought (info's 'brought', nethost.brought_of). One who had left it is not among them, nor one who is back
    in the waiting room. A game with open places keeps those by itself (next_round)."""
    from . import savedgames
    had, brought = int(r.get('save_players') or 0), info.get('brought') or {}
    if not had or info.get('open'):
        return []
    out, gone = [], {int(k) for k in (*(r.get('dropped') or ()), *(info.get('parked') or ()))}
    for k, name in sorted((int(k), str(name or '')) for k, name in (info.get('seated') or {}).items()):
        one, key = brought.get(str(k)) or {}, savedgames.name_key(name) or slot_key(k)
        inside = k <= had   # a place of the save's nobody had sat in when he took it: in the save he came with, nothing is on it
        if k in gone or inside and one.get('save') != r.get('save_id', '') or any(key == other.get('key') for other in waiting):
            continue
        out.append({'slot': k, 'name': name, 'key': key, 'known': 0, 'ready': True, 'start': one.get('start') or '',
                    'card': one.get('card'), **({'place': k} if inside else {})})
    return out


def new_friends(r):
    """{place: friend} of the waiting room's friends (waitroom.WaitRoom.friends) who are new to the save, in the order they
    came: first the save's places nobody ever sat in ('never'), then those behind its players, without a gap. A friend who
    had a place in the save is not among them. 'place': where he stays (played_since)."""
    had = int(r.get('save_players') or 0)
    new = [one for one in r.get('friends') or () if isinstance(one, dict) and not (one.get('known') and int(one['known']) <= had)]
    kept = {int(one['place']): one for one in new if one.get('place')}
    never = sorted(int(k) for k in r.get('never') or () if int(k) <= had)
    free = [k for k in [*never, *range(had + 1, 9)] if k not in kept]
    return {**kept, **dict(zip(free, [one for one in new if not one.get('place')]))} if had else {}


def friend_rows(new):
    """new_friends for the next round's launcher job (nethost.friend_keys, friend_starts)."""
    return {str(k): {'key': str(one.get('key') or ''), 'name': str(one.get('name') or ''), 'start': str(one.get('start') or ''),
                     'card': one.get('card') if isinstance(one.get('card'), dict) else None} for k, one in new.items()}


def friends_back(r):
    """The places of the waiting room's friends who had one in the save."""
    had = int(r.get('save_players') or 0)
    return sorted(int(one['known']) for one in r.get('friends') or () if isinstance(one, dict) and one.get('known') and int(one['known']) <= had)


def back_keys(r):
    """{place: name key} of those friends (nethost.HostJob.friends_at_home)."""
    had = int(r.get('save_players') or 0)
    return {str(int(one['known'])): str(one['key']) for one in r.get('friends') or ()
            if isinstance(one, dict) and one.get('key') and 0 < int(one.get('known') or 0) <= had}


def next_info(result, info, log=print):
    """The session_info['rejoin'] for the next round (netlobby.next_round_options).
    - Host: any slot dropped by the relay during the ended round is merged into 'parked' so the resync lobby
      auto-starts once every player still playing is back and ready, instead of waiting for dropped slots. A slot whose
      player came into the running game (Watch.came) is not parked, whatever it was at the start: that player is waited for.
    - Joiner: after a join resync (the where word kept: kept_word) the host's game runs on: the same game id and
      session save are joined again, so the 'never the game or session of the round before' guards (netjoin look_up,
      master_join) are left out, and its own slot is asked back (kept_slot)."""
    r = (result or {}).get('rejoin') if isinstance(result, dict) else None
    if not isinstance(info, dict):
        return info
    if isinstance(r, dict) and r.get('role') == 'host' and server_opens(info):   # nobody's ship is parked: the place is open
        info, waits = {k: v for k, v in info.items() if k not in ('came', 'parked', 'friends', 'back')}, sorted(server_waits(r, info))
        if waits:
            info['came'] = waits
            log(f"rejoin: the server waits for player(s) {', '.join(map(str, waits))}, who load with it")
        if r.get('friends') and r.get('save_players'):
            info['friends'] = friend_rows(new_friends(r))
        return info
    if isinstance(r, dict) and r.get('role') == 'host':
        host_slot = int(info.get('slot') or 0)
        dropped = [int(k) for k in r.get('dropped') or () if str(k).isdigit() and int(k) != host_slot]
        if dropped:
            parked = sorted({int(k) for k in info.get('parked') or () if str(k).isdigit()} | set(dropped))
            info = dict(info, parked=parked)
            log(f"rejoin: slot(s) {', '.join(map(str, dropped))} left the ended round: parked for the resync auto-start")
        came = [int(k) for k in r.get('came') or () if str(k).isdigit() and int(k) != host_slot]
        info = {k: v for k, v in info.items() if k != 'came'}   # the round before's
        if came:
            info.update(came=came, parked=[k for k in info.get('parked') or () if int(k) not in came])
            log(f"rejoin: player(s) {', '.join(map(str, came))} came into the ended round while it ran, or lost their line: waited for as the others")
        info.pop('friends', None)
        info.pop('back', None)
        if r.get('friends') and r.get('save_players'):   # the waiting room: those friends load with everybody
            new, back = new_friends(r), friends_back(r)
            load = {*back, *(k for k in new if k <= int(r['save_players']))}   # places the ended round played without
            info.update(friends=friend_rows(new), back=back_keys(r),
                        came=sorted({*(info.get('came') or ()), *load}), parked=[k for k in info.get('parked') or () if int(k) not in {*load, *new}])
            log('rejoin: out of the waiting room come ' + ' and '.join(
                ([f"the new player(s) {', '.join(map(str, new))}"] if new else [])
                + ([f"player(s) {', '.join(map(str, back))}, back in their own places"] if back else [])))
        return info
    where = (r or {}).get('where') if isinstance(r, dict) else None
    if not isinstance(where, dict) or not where.get('kept'):
        return info
    kept_gid = str(info.get('game_id') or '')
    info = dict(info, game_id='', save_sha256='', save_listed_sha256='', kept=True,
                kept_slot=int(info.get('slot') or 0), kept_game_id=kept_gid)
    log(f"rejoin: join resync: the host's game was kept: this PC joins it again as player {info['kept_slot']} while it runs")
    return info


def join_text(info, where):
    """The JOINCODE text a joiner joins the continued game with: a LAN game's invite (the host keeps its token), a
    master game's host address in direct mode (its lobby answers with the game's code), else the code."""
    from . import lobby
    mode = info.get('mode')
    port = int(where.get('port') or info.get('tcp_port') or 0)
    addresses = [a for a in [info.get('address'), *(where.get('addresses') or ())] if a]
    addresses = list(dict.fromkeys(addresses))
    if mode == 'lan' and info.get('token') and addresses and port:
        return 'JOINCODE|' + lobby.invite(addresses[0], port, info['token'])
    code = where.get('code') or info.get('code') or ''
    if mode == 'direct' and addresses and port:
        return 'JOINCODE|' + ','.join(f'{a}:{port}' for a in addresses[:4])
    if code:
        return 'JOINCODE|' + code
    if addresses and port:
        return 'JOINCODE|' + ','.join(f'{a}:{port}' for a in addresses[:4])
    return None


# ---- x4ls play: the resync of a game whose every player is on this PC (a test or a hand-test launch) ----
# 10 Dec, the owner after a hand-test desync: "i don't see a resync button". Such a game has no lobby launcher behind it:
# the host's request (the chat's /resync: the probe's X4LAN_RESYNC_UI, a '[X4LAN] LOBBY REQUEST RESYNC' row in its X4 log)
# reached nobody. x4ls play now plays the host's launcher itself (play_watch): the same Watch, its word to its own relay
# through the control file, its session's end; then x4ls play continues the save (milestone.prepare) and plays the
# continued game with the same settings (play_round). X4 closes and comes back, as in the installed app (the no-restart
# design is another piece of work). The probe names /resync in its notice when the config says so
# (native_gate_play_resync, written by session.run for such a game).
# RESYNC|restart: the host's bare /restart in a running game (the resync's steps, told as a restart); RESTART|back=N: the
# host's /restart -N (fields added to the rows of 0.26.4: RESYNC and RESTART alone keep their meaning)
PLAY_REQUEST = re.compile(r'\[X4LAN\] LOBBY REQUEST (RESYNC(?:\|cancel|\|offer|\|restart)?|RESTART(?:\|back=(\d{1,4}))?)\s*$')
PLAY_STATE = 'restart-state.lua'   # RUN/: the newest save and a restart for every client's probe (native_gate_play_restart)
PLAY_SWITCH = 'X4LS_PLAY_RESYNC'   # '0': x4ls play leaves the host's request alone (the probe then says no resync is offered)


def play_resync_on(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(PLAY_SWITCH, '1')).strip() != '0'


def play_watch(run_dir, control, session_start, log=print, clock=time.time, origin=None, census_stride=None):
    """The host's Watch of an x4ls play game: its relay is this PC's (control: the relay's --control-file); origin: the
    save this round continued (the restart's save while the run has none of its own). Every client reads the newest save
    and a restart from RUN/restart-state.lua (play_state_text)."""
    def tell(word):
        with open(control, 'a', encoding='ascii') as f:
            print(f'resync {word}', file=f)
        log(f"rejoin: told this PC's relay '{word[:1]}'")
        return True
    path = Path(run_dir) / PLAY_STATE

    def share(state):
        tmp = path.with_name(path.name + '.tmp')
        tmp.write_text(play_state_text(state), encoding='utf-8')
        os.replace(tmp, path)
    return Watch('host', run_dir, session_start, log, tell=tell, own_relay=True, clock=clock, census_stride=census_stride,
                 origin=origin_entry(origin, log), share=share, origin_walk=by_restart(origin))


def lua_text(value):
    """A Lua string literal of value (printable ASCII only)."""
    text = ''.join(c if 32 <= ord(c) < 127 else '?' for c in str(value or ''))
    return '"' + text.replace('\\', '\\\\').replace('"', '\\"') + '"'


def play_state_text(state):
    """RUN/restart-state.lua: 'return {phase=..., text=..., save={label, tick, hhmm, at}, saves={{...}, ...}, count=N}'
    (the probe's loadfile; saves: the game's saves newest first, /restart -1 first; count: all of them)."""
    state = state or {}
    save = state.get('save') or None

    def one(e):
        return (f"{{label={lua_text(e.get('label'))},tick={int(e.get('tick') or 0)},"
                f"hhmm={lua_text(e.get('hhmm'))},at={int(e.get('at') or 0)}}}")
    fields = [f"phase={lua_text(state.get('phase') or 'play')}", f"text={lua_text(state.get('text') or '')}"]
    if save:
        fields.append(f"save={one(save)}")
    if isinstance(state.get('saves'), list):
        fields.append('saves={' + ','.join(one(e) for e in state['saves'] if isinstance(e, dict)) + '}')
        fields.append(f"count={int(state.get('count') or 0)}")
    step = state.get('inplace') or None
    if step:   # a change in place (Watch.progress): its step and the numbers the page's bar and countdown use
        parts = [f"step={lua_text(step.get('step'))}"]
        parts += [f'{k}={int(step[k])}' for k in ('since', 'expect', 'load_at', 'tick') if step.get(k) is not None]
        fields.append('inplace={' + ','.join(parts) + '}')
    return 'return {' + ','.join(fields) + '}\n'


# ---- test rigs: the host's restart after a stop (a rig's scripted chat ops do not run once the session stopped) ----
TEST_RESTART = 'X4LS_TEST_RESTART_AFTER_STOP'   # 'T:S': every gate stops at step T, the restart is asked S s later
TEST_RESTART_FORM = re.compile(r'(\d{1,7}):(\d{1,4}(?:\.\d+)?)')


def test_restart_after(text=None):
    """(T, S) of X4LS_TEST_RESTART_AFTER_STOP='T:S', or None without it."""
    text = (os.environ.get(TEST_RESTART, '') if text is None else text).strip()
    if not text:
        return None
    found = TEST_RESTART_FORM.fullmatch(text)
    if not found or int(found.group(1)) < 1:
        raise SystemExit(f"{TEST_RESTART} must be 'step:seconds' (the stop's step >= 1), not {text!r}")
    return int(found.group(1)), float(found.group(2))


class AfterStop:
    """monitor_play's test hook: S s after the first client's session ended (any cause but a resync's: the rig's
    stop at step T may end as 'error', the probe's next assert of that step) or its gate stopped, the host client's request row of a
    restart (LINE: the row the ended page's button and the chat's /restart write into the host's X4 log) goes to the
    client hook, so play_hook takes it as it takes the probe's. Until then a --close-when-over round stays open."""
    LINE = '[X4LAN] LOBBY REQUEST RESTART'

    def __init__(self, seconds, clock=time.time):
        self.seconds, self.clock = seconds, clock
        self.stopped_at = None
        self.fired = False

    @classmethod
    def from_env(cls, log=print, text=None):
        found = test_restart_after(text)
        if not found:
            return None
        log(f'test: {TEST_RESTART}: every gate stops at step {found[0]}; the host asks the restart {found[1]:g} s later')
        return cls(found[1])

    @staticmethod
    def session_over(ended, stopped):
        """monitor_play's ended (client -> SESSION_ENDED cause) and stopped (client -> stop reason or a word): the
        session ended on a client for any cause but a resync's (nr7b1 live: the rig's stop from Lua leaves its step half
        done and the probe's next assert of that step ends it as 'error'), or a gate stopped."""
        return any(c != 'resync' for c in ended.values()) or any(type(r) is int for r in stopped.values())

    def due(self, stopped):
        """True once (the request is to be made now): a stop seen at least S s ago."""
        if self.fired or not stopped:
            return False
        now = self.clock()
        if self.stopped_at is None:
            self.stopped_at = now
        if now - self.stopped_at < self.seconds:
            return False
        self.fired = True
        return True

    def held(self):
        """The round stays open: the request is not made yet."""
        return not self.fired


def play_hook(watch, host=None, then=None):
    """monitor_play's client hook for play_watch: every client's lines to the Watch, the host client's requests (Resync,
    Cancel, the earlier save) to it as the lobby launcher's dispatch does (host None: any client's, all on this PC; the
    probe lets only the host's slot ask); then: the hook before it."""
    def hook(k, line):
        try:
            watch.client_line(k, line)
            if (host is None or k == host) and ('LOBBY REQUEST RESYNC' in line or 'LOBBY REQUEST RESTART' in line):
                found = PLAY_REQUEST.search(line)
                if found and found.group(1).startswith('RESTART'):
                    watch.restart(int(found.group(2)) if found.group(2) else None)
                elif found and found.group(1) == 'RESYNC|offer':
                    watch.take_offer()
                elif found:
                    watch.request(found.group(1) != 'RESYNC|cancel', restart=found.group(1) == 'RESYNC|restart')
        finally:
            if then is not None:
                then(k, line)
    return hook


def play_relay_hook(watch, then=None):
    """monitor_play's relay hook for play_watch: the relay's DESYNC and RESYNC_END rows to the Watch; then: the hook before it."""
    def hook(line):
        try:
            watch.relay_line(line)
        finally:
            if then is not None:
                then(line)
    return hook


def play_continue(result, gate_dll, log=print, prepare=None):
    """The continued game of a resynced x4ls play round (its result's 'rejoin' names the save): a new session folder
    beside the save's run (RUN/resync-t<T>), made by the continue (milestone.prepare). Returns (overlay, snapshot)."""
    r = (result or {}).get('rejoin') if isinstance(result, dict) else None
    if not isinstance(r, dict) or not r.get('save'):
        return None
    from . import milestone
    save = Path(r['save'])
    out = Path(result.get('run_dir') or save.parent) / f"resync-t{r.get('tick')}"
    log(f'resync: continuing {save.name} (step {r.get("tick")}) in {out}')
    made = (prepare or milestone.prepare)(milestone.ContinueOptions(milestone=save, gate_dll=Path(gate_dll), out=out), log=log)
    return Path(made['overlay']), Path(made['save'])
