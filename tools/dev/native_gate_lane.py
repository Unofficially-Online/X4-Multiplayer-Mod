"""Add an owned native snapshot slot to the released lane runner, in this process only.

The released runner retains admission, locks, launch, process ownership and cleanup.
No release file is edited. Never stages a save in a protected or ordinary profile.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import shutil
import sys
import types

PROFILES = {'45850', '45851', '45853', '45854', '45855', '45856', '45857', '45858', '45859', '45860', '45861', '45862',
            '45863', '45864', '45865', '45866', '45867', '45868', '45869', '45870'}
SLOT = 'save_009'


def digest(path):
    """SHA-256 of a file, read in pieces: hashlib.file_digest came with Python 3.11, a Linux player may have 3.10."""
    sha = hashlib.sha256()
    with path.open('rb') as f:
        while piece := f.read(1 << 20):
            sha.update(piece)
    return sha.hexdigest()


class SnapshotSlot:
    def __init__(self, profile, profile_dir, core):
        self.root, self.core = Path(profile_dir), core
        if profile not in PROFILES or self.root.name != profile or core.is_link(self.root):
            raise ValueError('snapshot requires a disposable lane profile')
        self.directory = self.root/'save'
        core.assert_inside(self.directory, self.root)
        if core.is_link(self.directory):
            raise ValueError('snapshot save directory is linked')
        self.directory.mkdir(exist_ok=True)
        if list(self.directory.glob(SLOT+'*')):
            raise ValueError('snapshot slot already exists; refusing overwrite')
        self.archived = {}

    def stage(self, source):
        source = Path(source).resolve()
        if source.suffixes[-2:] != ['.xml', '.gz']:
            raise ValueError('snapshot must be a native compressed .xml.gz save')
        before = digest(source)
        target = self.directory/(SLOT+'.xml.gz')
        self.core.assert_inside(target, self.root)
        # Exclusive create: never replace a slot that appeared after admission.
        with source.open('rb') as inp, target.open('xb') as out:
            shutil.copyfileobj(inp, out)
        if digest(target) != before or digest(source) != before:
            raise ValueError('snapshot changed during staging')
        return {'sha256': before, 'bytes': target.stat().st_size}

    def collect(self, outdir):
        outdir = Path(outdir)/'native-snapshot'
        outdir.mkdir(exist_ok=True)
        files = []
        for name in (SLOT+'.xml.gz', SLOT+'.xml'):
            source = self.directory/name
            if not source.exists():
                continue
            self.core.assert_inside(source, self.root)
            self.core.check_tree_unlinked(self.directory)
            target = outdir/name
            with source.open('rb') as inp, target.open('xb') as out:
                shutil.copyfileobj(inp, out)
            sha = digest(source)
            if digest(target) != sha:
                raise ValueError('snapshot archive failed verification')
            self.archived[source] = sha
            files.append({'file': name, 'sha256': sha, 'bytes': source.stat().st_size})
        (outdir/'manifest.json').write_text(json.dumps(files, indent=2)+'\n', encoding='utf-8')
        return files

    def restore(self):
        for source, sha in self.archived.items():
            if not source.exists():
                continue
            if digest(source) != sha:
                raise ValueError('owned snapshot changed after collection; preserving it')
            self.core.safe_unlink(source, self.root)
        remaining = list(self.directory.glob(SLOT+'*'))
        if remaining:
            raise ValueError('unarchived snapshot output remains; preserving it')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--lane-tool', type=Path, required=True)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument('--capture-snapshot', action='store_true')
    mode.add_argument('--snapshot-in', type=Path)
    mode.add_argument('--join-session', type=Path, metavar='HANDOFF',
                      help='hot join (reports/LOCKSTEP-HOTJOIN-20261101.txt): a lane run for the joiner of a running session (or of '
                           "native_gate_join_driver.py replay). The handoff (native_gate_join_driver.py) names the join save, staged "
                           'as the snapshot, and the relay: its port, token and the joining slot replace @X4LANE_PORT@, '
                           "@X4LANE_TOKEN@, @X4LANE_SLOT@, @X4LANE_CLIENT(S)@ and the run's config is checked loopback-only "
                           '(as a session client) instead of offline. Only with run')
    p.add_argument('--ssh-host')
    p.add_argument('--ssh-remote-script')
    p.add_argument('--session-token-file', type=Path, metavar='FILE',
                   help='test only (wire crypto W1/W2): the session uses this token (32 hex digits) instead of a fresh one, '
                        'so the credential of each slot (native_gate_crypto.py credential) can be made before the run. Only with session')
    p.add_argument('lane_args', nargs=argparse.REMAINDER)
    args = p.parse_args()
    lane_args = args.lane_args[1:] if args.lane_args[:1] == ['--'] else args.lane_args
    if not lane_args or lane_args[0] not in ('run', 'session'):
        p.error('only run/session are supported')
    if args.capture_snapshot and lane_args[0] != 'run':
        p.error('capture uses exactly one disposable lane')
    handoff = None
    if args.join_session:
        if lane_args[0] != 'run' or args.ssh_host or args.ssh_remote_script:
            p.error('--join-session is a local lane run (one joiner): run, without SSH')
        from native_gate_join_driver import load_handoff, joiner_tokens, HandoffError
        try:
            handoff = load_handoff(args.join_session, verify=True)
        except HandoffError as error:
            p.error(str(error))
        args.snapshot_in = Path(handoff['save'])
    if '--no-repin' in lane_args:
        p.error('snapshot tests require lane profile repinning')
    if lane_args[0] == 'run' and '--repin-profile' not in lane_args:
        lane_args.append('--repin-profile')
    spec = importlib.util.spec_from_file_location('native_snapshot_x4lane', args.lane_tool.resolve())
    lane = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(lane)
    if bool(args.ssh_host)!=bool(args.ssh_remote_script):p.error('both explicit SSH transport arguments are required')
    if args.ssh_host:
        if not args.snapshot_in or lane_args[0]!='session':p.error('SSH transport allowance requires a snapshot session')
        from native_gate_ssh_policy import install
        install(lane,args.ssh_host,args.ssh_remote_script)
    if args.session_token_file:
        if lane_args[0] != 'session':
            p.error('--session-token-file is for session runs')
        fixed = args.session_token_file.read_text(encoding='ascii').strip()
        if not re.fullmatch(r'[0-9a-f]{32}', fixed):
            p.error('--session-token-file must hold 32 lowercase hex digits')
        session_prepare = lane.SessionRun.prepare

        def prepare_with_token(run):
            # The lane tool draws the session token once, in SessionRun.prepare (secrets.token_hex(16)): only that draw
            # is answered with the fixed token, through the lane module's own name for secrets.
            real = lane.secrets
            lane.secrets = types.SimpleNamespace(token_hex=lambda nbytes=None: fixed)
            try:
                session_prepare(run)
            finally:
                lane.secrets = real
        lane.SessionRun.prepare = prepare_with_token
    prepare, collect, restore = lane.Run.prepare, lane.Run.collect, lane.Run.restore

    def prepare_with_snapshot(run):
        if handoff is not None:
            # The joiner talks to the session relay (or the journal replay) on 127.0.0.1 like a session client: the
            # released runner then checks its config loopback-only, and the session's tokens fill the overlay.
            run.network = 'loopback'
            run.extra_tokens = dict(run.extra_tokens, **joiner_tokens(handoff))
            run.result['native_join'] = {'slot': handoff['slot'], 'port': handoff['port'], 'source': handoff.get('source'),
                                         'save_tick': handoff['save_tick'], 'saver': handoff['saver'],
                                         'package_sha': handoff['package_sha'], 'save_sha': handoff['save_sha']}
        prepare(run)
        run.native_snapshot = SnapshotSlot(run.lane.profile, run.lane.profile_dir, lane.core)
        run.result['native_snapshot'] = {'slot': SLOT, 'mode': 'load' if args.snapshot_in else 'capture'}
        if args.snapshot_in:
            config = (run.lane.lab/'ui/config.lua').read_text(encoding='utf-8')
            if 'native_gate_snapshot_sha = "'+digest(args.snapshot_in)+'"' not in config:
                raise ValueError('overlay snapshot identity differs from staged bytes')
            run.result['native_snapshot']['staged'] = run.native_snapshot.stage(args.snapshot_in)
            # Only this run's disposable settings are changed. The snapshot UI
            # loads the reserved slot; the lane retains timeout/PID cleanup.
            settings_path = run.lane.extensions/lane.core.AUTOSTART_ID/'ui/settings.lua'
            settings = settings_path.read_text(encoding='utf-8')
            if 'enabled = true' not in settings:
                raise ValueError('unexpected lane autostart settings')
            settings = settings.replace('enabled = true', 'enabled = false', 1)
            lane.core.safe_write(settings_path, settings, run.lane.dir)
            shutil.copy2(settings_path, run.outdir/'installed/autostart-settings.lua')

    def collect_snapshot(run):
        collect(run)
        slot = getattr(run, 'native_snapshot', None)
        if slot:
            if run.proc is not None and run.proc.poll() is None:
                raise ValueError('cannot collect a live snapshot writer')
            run.result['native_snapshot']['files'] = slot.collect(run.outdir)

    def restore_snapshot(run):
        slot = getattr(run, 'native_snapshot', None)
        if slot:
            if run.proc is not None and run.proc.poll() is None:
                raise ValueError('cannot restore a live snapshot slot')
            slot.restore()
            run.result['native_snapshot']['restored'] = True
        restore(run)

    lane.Run.prepare, lane.Run.collect, lane.Run.restore = prepare_with_snapshot, collect_snapshot, restore_snapshot
    raise SystemExit(lane.main(lane_args))


if __name__ == '__main__':
    main()
