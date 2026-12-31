"""When the friends in the waiting room come in (the safe way to join, waitroom.py): the host's side of it.

Everybody goes through one save and one load, so it is not done for each friend at once (main, 27 Dec 2026):
- with a join code: by itself, SAY_S after the first friend is ready; in a public game only for whom the host lets in by a
  click (no stranger makes everybody reload);
- one reload in PAUSE_S: who waits by then comes in with the others. A Resync the host pressed for himself keeps nobody waiting
  once it held (resynchold.py: its first 600 steps); one that did not hold does. The host's button 'let them in now' goes at once;
- SAY_S before it the players of the game read one chat line.

A Door decides that and says it to three readers: the host's X4 (view: 'say' is the number of the chat line, 'press' the number
of the press, which is the host's own Resync: native_gate_chat.lua M.room_news), the host's page (view), and the friends in the
room (WaitRoom.say). Whoever is taken is told by the last word before the room goes (WaitRoom.take): the others in the room wait
for the next one.

The host chose the fast way (joinchoice.second_only): the room is there once a second player is in the game. alone: the host is by
himself again: the first friend who is ready goes straight into the running game. busy: somebody is on his way into it: no
reload before he plays or is gone."""
import time

from . import failedjoin

SAY_S = 30            # the chat line stands this long before the save
PAUSE_S = 300         # this long after a reload there is no other one by itself
NOW_S = 3             # the button: the line first, then the save
SUIT_S = 180          # player 1 out in the suit: X4 holds a press back until this long after the first one for these friends
PRESS_WAIT_S = 220    # a press this X4 did not take: said in the log,
PRESS_AGAIN_S = 60    # and pressed again after this
TOLD_S = 60           # a line stands this long in the state: this X4 reads it every few seconds (M.ROOM_FRAMES)
OUT_S = 60            # whom the host removed from the running game does not come back by himself at once
REST = ('play', 'off', 'failed', 'cancelled', 'flagged')   # rejoin.Watch.phase while no resync is under way


def names_of(friends):
    names = [one['name'] or 'a friend' for one in friends]
    if len(names) > 2:
        return f'{len(names)} friends'
    return ' and '.join(names)


class Door:
    """The waiting room `room` of one session. reloaded: the clock of this session's begin when it is a reload itself, else None;
    held(): that reload was not for friends (reloaded_for_friends) and the game is in step again behind it."""

    def __init__(self, room, *, public=False, reloaded=None, held=None, clock=time.monotonic, log=print):
        self.room, self.public, self.clock, self.log = room, bool(public), clock, log
        self.held = held if callable(held) else None
        self.calm = 0.0 if reloaded is None else reloaded + PAUSE_S   # nobody comes in by himself before
        self.allowed = set()       # public: (slot, name) the host let in
        self.now = False           # the button
        self.first = None          # since when somebody may come in
        self.due = None
        self.line = self.press = (0, 0.0)   # (number, its clock)
        self.said = False          # the players were told
        self.text = ''
        self.pressed = None        # the clock of a press nobody answered yet
        self.asked = None          # the clock of the first press for those who wait now: a press made anew goes on with its time
        self.not_before = 0.0
        self.under_way = False
        self.taken = ()            # the slots of the room that come in with the resync under way
        self.friends = []
        self.sent_away = set()
        self.out = {}              # name key -> until when (removed)
        self.alone = self.busy = False   # (HostJob.third_waits)
        self.no = False            # this game cannot be saved while it runs: nobody comes in by itself (refused)

    # ---- the host's page ----
    def let_in(self, slot=0):
        """'Let them in now' (0), or in a public game this friend."""
        if slot:
            for one in self.friends:
                if one['slot'] == slot:
                    self.allowed.add((slot, one['name']))
                    self.log(f'waiting room: the host lets the friend in place {slot} in')
            return
        self.now = True
        self.log('waiting room: the host lets them in now')

    def removed(self, key):
        """The host removed a player from the running game: his launcher looks for the waiting room (JoinJob.sent_to_the_room)."""
        if key:
            self.out[key] = self.clock() + OUT_S

    def keep_out(self, left):
        """{name key: seconds} of the players whose join failed too often (failedjoin.Failures.out)."""
        for key, seconds in left.items():
            self.out[key] = max(self.out.get(key, 0.0), self.clock() + seconds)

    def refused(self, now=None):
        """The host's X4 cannot begin a Resync in this game at all (its row ROOM_PRESS: no saves in it, or no way to go on from
        one). It is asked no more; the players and the friends read it once. A restart from the last save lets the friends in."""
        if self.no:
            return
        self.no = True
        self.log('waiting room: this game cannot be saved while it runs: nobody is let in by itself')
        if self.said:
            self.tell(self.clock() if now is None else now, 'cannot let anybody in: this game makes no saves while it runs.')
        self.start_over(0.0)

    def may(self, one):
        return one['ready'] and (not self.public or (one['slot'], one['name']) in self.allowed)

    def waits(self):
        """Whether somebody is ready who may come in: a press now is for him too (rejoin.Watch.join_possible)."""
        return not self.no and not self.alone and any(self.may(one) for one in self.friends)

    # ---- the session's loop ----
    def look(self, phase, playing):
        """phase: the Resync's (rejoin.Watch); playing: the game's steps run on this PC. The view for the page and X4."""
        now = self.clock()
        if self.held is not None and playing and self.held():
            self.held, self.calm = None, min(self.calm, now + SAY_S)   # (the players read the line in time)
        self.friends = self.too_many([one for one in self.room.friends() if not self.stays_out(one, now)])
        coming = [one for one in self.friends if self.may(one)]
        if phase not in REST:   # the host's own Resync too: whoever is ready comes in with it
            self.under_way, self.pressed = True, None
            if phase in ('saving', 'play'):   # (from the end's word on the friends read their last word)
                self.taken = tuple(one['slot'] for one in coming)
            self.room.take(self.taken)
            return self.view(now)
        if self.under_way:   # called off, or it failed: not again at once
            self.under_way, self.taken = False, ()
            self.start_over(now + PAUSE_S)
            self.log('waiting room: the game was not reloaded: its friends wait on')
        if self.no:
            pass
        elif not coming or self.alone:
            if self.said:
                self.tell(now, 'does not reload the game: nobody has to wait for it any more.')
            self.start_over(self.not_before)
        else:
            self.wait(now, coming, playing)
        self.word(now)
        return self.view(now)

    def start_over(self, not_before):
        self.now, self.first, self.due, self.said, self.pressed, self.not_before = False, None, None, False, None, not_before
        self.asked = None

    def wait(self, now, coming, playing):
        if self.first is None:
            self.first = now
            self.log(f'waiting room: {len(coming)} ready')
        if self.now:
            self.due = min(self.due if self.due is not None else now + NOW_S, now + NOW_S)
        else:
            self.due = max(self.first + SAY_S, self.not_before, self.calm)
        if not playing or self.busy:
            self.due = max(self.due, now + NOW_S)
            return
        if not self.said and self.due - now <= SAY_S:
            self.said = True
            left = max(1, round(self.due - now))
            self.tell(now, f'lets {names_of(coming)} in: ' + (f'in {left} s' if left > NOW_S else 'now')
                      + ' the game is saved and loaded again for everybody, about 2 minutes.')
        if self.pressed is not None:
            if now - self.pressed > PRESS_WAIT_S:
                self.log(f'waiting room: this X4 did not begin the resync: asked again in {PRESS_AGAIN_S} s')
                asked = self.asked
                self.start_over(now + PRESS_AGAIN_S)
                self.asked = asked
            return
        if now >= self.due:
            self.pressed = now
            self.asked = now if self.asked is None else self.asked
            self.press = (int(time.time()), now)
            self.log(f'waiting room: the game is saved and reloaded for everybody, with {len(coming)} player(s) more')

    def tell(self, now, text):
        self.text, self.line = text, (int(time.time()), now)

    def stays_out(self, one, now):
        if self.out.get(one['key'] or failedjoin.NO_NAME, 0.0) <= now:
            return False
        self.room.send_away(one['slot'])
        return True

    def too_many(self, friends):
        """More new friends than places: the last ones are sent away, and read why."""
        left, out = self.room.room_for(), []
        for one in friends:
            if not one['known']:
                left -= 1
                if left < 0:
                    if (one['slot'], one['name']) not in self.sent_away:
                        self.sent_away.add((one['slot'], one['name']))
                        self.log(f'waiting room: the game has no place left: the friend in place {one["slot"]} is told so')
                        self.room.send_away(one['slot'])
                    continue
            out.append(one)
        return out

    def word(self, now):
        """What the friends read. Every word is a request to the server: the seconds go in steps."""
        if self.no:
            self.room.say('no')
        elif self.alone and any(one['ready'] for one in self.friends):
            self.room.say('fast', next(one['slot'] for one in self.friends if one['ready']))
        elif self.due is not None:
            left = max(0, self.due - now)
            step = 15 if left > 60 else 5
            self.room.say('wait', int(-(-left // step) * step))
        elif self.public and any(one['ready'] for one in self.friends):
            self.room.say('ask')
        else:
            self.room.say('wait', max(SAY_S, self.calm - now) // 15 * 15)

    def view(self, now):
        out = {'friends': [{'slot': one['slot'], 'name': one['name'], 'ready': one['ready'],
                            'ask': self.public and (one['slot'], one['name']) not in self.allowed} for one in self.friends],
               # (in steps: the page is drawn again at every change of the state)
               'left': None if self.due is None or self.under_way else max(0, int(-(-(self.due - now) // 5) * 5)), 'under_way': self.under_way}
        if self.line[0] and now - self.line[1] < TOLD_S:
            out['say'], out['text'] = self.line[0], self.text
        if self.pressed is not None:   # until the resync began, or nobody waits any more
            out['press'] = self.press[0]
            # (this PC's clock, not X4's: that one stands still in long frames, and a slow X4 waited for ever)
            if now - self.asked >= SUIT_S:
                out['suit_over'] = True
        if self.no:
            out['no'] = True
        return {k: v for k, v in out.items() if v is not None}

    def coming(self):
        """The friends who come in with the resync under way, as far as it is known now (LobbyBackend.prepare_ahead)."""
        return [one for one in self.friends if one['slot'] in self.taken and self.may(one)]

    # ---- the end ----
    def close(self):
        """The friends who come in with everybody: they were told so (take) and are still here."""
        taken = self.taken   # first: a closed room shows nobody, and the session's loop may look at it once more meanwhile
        ready = self.room.close() or []
        return [one for one in ready if one['slot'] in taken and self.may(one)]   # (not who took the place of one who went)

    def reloaded_for_friends(self):
        """Friends came in with the reload that ended this session, or the room pressed for it, whether they got in or not."""
        return bool(self.taken or self.press[0])

    def holder(self):
        return self.room.holder()

    @property
    def never(self):
        return self.room.never
