"""The resync in place (src/lockstep/launcher/inplace.py): synthetic files only, no X4."""
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.launcher import inplace  # noqa: E402


class Proc:
    def __init__(self, code=None):
        self.code = code

    def poll(self):
        return self.code


class SyncTest(unittest.TestCase):
    def test_changed_and_new_files_copied_nothing_removed(self):
        with tempfile.TemporaryDirectory() as tmp:
            staged, live = Path(tmp) / 'staged', Path(tmp) / 'live'
            for root in (staged, live):
                (root / 'md').mkdir(parents=True)
                (root / 'native').mkdir()
                (root / 'content.xml').write_text('same')
                (root / 'native' / 'x4lan_gate_64.dll').write_bytes(b'dll')
            (staged / 'md' / 'refs.xml').write_text('new refs')
            (live / 'md' / 'refs.xml').write_text('old refs')
            (staged / 'md' / 'added.xml').write_text('added')
            (live / 'native' / 'x4lan_gate_64_2.dll').write_bytes(b'dll')
            changed = inplace.sync(staged, live)
            self.assertEqual(sorted(changed), ['md/added.xml', 'md/refs.xml'])
            self.assertEqual((live / 'md' / 'refs.xml').read_text(), 'new refs')
            self.assertTrue((live / 'native' / 'x4lan_gate_64_2.dll').is_file())
            self.assertEqual(inplace.sync(staged, live), [])

    def test_content_xml_or_dll_change_refused(self):
        for rel in ('content.xml', 'native/x4lan_gate_64.dll'):
            with tempfile.TemporaryDirectory() as tmp:
                staged, live = Path(tmp) / 'staged', Path(tmp) / 'live'
                for root, data in ((staged, b'a'), (live, b'b')):
                    (root / rel).parent.mkdir(parents=True, exist_ok=True)
                    (root / rel).write_bytes(data)
                with self.assertRaises(SystemExit):
                    inplace.sync(staged, live)


class MenuArmTest(unittest.TestCase):
    def run_menu(self, rows_after, codes=(None, None), wait_s=10):
        with tempfile.TemporaryDirectory() as tmp:
            dirs = {pid: Path(tmp) / str(pid) for pid in (45855, 45856)}
            for d in dirs.values():
                d.mkdir()
            clients = [(1, 45855, Proc(codes[0])), (2, 45856, Proc(codes[1]))]
            t = {'now': 1000.0, 'sleeps': 0}

            def sleep(_):
                t['sleeps'] += 1
                t['now'] += 1
                for k, pid in ((1, 45855), (2, 45856)):
                    if t['sleeps'] >= rows_after.get(k, 10 ** 9):
                        (dirs[pid] / f'x4ls-c{k}.log').write_text(inplace.AGAIN_ROW + ' 1\n' + inplace.AGAIN_ROW + '\n')
            for k, pid in ((1, 45855), (2, 45856)):
                (dirs[pid] / f'x4ls-c{k}.log').write_text(inplace.AGAIN_ROW + '\n')   # the game before's row
            log = []
            with mock.patch.object(inplace.profile, 'profile_dir', lambda pid, root=None: dirs[pid]), \
                    mock.patch.object(inplace.threading, 'Timer') as timer:
                due = inplace.to_menu_and_arm(clients, log.append, wait_s=wait_s, lead=5, clock=lambda: t['now'], sleep=sleep)
            arm = {pid: (d / inplace.ARM_FILE).read_text() if (d / inplace.ARM_FILE).exists() else None for pid, d in dirs.items()}
            menu = [d for d in dirs.values() if (d / inplace.MENU_FILE).exists()]
            return due, arm, menu, log, timer

    def test_both_ready_common_second(self):
        due, arm, menu, log, timer = self.run_menu({1: 2, 2: 4})
        self.assertIn(due, (1004 + 5, 1005 + 5))   # the clock when the last client is seen ready, plus the lead
        self.assertEqual(set(arm.values()), {f'{due} {inplace.FAR}\n'})
        self.assertEqual(menu, [])   # the menu word is gone once both are there
        timer.return_value.start.assert_called_once()

    def test_one_missing_no_second(self):
        due, arm, menu, log, _ = self.run_menu({1: 2}, wait_s=6)
        self.assertIsNone(due)
        self.assertEqual(set(arm.values()), {None})
        self.assertEqual(menu, [])
        self.assertTrue(any('not at the start menu' in line for line in log))

    def test_x4_exited(self):
        due, arm, _, log, _ = self.run_menu({}, codes=(None, 1))
        self.assertIsNone(due)
        self.assertTrue(any('exited' in line for line in log))


class RelayTest(unittest.TestCase):
    def test_next_session_and_control_carry_over(self):
        sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
        import native_gate_relay as relay
        out = relay.next_session(['relay', '--report', 'r/report.json', '--sessions', '3'], 1)
        self.assertEqual(out[-2:], ['--session-index', '2'])
        self.assertIn(str(Path('r/report-2.json')), out)
        self.assertEqual(relay.CONTROL_DONE, [0])


class ArchiveSavesTest(unittest.TestCase):
    """10 Dec nr5a4: the second resync in one run folder found 'no save' (game 2's desync-t2055 < game 1's desync-t2070)."""
    def test_earlier_game_saves_moved_next_game_save_found(self):
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from test_launcher_rejoin import desync_save
        from lockstep.launcher import rejoin
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            folder = desync_save(run, tick=2070)
            (folder / 'resync-t2070').mkdir()            # the continued session's folder beside the save stays
            (folder / 'resync-t2070' / 'keep.txt').write_text('x')
            origin = folder / 'desync-t2070.xml.gz'
            log = []
            moved = inplace.archive_saves(run, log.append)
            self.assertIn(origin, moved)
            self.assertEqual(moved[origin], run / 'saves' / 'earlier-1' / 'player' / 'desync-t2070.xml.gz')
            self.assertTrue(moved[origin].is_file() and not origin.exists())
            self.assertTrue((folder / 'resync-t2070' / 'keep.txt').is_file())
            self.assertIsNone(rejoin.desync_save(run))   # nothing of game 1 is compared any more
            self.assertIsNone(rejoin.fallback_save(run))
            self.assertEqual(rejoin.origin_entry(moved[origin])['tick'], 2070)   # the origin still reads at its new place
            desync_save(run, tick=2055)                   # game 2's own save, fewer steps
            self.assertEqual(rejoin.desync_save(run)['tick'], 2055)
            again = inplace.archive_saves(run, log.append)   # the third game: earlier-2
            self.assertEqual(set(again.values()), {run / 'saves' / 'earlier-2' / 'player' / n for n in ('desync-t2055.xml.gz', 'desync-t2055.json')})
            self.assertEqual(len(log), 2)

    def test_restart_in_game_2_takes_game_2_saves(self):
        """A /restart in an in-place game 2 (rejoin.newest_save over RUN/saves/c*-t*.json, player/, milestones/): game 2's own
        saves, never game 1's archived ones; before game 2 has one, the save game 2 continued (at its archived place)."""
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from test_launcher_rejoin import desync_save, real_save
        from lockstep.launcher import rejoin
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            saves = run / 'saves'
            for k in (1, 2):                              # game 1's periodic saves, later steps than any of game 2's
                real_save(saves, f'c{k}-t3600', 3600, client=k)
            (saves / 'saves.jsonl').write_text('{}\n')
            origin = desync_save(run, tick=2070) / 'desync-t2070.xml.gz'   # game 1's resync save: game 2 continues it
            moved = inplace.archive_saves(run, print)
            self.assertEqual(moved[saves / 'c1-t3600.json'], saves / 'earlier-1' / 'c1-t3600.json')
            self.assertTrue((saves / 'saves.jsonl').is_file())
            self.assertEqual(rejoin.run_saves(run), [])   # nothing of game 1 is a candidate any more
            entry = rejoin.origin_entry(moved[origin])
            self.assertEqual(rejoin.newest_save(run, entry)['tick'], 2070)   # no save of game 2 yet: what it continued
            real_save(saves, 'c1-t369', 369, client=1)    # game 2's first periodic save
            self.assertEqual(rejoin.newest_save(run, entry)['save'].name, 'c1-t369.xml.gz')
            self.assertEqual(rejoin.fallback_save(run)['save'].name, 'c1-t369.xml.gz')

    def test_no_saves_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(inplace.archive_saves(Path(tmp), print), {})


class InplaceWordsTest(unittest.TestCase):
    """The pages say that X4 stays open while a continued game can load in place (copies left), as before when not."""
    def test_left_line(self):
        tail = 'X4LAN_CONFIG.a = 1\n'
        two = inplace.with_left(tail, 2)
        self.assertEqual(two, tail + 'X4LAN_CONFIG.native_gate_inplace_left = 2\n')
        self.assertEqual(inplace.with_left(two, 1), tail + 'X4LAN_CONFIG.native_gate_inplace_left = 1\n')
        self.assertEqual(inplace.with_left(two, 0), tail)

    def test_restart_words(self):
        from lockstep.launcher import rejoin
        text = rejoin.TEXT['restart'].format(when='19:30')
        self.assertEqual(rejoin.inplace_words(text, False), text)
        self.assertIn('X4 stays open and loads the game again by itself', rejoin.inplace_words(text, True))
        self.assertNotIn('closes', rejoin.inplace_words(text, True))
        told = []
        w = rejoin.Watch('host', Path(tempfile.gettempdir()), 0, log=lambda *_: None, show=told.append)
        w.inplace = True
        w.show('saving', rejoin.TEXT['ending'], True, news=rejoin.TEXT['ending_in_sync'])
        self.assertNotIn('closes', told[0]['text'] + told[0]['news'])


class ProgressTest(unittest.TestCase):
    """10 Dec, the owner during the first in-place resync: 'the ui should say that and not quit x4 as it does now maybe a
    loading bar as well': each step of the change reaches every client's page through RUN/restart-state.lua."""
    def test_state_file_carries_the_step(self):
        from lockstep.launcher import rejoin
        text = rejoin.play_state_text({'phase': 'play', 'inplace': {'step': 'preparing', 'since': 100, 'expect': 75, 'tick': 2060}})
        self.assertIn('inplace={step="preparing",since=100,expect=75,tick=2060}', text)
        self.assertNotIn('inplace', rejoin.play_state_text({'phase': 'play'}))

    def test_watch_progress_keeps_the_last_state(self):
        from lockstep.launcher import rejoin
        shared = []
        w = rejoin.Watch('host', Path(tempfile.gettempdir()), 0, log=lambda *_: None, share=shared.append)
        w.tell_clients('play')
        w.progress('loading', load_at=123)
        self.assertEqual(shared[-1]['phase'], 'play')
        self.assertEqual(shared[-1]['inplace'], {'step': 'loading', 'load_at': 123})
        w.tell_clients('play')   # the next game's watch: no step any more
        self.assertNotIn('inplace', shared[-1])

    def test_expected_seconds(self):
        with tempfile.TemporaryDirectory() as tmp:
            save = Path(tmp) / 's.xml.gz'
            save.write_bytes(b'x' * (40 * 2 ** 20))
            self.assertEqual(inplace.expect_s(save, {}), 56)                     # 40 MB at 1.4 s/MB
            self.assertEqual(inplace.expect_s(save, {'s': 80, 'mb': 20}), 160)  # the last measured one, by size
            self.assertEqual(inplace.expect_s(None, {}), inplace.PREPARE_MIN_S)

    def test_next_game_steps_in_order(self):
        steps = []
        clock = iter(range(1000, 2000, 10)).__next__
        with mock.patch.object(inplace, 'preflight_refusal', return_value=None), \
             mock.patch.object(inplace, 'stage'), \
             mock.patch.object(inplace, 'to_menu_and_arm', side_effect=lambda c, l, on_due=None: on_due(1234) or 1234), \
             mock.patch('lockstep.launcher.rejoin.play_continue', return_value=('ov', 'snap')):
            made = inplace.next_game({'rejoin': {'save': None}}, 'dll', [], {}, 1, 't', 2, {}, print,
                                     step=lambda name, **kw: steps.append((name, kw)), clock=clock)
        self.assertEqual(made, ('ov', 'snap'))
        self.assertEqual([n for n, _ in steps], ['preparing', 'menu', 'loading'])
        self.assertEqual(steps[2][1], {'load_at': 1234})
        self.assertEqual(steps[0][1]['since'], 1000)

    def test_defaults_cap_32_lazy_copies_and_sync_seed_default_on(self):
        import inspect
        self.assertEqual(inplace.DEFAULT_COPIES, 32)
        self.assertIs(inspect.signature(inplace.next_game).parameters['sync_seed'].default, True)
        with tempfile.TemporaryDirectory() as tmp:
            live = Path(tmp) / 'ext'
            (live / 'native').mkdir(parents=True)
            (live / 'native' / 'x4lan_gate_64.dll').write_bytes(b'MZ' + b'\0' * 16)
            found = inplace.ensure_copies(live)
            self.assertEqual([p.name for p in found], ['x4lan_gate_64_2.dll', 'x4lan_gate_64_3.dll'])
            found2 = inplace.ensure_copies(live, played=5)
            self.assertIn('x4lan_gate_64_6.dll', [p.name for p in found2])
            self.assertIn('x4lan_gate_64_7.dll', [p.name for p in found2])
            self.assertEqual(len(found2), 4)
        # sync_seed defaults True and is invoked by next_game when clients are present
        with mock.patch.object(inplace, 'preflight_refusal', return_value=None), \
             mock.patch.object(inplace, 'stage'), \
             mock.patch.object(inplace, 'sync_seeds') as sync_seeds, \
             mock.patch.object(inplace, 'to_menu_and_arm', return_value=1234), \
             mock.patch('lockstep.launcher.rejoin.play_continue', return_value=('ov', 'snap')):
            made = inplace.next_game({'rejoin': {'save': None}}, 'dll', [(1, 45855, Proc())], {1: Path('v')},
                                     1, 't', 2, {}, print)
        self.assertEqual(made, ('ov', 'snap'))
        sync_seeds.assert_called_once()


if __name__ == '__main__':
    unittest.main()
