"""Whose line is down? The host's PC runs the relay of a direct, Cloudflare or LAN game. While that PC's own connection to
the internet is down it hears nobody, and its relay let every guest go after 30 s, though each guest's X4 waits 60 s for it
(26 Dec). So when nothing is heard of a guest, this launcher asks the lobby server once: an answer means that the guest is
gone, and all stays as it was; no answer means that this PC's own line is down, and the relay is told ('ownline' in its
control file: that one wait is longer, native_gate_adaptive.OWN_LINE_S). A game without the lobby server is not asked about.
"""
import re
import threading
import time

ANSWER_S = 8.0    # the relay says 'silent' after 15 s and lets go after 30: the answer or its absence is known in between
FRESH_S = 75.0    # the server answered one of this game's last two beats: one that was silent before says nothing about the line
SILENT = re.compile(r'^NATIVE_GATE BUSY slot=(\d+) tick=(\d+) .*why=silent ')
OWN_LINE = re.compile(r'^NATIVE_GATE OWN_LINE slots=(\S+) .* drop_after_s=(\S+)')


def question(master, heartbeat):
    """The question to the lobby server: True it answers (an error is an answer too), False it does not; None: not asked,
    it had not answered this game's beats lately."""
    def ask():
        beat = heartbeat()
        seen, seldom = getattr(beat, 'answered_at', None), getattr(beat, 'forgotten', False)   # started again: it is asked seldom
        if seen is None or time.monotonic() - seen > FRESH_S + (beat.period() if seldom else 0):
            return None
        try:
            master.clock_probe()
        except Exception as error:   # noqa: BLE001 - no name, no route, no answer in time
            return bool(getattr(error, 'status', 0))
        return True
    return ask


class Watch:
    """Hears this PC's relay (session.monitor_play's relay_hook)."""

    def __init__(self, ask, control, log, wait=ANSWER_S):
        self.ask, self.control, self.log, self.wait = ask, control, log, wait
        self.tick = None   # the step whose silence was asked about: once per silence, however many players are missing

    def relay_line(self, line):
        silent = SILENT.match(line)
        if silent and silent.group(2) != self.tick:
            self.tick = silent.group(2)
            threading.Thread(target=self.look, name='own-line', daemon=True).start()   # the lines go on meanwhile
        own = OWN_LINE.match(line)
        if own:
            self.log(f'the lobby server does not answer either: the internet connection of THIS PC is down. The game waits for it '
                     f'up to {own.group(2)} s and goes on with everybody when it is back')

    def look(self):
        answer = []
        asked = threading.Thread(target=lambda: answer.append(self.ask()), name='own-line-ask', daemon=True)
        asked.start()
        asked.join(self.wait)   # a name that cannot be looked up takes longer than any timeout: no answer
        if not answer or answer[0] is False:
            with open(self.control, 'a', encoding='ascii') as f:
                print('ownline', file=f)
        elif answer[0]:
            self.log('the lobby server answers: the connection of this PC is there, the silent player\'s is not')
