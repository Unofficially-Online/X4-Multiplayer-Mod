"""Synthetic import tables for the window input test helper. No processes or real windows are opened."""
import importlib.util
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


def load_helper():
    path = Path(__file__).resolve().parents[1] / 'tools/dev/ui_window_input.py'
    spec = importlib.util.spec_from_file_location('test_window_helper', path)
    helper = importlib.util.module_from_spec(spec)
    with patch.object(sys, 'platform', 'linux'):
        spec.loader.exec_module(helper)
    return helper


class WindowInputTests(unittest.TestCase):
    def test_mouse_reports_failed_window_calls_instead_of_claiming_a_move(self):
        w = self.w
        m = w.Mouse.__new__(w.Mouse)
        m.hwnd, m.state, m.h, m.last = 17, {'point': 100}, 1, None
        w.u.GetClientRect.return_value = 0
        with self.assertRaisesRegex(OSError, 'GetClientRect'):
            m.at(.5, .5)
        w.u.ClientToScreen.return_value = 0
        with self.assertRaisesRegex(OSError, 'ClientToScreen'):
            m.put(45, 50)
        w.u.PostMessageW.assert_not_called()
        w.u.ClientToScreen.return_value = 1
        w.u.PostMessageW.return_value = 0
        with self.assertRaisesRegex(OSError, 'PostMessageW'):
            m.put(45, 50)
        self.assertIsNone(m.last)

    def test_interrupted_drag_releases_at_last_successful_position(self):
        w = self.w
        m = w.Mouse.__new__(w.Mouse)
        m.hwnd, m.state, m.h, m.last = 17, {'point': 100}, 1, None
        m.at = Mock(side_effect=[(10, 10), (210, 210)])
        # Eight approach moves, button down, first drag move, failed second move, release.
        w.u.PostMessageW.side_effect = [1] * 10 + [0, 1]
        with patch.object(w.time, 'sleep'), self.assertRaisesRegex(OSError, 'PostMessageW'):
            m.drag(.1, .1, .9, .9, right=True)
        self.assertEqual(w.u.PostMessageW.call_args.args, (17, w.WM_RUP, 0, (20 << 16) | 20))

    def setUp(self):
        w = self.w = load_helper()
        self.base = 10000
        self.image = bytearray(2048)
        self.names = ['SetCursorPos', 'GetForegroundWindow', 'GetCursorPos']
        self.exports = {name: 9000 + i for i, name in enumerate(self.names)}
        self.slots = {name: 640 + 8 * i for i, name in enumerate(self.names)}
        struct.pack_into('<I', self.image, 60, 128)
        struct.pack_into('<I', self.image, 128 + 24 + 120, 384)
        struct.pack_into('<IIIII', self.image, 384, 512, 0, 0, 480, 640)
        self.image[480:491] = b'USER32.dll\0'
        for i, name in enumerate(self.names):
            offset = 800 + i * 64
            struct.pack_into('<Q', self.image, 512 + 8 * i, offset)
            struct.pack_into('<Q', self.image, self.slots[name], self.exports[name])
            self.image[offset + 2:offset + 2 + len(name)] = name.encode()
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        w.STATE = Path(temp.name)
        w.k, w.u, w.process, w.write = Mock(), Mock(), Mock(), Mock()
        w.k.GetProcAddress.side_effect = lambda handle, name: self.exports[name.decode()]
        w.base_of = lambda handle: self.base
        w.read = lambda handle, addr, size: bytes(self.image[addr - self.base:addr - self.base + size])

    def test_relocated_imports_restore_their_original_slots(self):
        self.w.k.VirtualAllocEx.return_value = 40000
        state = self.w.on(10, 100)
        self.assertEqual(state['slots'], self.slots)
        self.assertEqual(state['saved'], self.exports)
        self.w.write.reset_mock()
        self.w.off(10)
        restored = {call.args[1]: struct.unpack('<Q', call.args[2])[0] for call in self.w.write.call_args_list}
        self.assertEqual(restored, {self.base + v: self.exports[k] for k, v in self.slots.items()})

    def test_missing_or_replaced_imports_are_refused_before_any_write(self):
        for name in self.names:
            with self.subTest(name=name):
                struct.pack_into('<Q', self.image, self.slots[name], 3)
                with self.assertRaisesRegex(AssertionError, name):
                    self.w.on(10, 100)
                struct.pack_into('<Q', self.image, self.slots[name], self.exports[name])
        struct.pack_into('<Q', self.image, 512, 1 << 63)
        with self.assertRaisesRegex(AssertionError, self.names[0]):
            self.w.on(10, 100)
        self.w.write.assert_not_called()
        self.w.k.VirtualAllocEx.assert_not_called()
        self.assertFalse(self.w.state_file(10).exists())

    def test_previous_state_uses_its_original_fixed_offsets(self):
        state = {'base': self.base, 'saved': self.exports}
        self.w.state_file(10).write_text(json.dumps(state))
        self.w.off(10)
        addresses = {call.args[1] for call in self.w.write.call_args_list}
        self.assertEqual(addresses, {self.base + offset for offset in self.w.IAT.values()})
