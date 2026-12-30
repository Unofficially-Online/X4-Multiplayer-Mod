"""X4 on its way to its start menu (netlobby.LobbyGame.wait_start_menu, session.wait_for_log's `watch`).

An X4 that was not at its menu after 240 s was closed, and the launcher's log said 'failed' and nothing else (28 Dec, three
players' starts). Now the wait goes on: the window says what X4 does (it has not begun, it stands still, it still works) and
has one button, 'Start X4 again'. It ends by itself only when X4 wrote nothing for GIVE_UP_QUIET_S, or never came for
GIVE_UP_S; the reason is then in the log, in the result and in the window.

One start that never reached the menu is known by two signs together: Steam had not confirmed the expansions, X4 says so for
each ('is not owned, ignoring installed Egosoft extension') and leaves them out, and X4 tries the same figure without a body
again and again (765 times in 240 s). What holds that X4 is not known: one without its expansions, with such figures too,
came to its menu in a test game after four tries of each. It is started once more at the second sign; the second time the
player reads what Steam has to confirm."""
import re
import shutil
import sys
import time

from . import steamwhy

GIVE_UP_QUIET_S = 600     # X4 wrote nothing for so long: it stopped, or nobody answers the message that holds it
GIVE_UP_S = 1800          # and an X4 that writes on for so long comes to no menu
QUIET_S = 60              # no row for so long: 'stands still', not 'still works'
FIGURE_TRIES = 20         # the same figure tried so often: a start without that expansion (X4 tries a macro once)
BOX_LOOK_S = 0.5          # X4's own startup box is looked for so often
BOX_GONE_S = 5            # an X4 that still runs so long after its box is gone goes on behind it (else its OK ends it)
STEAM_PAUSE_S = 10        # Steam has so long to confirm the expansions before the second start
NOT_OWNED = re.compile(r"DLC '([^']*)' is not owned, ignoring installed Egosoft extension '(ego_dlc_\w+)'")
FIGURE = re.compile(r"Failed to create macro '(x4lan_figure_\w+)' - no template")
BUTTON = {'label': 'Start X4 again', 'act': 'x4_again'}
WAIT = ' You can wait, or start X4 again.'


STAYS = ('X4 does not close, so it cannot be started again. End X4.exe in the Task Manager, or restart this PC, then try '
         'again.')
LOG_TRIES, LOG_PAUSE_S = 20, 0.5


def keep_log(path, folder):
    """The ended X4's log goes into `folder`: the next X4's wait must not read it. Windows may hold the file a moment longer
    (a virus scanner, the ended X4 itself)."""
    folder.mkdir(parents=True, exist_ok=True)
    for left in reversed(range(LOG_TRIES)):
        try:
            shutil.move(str(path), str(folder / 'engine-output.log'))
            return
        except OSError:
            if not left:
                raise SystemExit(STAYS) from None
            time.sleep(LOG_PAUSE_S)


class StartAgain(Exception):
    """This X4 is ended and started once more; pause_s: so long after its end. stood: the stuckstart.Work of an X4 that never
    began: the process the launcher started is a script around X4's own (Linux)."""

    def __init__(self, why, pause_s=0, stood=None):
        super().__init__(why)
        self.pause_s, self.stood = pause_s, stood


def minutes(seconds):
    n = max(1, int(seconds // 60))
    return f'{n} minute' + ('' if n == 1 else 's')


def words(what, waited, quiet):
    """The window's two lines for what X4 does: 'none' (no log yet), 'quiet' or 'works'."""
    if what == 'none':
        return ('X4 has not begun',
                f'X4 was started {minutes(waited)} ago and has written nothing yet. A message from Steam or X4 may wait in a '
                'window of its own, perhaps behind another one: look at the taskbar.' + WAIT)
    if what == 'quiet':
        return ('X4 stands still',
                f'X4 is not at its main menu, and it has written nothing for {minutes(quiet)}. It probably stopped, or a '
                'message waits in its window.' + WAIT)
    return ('X4 is still starting', 'X4 takes longer than usual to its main menu, but it still works on it.' + WAIT)


def not_confirmed(names):
    """What the player reads when Steam refused the expansions twice."""
    names = [name.removeprefix('X4: ') for name in names]
    shown = ', '.join(names[:3]) + (f' and {len(names) - 3} more' if len(names) > 3 else '')
    return (f'Steam does not confirm these X4 expansions: {shown}. Make sure Steam is online and signed in to the account that '
            'owns them, then try again. Expansions that account does not own: remove them in Steam (X4, Properties, DLC).')


class MenuWait:
    """One launch's wait. show(words or None): the window's lines and button (progress.menu_late); asked(): True once when
    the button was pressed (progress.load_asked)."""

    def __init__(self, log=print, show=None, asked=None, box=None, facts=None, stuck=None):
        self.log = log
        self.stuck = stuck            # stuckstart.StuckStart: an X4 that never begins is started once more (Linux)
        self.box, self.facts = box or steamwhy.box, facts or steamwhy.facts
        self.show = show or (lambda words: None)
        self.asked = asked or (lambda: False)
        self.steam_again = False      # started once more because Steam had not confirmed the expansions
        self.said = None
        self.begin()

    def begin(self):
        """A new X4: nothing of the last one's log counts."""
        self.rest = ''
        self.refused = {}
        self.tries = {}
        self.stopped = None           # X4 stands at its own startup box: what our window says to it
        self.looked, self.gone = float('-inf'), None
        self.wrote = self.crashed = False   # behind its box: X4's log goes on; its crash question stands there
        if self.stuck is not None:
            self.stuck.begin()
        self.over()

    def over(self):
        if self.said is not None:
            self.said = None
            self.show(None)

    def look(self, pid):
        """X4 may stop at a box of its own before it writes a log (steamwhy.box): the window says at once what to do."""
        if self.stopped is not None and self.asked():
            raise StartAgain('its player asked for it')
        if self.stuck is not None and not self.wrote and (why := self.stuck.look(pid)):
            raise StartAgain(why, stood=self.stuck.last)
        now = time.monotonic()
        if now < self.looked + BOX_LOOK_S:
            return
        self.looked = now
        text = steamwhy.tried(self.box, pid)   # a look that fails stops no start
        if self.stopped is not None:
            # Gone is no sign that X4 goes on: its OK may bring X4's crash question, which stands as long (soak, 28 Dec: our
            # window then fell back to 'This is taking too long'). It goes on when it writes its log.
            crash = text is None and steamwhy.tried(self.box, pid, steamwhy.CRASHED) is not None
            if crash and not self.crashed:
                self.log(f'lobby: behind it X4 stands at "{steamwhy.CRASHED}"')
            self.crashed = self.crashed or crash
            if text is not None or crash:
                self.gone, self.wrote = None, False
            elif self.gone is None:
                self.gone = now
            if self.gone is not None and self.wrote and now - self.gone >= BOX_GONE_S:
                self.log('lobby: X4 goes on behind its box')
                self.stopped = self.gone = None
                self.over()
            return
        if text is None:
            return
        seen = self.facts()
        left, self.stopped, again = steamwhy.words(text, seen)
        self.log(f'lobby: X4 stands at its own box "{steamwhy.BOX}": {steamwhy.one_line(text)} | {steamwhy.row(seen)}')
        self.said = ('box', 0)
        # detail '': the step's own line says that X4 loads its menu (X4's box counts as its window)
        self.show(dict({'left': left, 'note': self.stopped, 'detail': ''}, **({'ask': dict(BUTTON)} if again else {})))

    def ended(self):
        """X4 has ended: after its box (its player pressed OK there) the reason is known."""
        if self.stopped is not None:
            raise SystemExit(self.stopped)

    def text(self, new):
        """The rows X4 has written since the last call."""
        self.wrote = self.wrote or bool(new.strip())
        rows = (self.rest + new).split('\n')
        self.rest = rows.pop()
        for row in rows:
            owned = NOT_OWNED.search(row)
            if owned:
                self.refused[owned.group(2)] = owned.group(1)
                continue
            figure = FIGURE.search(row)
            if figure:
                name = figure.group(1)
                self.tries[name] = self.tries.get(name, 0) + 1
                if self.refused and self.tries[name] >= FIGURE_TRIES:
                    self.without_expansions()

    def without_expansions(self):
        ids = ', '.join(sorted(self.refused))
        if self.steam_again:
            self.log(f'lobby: X4 left out {ids} again: Steam does not confirm them')
            raise SystemExit(not_confirmed([self.refused[k] for k in sorted(self.refused)]))
        self.steam_again = True
        raise StartAgain(f'Steam had not confirmed {ids}, and X4 tries the same figure again and again', STEAM_PAUSE_S)

    def late(self, waited, quiet, size):
        """Asked again and again once the usual time is over: True, the wait goes on. False: it is given up."""
        what = 'none' if not size else 'quiet' if quiet >= QUIET_S else 'works'
        if self.stopped is not None and waited < GIVE_UP_S:   # its words stay (look)
            return True
        self.ended()
        if self.asked():
            raise StartAgain('its player asked for it')
        if quiet >= GIVE_UP_QUIET_S or waited >= GIVE_UP_S:
            text = (f'X4 did not reach its main menu in {minutes(waited)}: it ' +
                    ('never began' if what == 'none' else f'had written nothing for {minutes(quiet)}' if what == 'quiet'
                     else 'was still writing') + '. A message from Steam or X4 may have waited in a window of its own.')
            self.log('lobby: ' + text)
            raise SystemExit(text)
        said = (what, int(quiet // 60) if what == 'quiet' else int(waited // 60) if what == 'none' else 0)
        if said != self.said:
            if self.said is None or self.said[0] != what:
                self.log(f'lobby: X4 is not at its start menu after {int(waited)} s: ' + (
                    'it has written no log yet' if what == 'none' else f'nothing in its log for {int(quiet)} s' if what == 'quiet'
                    else f'its log still grows ({size} bytes)') + '; the wait goes on' +
                    (', the window offers to start it again' if sys.platform == 'win32' else ''))   # no window on Linux
            self.said = said
            left, note = words(what, waited, quiet)
            self.show({'left': left, 'note': note, 'ask': dict(BUTTON)})
        return True
