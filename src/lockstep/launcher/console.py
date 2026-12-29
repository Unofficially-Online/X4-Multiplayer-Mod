"""What the launcher prints can never end anything (27 Dec: a player whose Steam name holds an emoji could not host).

The launcher prints its lines into a console or a log file of the PC's code page (cp1252, gbk, cp437 ..). A player's
name, a save's name or a folder may hold a letter that code page has not: print() then raises UnicodeEncodeError, and the
host's start ended there. A full disk or a closed window raises too. The run folder's launcher.log (UTF-8) has every
line whole; what the console cannot show is written as its code (\\U0001f680).

What goes into a pipe or a file instead of a console is UTF-8 (28 Dec: our programs read one another's output, and the
code pages of Japan, China and Korea cannot read every byte of ours): the readers say encoding='utf-8'."""
import os
import sys
import time

REFUSED = (OSError, ValueError)   # a full disk, a closed pipe or stream; UnicodeEncodeError is a ValueError


class Guarded:
    """A text stream whose write and flush never raise: a letter its code page lacks is written as its code, a refused
    write loses that text."""

    def __init__(self, stream):
        self.stream = stream

    def write(self, text):
        try:
            return self.stream.write(text)
        except UnicodeEncodeError:
            try:
                codec = getattr(self.stream, 'encoding', None) or 'ascii'
                self.stream.write(text.encode(codec, 'backslashreplace').decode(codec, 'replace'))
            except REFUSED:
                pass
        except REFUSED:
            pass
        return len(text)

    def writelines(self, lines):
        for line in lines:
            self.write(line)

    def flush(self):
        try:
            self.stream.flush()
        except REFUSED:
            pass

    def __getattr__(self, name):
        return getattr(self.stream, name)


def guard():
    """sys.stdout and sys.stderr of this process, guarded (once). Every program of the launcher calls it first; without
    a console (pythonw: None) there is nothing to guard, print() does nothing there."""
    for name in ('stdout', 'stderr'):
        stream = getattr(sys, name, None)
        if stream is None or isinstance(stream, Guarded):
            continue
        try:
            if stream.isatty() or os.environ.get('PYTHONIOENCODING'):
                stream.reconfigure(errors='backslashreplace')
            else:
                stream.reconfigure(encoding='utf-8', errors='backslashreplace')
        except (AttributeError, *REFUSED):   # a stand-in (a test's StringIO): the guard's own way does it
            pass
        setattr(sys, name, Guarded(stream))


def append(path, line):
    """One line at the end of a log file, UTF-8; a file that cannot be written loses the line. True when it is in."""
    try:
        with path.open('a', encoding='utf-8', errors='backslashreplace') as out:
            out.write(line + '\n')
        return True
    except REFUSED:
        return False


def kept(path, printer):
    """A log function: each line into the run folder's file first (with the time), then to printer, whose own trouble
    ends nothing."""
    def log(text):
        append(path, f'{time.strftime("%H:%M:%S")} {text}')
        try:
            printer(text)
        except REFUSED:
            pass
    return log
