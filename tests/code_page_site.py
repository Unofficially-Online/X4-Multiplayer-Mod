"""Loaded at every start of tests/test_code_pages.py's Python (a .pth line in its site-packages): files, pipes and the
console have the code page of the variable X4MP_TEST_CODE_PAGE, as Windows gives them to a player whose language is not
English. That Python is a venv of the test's own, so every process it starts has it too, one with -I as well; one with
-X utf8 reads utf-8, as on Windows."""
import builtins
import codecs
import io
import locale
import os
import sys

PAGE = os.environ.get('X4MP_TEST_CODE_PAGE', '')


def force(page):
    page = codecs.lookup(page).name
    plain_open, plain_wrapper = io.open, io.TextIOWrapper

    def named(encoding):
        return page if encoding in (None, 'locale') else encoding

    class Open:   # an object, no function: Python 3.10's pathlib keeps io.open in a class
        def __call__(self, file, mode='r', buffering=-1, encoding=None, *args, **kwargs):
            return plain_open(file, mode, buffering, encoding if 'b' in mode else named(encoding), *args, **kwargs)

    class TextIOWrapper(plain_wrapper):
        def __init__(self, buffer, encoding=None, *args, **kwargs):
            super().__init__(buffer, named(encoding), *args, **kwargs)

    io.open = builtins.open = Open()
    io.TextIOWrapper = TextIOWrapper
    locale.getpreferredencoding = lambda do_setlocale=True: page
    setattr(locale, 'getencoding', lambda: page)   # what Python 3.11 and newer ask
    sys.stdout.reconfigure(encoding=page, errors='strict')
    sys.stderr.reconfigure(encoding=page, errors='backslashreplace')


if PAGE and not sys.flags.utf8_mode:
    force(PAGE)
