"""When the friends in the waiting room come in (the safe way to join, waitroom.py): the host's side of it.

Everybody goes through one save and one load, so it is not done for each friend at once (main, 27 Dec 2026):
- with a join code: by itself, SAY_S after the first friend is ready; in a public game only for whom the host lets in by a
  click (no stranger makes everybody reload);
- behind a reload, whoever it was for, as soon as it held (resynchold.py: its first 600 steps). One that did not hold keeps them
  waiting PAUSE_S; who waits by then comes in with the others. The host's button 'let them in now' goes at once;
- not without end, for a server of the public list takes strangers in by itself (rest). There who is NEW, without a place in
  this game, comes in at once as well, but from the third reload for somebody new within NEW_S on PAUSE_S lie between them; with a
  join code alone they were invited, and only OFTEN of them in OFTEN_S are counted. Who has a place comes back at once. Only if
  the last reload was for him and he never got into the game (his X4 may not load it), he waits PAUSE_S too; and so he
  does behind each reload from the third for him within PLACE_S on (a bad line had everybody reload every three minutes). Nobody is
  held up by another one who waits: does everybody reload meanwhile, both come in;
- at a server with nobody in it there is nobody to protect but its X4, which grows with each load: OFTEN in OFTEN_S, for all who
  are new together and for each of the others;
- SAY_S before it the players of the game read one chat line. With nobody in the game but a headless server there is nobody to
  read it: NOW_S.

A Door decides that and says it to three readers: the host's X4 (view: 'say' is the number of the chat line, 'press' the number
of the press, which is the host's own Resync: native_gate_chat.lua M.room_news), the host's page (view), and the friends in the
room (WaitRoom.say). Whoever is taken is told by the last word before the room goes (WaitRoom.take): the others in the room wait
for the next one.

The host chose the fast way (joinchoice.second_only): the room is there once a second player is in the game. alone: the host is by
himself again: the first friend who is ready goes straight into the running game. busy: somebody is on his way into it: no
reload before he plays or is gone."""
import time

from . import failedjoin

SAY_S = 15            # the chat line stands this long before the save
PAUSE_S = 300         # this long after a reload that did not hold there is no other one by itself
OFTEN, OFTEN_S = 3, 600   # so many by itself in this time: for those who are new together, and at a server with nobody in it
NEW_FREE, NEW_S = 2, 900   # so many for somebody new in this time; the next ones wait PAUSE_S behind the last
PLACE_S = 1200        # OFTEN for the same friend in this time: he waits PAUSE_S from then on
HELD_IN_S, HELD_BY_S = 60, 180   # a reload that held is that far about so long after it; by then it has, or it did not
NOW_S = 3             # the button, and a game without a reader: the line first, then the save
SUIT_S = 180          # player 1 out in the suit: X4 holds a press back until this long after the first one for these friends
PRESS_WAIT_S = 220    # a press this X4 did not take: said in the log,
PRESS_AGAIN_S = 60    # and pressed again after this
TOLD_S = 60           # a line stands this long in the state: this X4 reads it every few seconds (M.ROOM_FRAMES)
OUT_TOLD_S = 10       # one who is kept out for a while has so long to hear it before he is sent away (netplay.LOBBY_CROWDED_S)
OUT_S = 60            # whom the host removed from the running game does not come back by himself at once
REST = ('play', 'off', 'failed', 'cancelled', 'flagged')   # rejoin.Watch.phase while no resync is under way


def names_of(friends):
    names = [one['name'] or 'a friend' for one in friends]
    if len(names) > 2:
        return f'{len(names)} friends'
    return ' and '.join(names)


class Door:
    """The waiting room `room` of one session. reloaded: the clock of this session's begin when it is a reload itself, else None;
    held(): the game is in step again behind it; before: the reloads for friends in the rounds before (history): {at, by_itself,
    new, keys, got_in}: when, by itself or by the host's hand, for somebody new, the name keys of whom it was for, and of those
    who were in the game behind it."""

    def __init__(self, room, *, public=False, listed=False, reloaded=None, held=None, before=(), clock=time.monotonic, wall=time.time, log=print):
        self.room, self.public, self.clock, self.wall, self.log = room, bool(public), clock, wall, log
        self.listed = bool(listed)    # in the public list, and nobody sits there to click: strangers come by themselves
        now = wall()
        # (one from the future: this PC's clock was set back meanwhile)
        self.before = [dict(one, at=min(one['at'], now)) for one in before if now - one['at'] < PLACE_S]
        self.since = clock() - now    # a time of `before` by this door's clock
        self.held = held if callable(held) else None
        self.calm = 0.0 if reloaded is None else reloaded + PAUSE_S   # nobody comes in by himself before
        self.held_by = 0.0 if reloaded is None else reloaded + HELD_BY_S
        self.inside = set()        # name keys of who is in the game behind this session's load (plays_here)
        self.for_whom = {}         # name key -> has a place: whom the reload under way is for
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
        self.timed, self.told, self.logged = set(), {}, set()   # (keep_out) their keys; place -> since when he is told; who stands in the log
        self.alone = self.busy = False   # (HostJob.third_waits)
        self.empty = False         # nobody is in the game but a headless server (HostJob.nobody_reads)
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
        self.timed = set(left)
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

    def plays_here(self, keys):
        """The name keys of the players in the running game now, its load being over."""
        if self.held is None:
            self.inside.update(key or failedjoin.NO_NAME for key in keys)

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
            self.held, self.calm = None, min(self.calm, now + self.notice())   # (the players read the line in time)
        here = self.room.friends()
        self.told = {slot: at for slot, at in self.told.items() if slot in {one['slot'] for one in here}}
        self.friends = self.too_many([one for one in here if not self.stays_out(one, now)])
        ready = [one for one in self.friends if self.may(one)]
        coming = ready if self.now or any(not self.rest(one, now) for one in ready) else []
        if phase not in REST:   # the host's own Resync too: whoever is ready comes in with it
            self.under_way, self.pressed = True, None
            if phase in ('saving', 'play'):   # (from the end's word on the friends read their last word)
                self.taken = tuple(one['slot'] for one in ready)
                self.is_for(ready)
            self.room.take(self.taken)
            return self.view(now)
        if self.under_way:   # called off, or it failed: not again at once
            self.under_way, self.taken, self.for_whom = False, (), {}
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

    def notice(self):
        return NOW_S if self.empty else SAY_S

    def is_for(self, friends):
        """Who is ready when everybody reloads: also one who leaves the room in the last moment made them do it."""
        for one in friends:
            self.for_whom[one['key'] or failedjoin.NO_NAME] = bool(one['known'])

    def rest(self, one, now):
        """The seconds until this friend may make everybody reload, without the line's time (the module text). In a public game of a
        person the host's click decides."""
        if self.public:
            return 0.0
        key, until, often, his = one['key'] or failedjoin.NO_NAME, [0.0], [], []
        for last in self.before:
            mine = key in last['keys']
            if last['by_itself'] and (mine if one['known'] else last['new'] or mine):
                often.append(last['at'])
            if last['by_itself'] and mine:
                his.append(last['at'])
            if not self.empty and mine and key not in last['got_in'] and key not in self.inside:
                until.append(last['at'] + PAUSE_S)
        if len(often) >= NEW_FREE and not one['known'] and self.listed and not self.empty:
            until.append(min(often[-1] + PAUSE_S, often[-NEW_FREE] + NEW_S))
        if len(his) >= OFTEN and not self.empty:
            until.append(min(his[-1] + PAUSE_S, his[-OFTEN] + PLACE_S))
        if len(often) >= OFTEN and (self.empty or not one['known']):
            until.append(often[-OFTEN] + OFTEN_S)
        return max(0.0, max(until) + self.since - self.notice() - now)

    def wait(self, now, coming, playing):
        if self.first is None:
            self.first = now
            self.log(f'waiting room: {len(coming)} ready')
        if self.now:
            self.due = min(self.due if self.due is not None else now + NOW_S, now + NOW_S)
        else:
            self.due = max(self.first + self.notice(), self.not_before, self.calm)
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
            self.for_whom = {}
            self.is_for([one for one in self.friends if self.may(one)])
            self.asked = now if self.asked is None else self.asked
            self.press = (int(time.time()), now)
            self.log(f'waiting room: the game is saved and reloaded for everybody, with {len(coming)} player(s) more')

    def tell(self, now, text):
        self.text, self.line = text, (int(time.time()), now)

    def stays_out(self, one, now):
        key, slot = one['key'] or failedjoin.NO_NAME, one['slot']
        until = self.out.get(key, 0.0)
        if until <= now:
            return False
        if key in self.timed:   # he reads from when on he may come again, and then he goes; the word is for one at a time
            if slot not in self.told and not self.told:
                self.told[slot], minutes = now, max(1, min(999, int(-(-(until - now) // 60))))
                self.room.say('out', slot * 1000 + minutes)
                if key not in self.logged:
                    self.logged.add(key)
                    self.log(f'waiting room: the friend in place {slot} is told that he may come in again at '
                             f'{failedjoin.clock_time(self.wall() + until - now)}')
            if slot not in self.told or now - self.told[slot] < OUT_TOLD_S:
                return True
            del self.told[slot]
        self.room.send_away(slot)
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
        if self.told:
            pass   # (one of them has to hear his own word first: stays_out)
        elif self.no:
            self.room.say('no')
        elif self.alone and any(one['ready'] for one in self.friends):
            self.room.say('fast', next(one['slot'] for one in self.friends if one['ready']))
        elif self.due is not None:
            left = max(0, self.soon(self.due - now, now))
            step = 15 if left > 60 else 5
            self.room.say('wait', int(-(-left // step) * step))
        elif self.public and any(one['ready'] for one in self.friends):
            self.room.say('ask')
        else:
            # (of those who are ready: only they come in)
            rest = min((self.rest(one, now) for one in [one for one in self.friends if one['ready']] or self.friends), default=0.0)
            self.room.say('wait', max(SAY_S, self.soon(self.calm - now, now), rest + self.notice()) // 15 * 15)

    def soon(self, left, now):
        """Behind a load that is not over, or whose first steps are still looked at: it holds as a rule, and then it is no PAUSE_S."""
        return min(left, HELD_IN_S) if self.held is not None and now < self.held_by else left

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

    def history(self, friends):
        """The reloads for friends until now, for the next round's Door (before). friends: those who come in with this one (close).
        One by the host's button, his own Resync or his click on a stranger is not by itself."""
        out = [dict(one, got_in=sorted({*one['got_in'], *self.inside.intersection(one['keys'])})) for one in self.before]
        if not self.reloaded_for_friends():
            return out
        self.is_for(friends)
        return [*out, {'at': self.wall(), 'by_itself': bool(self.press[0]) and not self.now and not self.public,
                       'new': not all(self.for_whom.values()), 'keys': sorted(self.for_whom), 'got_in': []}]

    def holder(self):
        return self.room.holder()

    @property
    def never(self):
        return self.room.never
