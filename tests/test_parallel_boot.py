"""Unit tests for early mutex release and parallel local client boot (--parallel-boot / X4LS_PARALLEL_BOOT)."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.launcher import instance, session
import subprocess


class _FakeProc:
    """Minimal Popen stand-in controlling when the simulated process exits."""

    def __init__(self, exit_after=None):
        self.calls = 0
        self.exit_after = exit_after

    def poll(self):
        self.calls += 1
        if self.exit_after is not None and self.calls >= self.exit_after:
            return 1
        return None


class ParallelBootTests(unittest.TestCase):
    """Covers wait_and_release_instance_mutex polling, fallbacks, and CLI flags."""

    def test_polls_until_mutex_appears_and_releases(self):
        attempts = [0, 0, 1]
        seen = []

        def fake_release(pid):
            seen.append(pid)
            return attempts.pop(0) if attempts else 0

        closed = instance.wait_and_release_instance_mutex(
            1234, proc=_FakeProc(), timeout=2.0, poll=0.001, release_fn=fake_release
        )
        self.assertEqual(closed, 1)
        self.assertEqual(seen, [1234, 1234, 1234])

    def test_aborts_cleanly_when_process_exits_early(self):
        calls = []

        def fake_release(pid):
            calls.append(pid)
            return 0

        closed = instance.wait_and_release_instance_mutex(
            5678, proc=_FakeProc(exit_after=2), timeout=2.0, poll=0.001, release_fn=fake_release
        )
        self.assertEqual(closed, 0)
        self.assertEqual(len(calls), 1)

    def test_returns_zero_on_timeout_or_oserror(self):
        def fake_release(_pid):
            raise OSError('not ready')

        closed = instance.wait_and_release_instance_mutex(
            9999, proc=_FakeProc(), timeout=0.01, poll=0.002, release_fn=fake_release
        )
        self.assertEqual(closed, 0)

    def test_cli_flags_and_options_default_off(self):
        self.assertFalse(session.Options(clients=2, overlay=Path('.')).parallel_boot)
        self.assertTrue(session.Options(clients=2, overlay=Path('.'), parallel_boot=True).parallel_boot)
        for subcmd in ('play', 'session'):
            out = subprocess.run(
                [sys.executable, str(ROOT / 'tools/x4ls.py'), subcmd, '--help'],
                capture_output=True, text=True, check=True,
            ).stdout
            self.assertIn('--parallel-boot', out)


if __name__ == '__main__':
    unittest.main()
