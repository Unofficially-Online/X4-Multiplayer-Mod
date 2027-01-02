"""Who ended a client's X4, and why: one plain sentence from its exit code and its crash note (x4lan-crash.txt).

Why (18 Dec, reports I, N, Q, W, AI): one host's X4 ended seven times with exit code 1 in the middle of a session.
Each time the launcher logged only "X4 exited (1)", and the crash note had no fault row and no exit row. Every
normal end writes `EXIT_NOTE what=process_exit` from the gate's DllMain, and a crash writes a `CRASH` row. When both
are missing, X4 never reached ExitProcess: TerminateProcess ended it from outside. Code 1 is the code that Task
Manager's End task, the taskbar's End task and `taskkill /F` give. This launcher's own ends (proctree.end:
os.kill(pid, 9)) give 9.

One end from outside is a crash all the same (24 Dec): a fault in the middle of a save, X4's own crash reporter
(crashrpt.dll) started and hung, the window stood still and the player ended it by hand. The note then has no CRASH row,
but the fault's CRASH_FIRST_CHANCE row and, in the same step, the step watch's samples of a thread inside
crashrpt.dll (hung_reporter): X4's main thread, or the frame's thread while the main one waits for it (25 Dec, a PC
with Proton: the reporter took more than half a minute, then X4 ended with code 5). So whatever the exit code.

Code 574 is a crash, too (1 Jan 2027, both PCs of a game): Windows' own number for an exception nobody handled, and what
X4's crash reporter ends X4 with when it is done. The player was told of an end 'from outside without a fault'.

reason(code, note) reads only the text given to it, so the tests can pass synthetic notes. note_text(path) reads
the file, keeping at most its last NOTE_TAIL bytes."""
import re
from pathlib import Path

NOTE_TAIL = 256 * 1024

PROCESS_EXIT = re.compile(r'EXIT_NOTE what=process_exit exit_code=(\d+) teardown=(\d)')
LEFT = 'EXIT_NOTE what=left'
ENDED_BY_US = re.compile(r'EXIT_NOTE what=ended_by_launcher waited_s=(\d+) threads=(\d+)')   # closehang.end, the note's last row
FAULT = re.compile(r'NATIVE_GATE CRASH_FIRST_CHANCE(_GATE|_OUTSIDE)? tick=(\d+) code=(?:0x)?([0-9a-fA-F]+) at=(\S+)')
REPORTING = re.compile(r'NATIVE_GATE STEP_HANG tick=(\d+) ms=(\d+) [^\n]*?\b(?:main|frame)=\S*crashrpt\.dll', re.IGNORECASE)
CRASH = re.compile(r'NATIVE_GATE CRASH (?:.*?\bcode=(?:0x)?([0-9a-fA-F]+))?(?:.*?\bat=(\S+))?')
TEARDOWN = re.compile(r'NATIVE_GATE TEARDOWN_SAMPLE n=(\d+) ms=(\d+)')
TEARDOWN_LAST = 80   # the step watch writes no more of them (SWATCH_TEARDOWN_SAMPLES, 20 s)

# X4's own end asked for inside AMD's frame generation: Proton's Vulkan layer in the exit row's chain and, further out, the
# two places in X4 that hand a made picture over (the row gives X4's places as build 9.00 has them, on every build).
MADE_PICTURE = re.compile(r'EXIT_NOTE what=process_exit [^\n]*winevulkan\.dll\+[0-9a-f]+>[^\n]*>1771cfc>1773c4a\b')
# On Windows the driver itself falls there (29 Dec 2026, our own game with an AMD card: a view of a picture already given
# back): the same places in the chain of the fault X4 ended with, whatever the driver's file is called.
MADE_PICTURE_FAULT = re.compile(r' chain=\S*>1771cfc>1773c4a\b')
CALLBACK = 0xC000041D   # STATUS_FATAL_USER_CALLBACK_EXCEPTION: Windows ends the program itself; the fault's own code is another
UNHANDLED = 574   # ERROR_UNHANDLED_EXCEPTION: says that it was one, the fault's row says which
# NTSTATUS codes an X4 that crashed ends with (the process's exit code is the exception's code).
EXCEPTIONS = {
    0xC0000005: 'an access violation',
    0xC0000409: 'a fail-fast (a stack buffer overrun or __fastfail)',
    0xC0000374: 'a heap corruption',
    0xC00000FD: 'a stack overflow',
    0xC0000017: 'no memory left',
    0xC000001D: 'an illegal instruction',
    0xC0000094: 'an integer division by zero',
    0xE06D7363: 'an uncaught C++ exception',
    0x80000003: 'a breakpoint',
    CALLBACK: 'a fault inside a call Windows made into it',
}
OUTSIDE_ONE = ("Task Manager's or the taskbar's End task, taskkill /F, or another program that ended it")
OURS = 9   # proctree.end: os.kill(pid, 9) is TerminateProcess(pid, 9) on Windows


def note_text(path):
    """The crash note's text (its last NOTE_TAIL bytes), '' when there is none."""
    try:
        with Path(path).open('rb') as handle:
            handle.seek(0, 2)
            size = handle.tell()
            handle.seek(max(0, size - NOTE_TAIL))
            return handle.read().decode('utf-8', errors='replace')
    except OSError:
        return ''


def unsigned(code):
    """Python's returncode of a Windows process as the 32-bit exit code."""
    return code & 0xFFFFFFFF if code is not None and code < 0 else code


def quit_begun(note):
    """(samples, ms) of the step watch's TEARDOWN_SAMPLE rows: X4's own quit or Exit to main menu had begun."""
    rows = TEARDOWN.findall(note)
    if not rows:
        return None
    n, ms = rows[-1]
    return int(n), int(ms)


def fault_row(note, step=None):
    """(step, exception code, place, the row's end in the note) of the fault X4 ended with, by the rows of that step (None:
    the last one with such a row): the last one in X4 or in the gate, only else the first one outside them. A crash
    reporter at work raises faults of its own behind X4's, and handles them."""
    rows = [m for m in FAULT.finditer(note) if step is None or m.group(2) == step]
    rows = [m for m in rows if m.group(2) == rows[-1].group(2)]
    ours = [m for m in rows if m.group(1) != '_OUTSIDE']
    row = ours[-1] if ours else rows[0] if rows else None
    return row and (int(row.group(2)), int(row.group(3), 16), row.group(4), row.end())


def hung_reporter(note):
    """(step, exception code, place, ms) of a fault whose crash reporter never came back: the main or the frame's thread
    stood inside crashrpt.dll in the very step of the fault (in X4, in the gate or in Windows' own code), up to the note's
    last sample of a held step. None otherwise: a step that ended after the samples (STEP_HANG_END) went on."""
    held = REPORTING.findall(note)
    row = fault_row(note, held[-1][0]) if held else None
    if row is None:
        return None
    step, fault, at, end = row
    if f'NATIVE_GATE STEP_HANG_END tick={step} ' in note[end:]:
        return None
    return step, fault, at, int(held[-1][1])


def fell(note):
    """Whether the note of an X4 that still runs tells of its end by a fault: nobody handled it, or X4's own crash
    reporter stands."""
    return bool(CRASH.search(note) or hung_reporter(note))


def in_frame_generation(note, code=None):
    """X4 ended while its own frame generation (AMD FSR 3) called the graphics driver (framegen.py): ended by Proton's layer,
    or by a fault there. A fault counts only as the one X4 ended with: nobody handled it, X4's crash reporter stands behind
    it, or the exit code is its own."""
    note = note or ''
    if MADE_PICTURE.search(note):
        return True
    hung, rows = hung_reporter(note), list(FAULT.finditer(note))
    step = str(hung[0]) if hung else rows[-1].group(2) if rows else None
    nobody = bool(hung or CRASH.search(note))
    return any(MADE_PICTURE_FAULT.search(note[row.end():].partition('\n')[0])
               for row in rows if row.group(2) == step and (nobody or unsigned(code) in (int(row.group(3), 16), CALLBACK, UNHANDLED)))


def reason(code, note):
    """One plain sentence: who ended X4 (X4 itself, a crash, this launcher, or something outside) and why."""
    code = unsigned(code)
    note = note or ''
    exit_row = PROCESS_EXIT.search(note)
    crash = CRASH.search(note)
    begun = quit_begun(note)
    left = LEFT in note
    if code is None:
        return 'X4 ended; its exit code is not known'
    inside = ' inside its own frame generation (AMD FSR 3)' if in_frame_generation(note, code) else ''
    if crash:
        fault, at = crash.group(1), crash.group(2)
        named = EXCEPTIONS.get(int(fault, 16), f'exception {fault}') if fault else 'a fault'
        return (f'X4 crashed{inside} (exit code {code:#x}): {named}' + (f' at {at}' if at else '') +
                '; the crash note has its CRASH row')
    hung = hung_reporter(note) if not exit_row else None
    if hung:
        step, fault, at, ms = hung
        named = EXCEPTIONS.get(fault, f'exception {fault:x}')
        if code in (1, OURS):
            return (f'X4 crashed{inside}: {named} at {at} in step {step}; its own crash reporter then hung for at least '
                    f'{ms // 1000} s, and X4 was ended from outside (code {code})')
        return (f'X4 crashed{inside}: {named} at {at} in step {step}; its own crash reporter was at work for at least '
                f'{ms // 1000} s, then X4 ended (exit code {f"{code:#x}" if code in EXCEPTIONS else code})')
    stood = ENDED_BY_US.search(note)   # behind a crash's own rows: who ended that X4 then is not why it ended
    if stood and code == OURS:
        return (f'X4 was closed by its player and stood still, so this launcher ended it {stood.group(1)} s later; the crash note '
                f'has where its {stood.group(2)} threads stood')
    if code in EXCEPTIONS:
        row = fault_row(note)   # the fault X4 ended with
        where = f'; its last fault row: at {row[2]} in step {row[0]}' if row and code in (row[1], CALLBACK) else ''
        return (f'X4 crashed{inside} with {EXCEPTIONS[code]} (exit code {code:#x}); the gate wrote no CRASH row (its filter '
                f'was not the one that ran, or the end was a fail-fast){where}')
    if code == UNHANDLED:
        row = fault_row(note)
        if row is None:
            return f'X4 crashed{inside} with an exception nobody handled (exit code {code}); the crash note has no row of it'
        return (f'X4 crashed{inside} with {EXCEPTIONS.get(row[1], f"exception {row[1]:x}")} nobody handled (exit code {code}); '
                f'its last fault row: at {row[2]} in step {row[0]}')
    if exit_row:
        how = (' after the player quit (Quit or Exit to main menu)' if left else
               ' after its own quit (its window was closed, Alt+F4 or Quit)' if exit_row.group(2) == '1' else '')
        if not how and inside:
            how = f'{inside}, in a call to the graphics driver'
        return f'X4 ended itself{how}, exit code {code}'
    if not note.strip():
        return (f'X4 ended with exit code {code} and wrote no crash note (the gate never armed, or the note is '
                'gone)')
    if code == 0:
        return 'X4 ended with exit code 0; its crash note has no exit row (the gate was no longer armed)'
    if code == OURS:
        return ('X4 was ended from outside with code 9: this launcher ends a process so (os.kill), or another '
                'program did; no crash row, no exit row')
    if code == 1:
        text = ('X4 was ended from outside without a fault: TerminateProcess with code 1 (' + OUTSIDE_ONE +
                '); no crash row, and no exit row, so X4 never reached its own end')
    else:
        text = (f'X4 was ended from outside without a fault: TerminateProcess with code {code}; no crash row, no '
                'exit row')
    if begun is not None:
        samples, ms = begun
        if samples >= TEARDOWN_LAST:   # the last sample says nothing of the end (29 Dec: X4 stood at its start menu)
            return text + ('. X4 had taken its world down before (a quit, or the way back to its start menu when the game had '
                           f'ended), and the end came later than the {ms // 1000} s that are watched')
        quick = 'within 250 ms' if samples <= 1 else f'about {ms} ms later'
        text += (f'. X4\'s own quit had begun (its window was closed, Alt+F4 or Quit), and the end came {quick}; '
                 'a normal quit takes several seconds and ends with code 0')
    return text
