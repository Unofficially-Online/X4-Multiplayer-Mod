""".github/workflows/release.yml, read as text (no YAML library): by hand only, with its inputs checked; pinned actions,
the same Zig as ci.yml, a pinned embeddable Python, no secrets, the gate DLL checked against the tested one's digest
without its build stamp, write access only for the job that makes a DRAFT release (never a published one), and no
expression pasted into a script. Nothing runs on GitHub here."""
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import make_playtest_msi  # noqa: E402

RELEASE = ROOT / '.github' / 'workflows' / 'release.yml'
CI = ROOT / '.github' / 'workflows' / 'ci.yml'

OFFICIAL_ACTION = re.compile(r'actions/[A-Za-z0-9_.-]+@v\d+')                         # GitHub's own, by major tag
PINNED_ACTION = re.compile(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_./-]+)?@[0-9a-f]{40}')   # anyone else's, by commit
JOB_START = re.compile(r'^  ([A-Za-z_][A-Za-z0-9_-]*):\s*$')
RUN_KEY = re.compile(r'^(\s*)(?:-\s+)?run:\s*(.*)$')


def env_values(text, key):
    return re.findall(rf'^\s+{key}:\s*(\S+)\s*$', text, re.MULTILINE)


def jobs(text):
    """{job id: its lines}: the blocks under the top-level 'jobs:' key."""
    lines = text.splitlines()
    start = lines.index('jobs:')
    found = {}
    current = None
    for line in lines[start + 1:]:
        if line and not line.startswith(' ') and not line.startswith('#'):
            break   # the next top-level key
        match = JOB_START.match(line)
        if match:
            current = match.group(1)
            found[current] = []
        elif current:
            found[current].append(line)
    return {name: '\n'.join(body) for name, body in found.items()}


def run_scripts(text):
    """The text of every run: value (one line, or the block under 'run: |')."""
    lines = text.splitlines()
    scripts = []
    for index, line in enumerate(lines):
        match = RUN_KEY.match(line)
        if not match:
            continue
        indent = len(match.group(1))
        value = match.group(2).strip()
        if value not in ('|', '>', '|-', '>-'):
            scripts.append(value)
            continue
        block = []
        for following in lines[index + 1:]:
            if following.strip() and len(following) - len(following.lstrip()) <= indent:
                break
            block.append(following)
        scripts.append('\n'.join(block))
    return scripts


class ReleaseWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = RELEASE.read_text(encoding='utf-8')
        cls.ci = CI.read_text(encoding='utf-8')
        cls.jobs = jobs(cls.text)

    def test_triggers_and_jobs(self):
        # by hand only: no push, tag, schedule or pull request starts a release build
        on = self.text[self.text.index('\non:\n') + 1:self.text.index('\npermissions:\n')]
        self.assertRegex(on, r'\Aon:\n  workflow_dispatch:\n    inputs:\n')
        self.assertEqual(re.findall(r'(?m)^  ([a-z_]+):', on), ['workflow_dispatch'])
        self.assertNotIn('tags:', self.text)
        self.assertEqual(sorted(self.jobs), ['draft', 'kit', 'linux'])
        self.assertIn('runs-on: windows-2022', self.jobs['kit'])
        self.assertIn('needs: [kit, linux]', self.jobs['draft'])
        self.assertIn('if: ${{ inputs.draft_release }}', self.jobs['draft'])

    def test_the_inputs(self):
        on = self.text[self.text.index('\non:\n') + 1:self.text.index('\npermissions:\n')]
        inputs = dict(re.findall(r'(?m)^      ([a-z_]+):\n((?:        .*\n)+)', on))
        self.assertEqual(sorted(inputs), ['draft_release', 'expected_code_digest', 'version'])
        self.assertIn('required: true', inputs['version'])
        self.assertIn('type: string', inputs['version'])
        self.assertIn('required: false', inputs['expected_code_digest'])
        self.assertIn("default: ''", inputs['expected_code_digest'])
        self.assertIn('type: boolean', inputs['draft_release'])
        self.assertIn('default: false', inputs['draft_release'])
        # the inputs reach scripts through env only, and are checked before anything else runs
        kit = self.jobs['kit']
        self.assertIn('X4MP_VERSION: ${{ inputs.version }}', kit)
        self.assertIn('X4MP_EXPECTED_CODE_DIGEST: ${{ inputs.expected_code_digest }}', kit)
        self.assertLess(kit.index('name: Check the inputs'), kit.index('uses: actions/checkout@v4'))

    def test_the_version_check(self):
        """The pwsh pattern (-cnotmatch: case-sensitive) as Python reads it; the installer gets the number without -preN."""
        version = re.search(r"\$env:X4MP_VERSION -cnotmatch '([^']+)'", self.jobs['kit']).group(1)
        strip = re.search(r"\$env:X4MP_VERSION -creplace '([^']+)', ''", self.jobs['kit']).group(1)
        # a hotfix has a fourth field (0.26.5.1); it stays in the installer's version (Apps shows it)
        for good, number in (('0.26.3', '0.26.3'), ('0.26.4-pre1', '0.26.4'), ('1.0.12', '1.0.12'),
                             ('0.26.5.1', '0.26.5.1'), ('0.26.5.1-pre2', '0.26.5.1')):
            self.assertRegex(good, version)
            self.assertEqual(make_playtest_msi.release_version(re.sub(strip, '', good)), number)
        for bad in ('v0.26.3', '0.26', '0.26.3-rc1', '0.26.3-PRE1', '0.26.3-pre', '0.26.3 ', '0.26.3;x', '../0.26.3',
                    '0.26.5.1.2', '0.26.5.', '0.26.5.x', 'v0.26.5.1', '0.26.5-pre1.1'):
            self.assertIsNone(re.search(version, bad), bad)
        digest = re.search(r"\$env:X4MP_EXPECTED_CODE_DIGEST -notmatch '([^']+)'", self.jobs['kit']).group(1)
        self.assertRegex('60e69a5b8199adcb', digest)
        for bad in ('60e69a5b819', '60e69a5b8199adcbx', '60e69a5b 8199adcb'):
            self.assertIsNone(re.search(digest, bad), bad)

    def test_actions_are_official_major_tags_or_pinned_commits(self):
        uses = re.findall(r'^\s*(?:-\s+)?uses:\s*(\S+)', self.text, re.MULTILINE)
        self.assertTrue(uses)
        for action in uses:
            self.assertTrue(OFFICIAL_ACTION.fullmatch(action) or PINNED_ACTION.fullmatch(action), action)

    def test_the_zig_pin_is_ci_s(self):
        for key in ('ZIG_VERSION', 'ZIG_SHA256'):
            release_values = env_values(self.text, key)
            ci_values = env_values(self.ci, key)
            self.assertEqual(len(release_values), 1, key)
            self.assertEqual(release_values, ci_values, key)
        self.assertRegex(env_values(self.text, 'ZIG_SHA256')[0], r'\A[0-9a-f]{64}\Z')
        self.assertIn('if ($hash -ne $env:ZIG_SHA256) { throw', self.text)

    def test_the_embeddable_python_is_pinned_and_checked(self):
        (version,) = env_values(self.text, 'PYTHON_EMBED_VERSION')
        (digest,) = env_values(self.text, 'PYTHON_EMBED_SHA256')
        self.assertRegex(version, r'\A3\.12\.\d+\Z')
        self.assertRegex(digest, r'\A[0-9a-f]{64}\Z')
        self.assertIn('https://www.python.org/ftp/python/$env:PYTHON_EMBED_VERSION/python-$env:PYTHON_EMBED_VERSION-embed-amd64.zip',
                      self.text)
        self.assertIn('if ($hash -ne $env:PYTHON_EMBED_SHA256) { throw', self.text)

    def test_no_secrets_and_write_access_for_the_draft_only(self):
        self.assertEqual(re.findall(r'secrets\.([A-Za-z_][A-Za-z0-9_]*)', self.text), [])
        self.assertRegex(self.text, r'(?m)^permissions:\n  contents: read\n')
        self.assertEqual(self.text.count('contents: write'), 1)
        self.assertNotIn('permissions:', self.jobs['kit'])
        self.assertNotIn('github.token', self.jobs['kit'])
        self.assertRegex(self.jobs['draft'], r'\n    permissions:\n      contents: write\n')
        self.assertIn('GH_TOKEN: ${{ github.token }}', self.jobs['draft'])

    def test_a_draft_release_only(self):
        draft = self.jobs['draft']
        (create,) = re.findall(r'gh release create [^\n]*', draft.replace('\\\n', ' '))   # with its continued lines
        self.assertIn('--draft', create)
        self.assertIn('--target "$X4MP_COMMIT"', create)
        self.assertIn('--notes-file "$notes"', create)
        self.assertIn('X4MP_COMMIT: ${{ needs.kit.outputs.commit }}', draft)
        self.assertIn('notes="docs/release-notes/$X4MP_VERSION.md"', draft)
        # only -preN makes a pre-release: a hotfix X.Y.Z.W is an ordinary release titled with all four fields
        self.assertIn('*-pre*) prerelease=(--prerelease)', draft)
        self.assertIn('title="Silver\'s Multiplayer Mod $X4MP_VERSION"', draft)
        # nothing publishes, edits an existing release, or pushes a tag
        for never in ('--draft=false', 'gh release edit', 'gh release upload', 'gh release delete', 'git push',
                      'git tag', '--latest', 'gh api'):
            self.assertNotIn(never, self.text, never)
        self.assertEqual(self.text.count('gh release create'), 1)
        self.assertLess(draft.index('gh release view "$tag"'), draft.index('gh release create'))
        self.assertLess(draft.index('git ls-remote --exit-code --tags'), draft.index('gh release create'))

    def test_the_linux_package_is_the_installers_kit(self):
        linux = self.jobs['linux']
        self.assertIn('needs: kit', linux)
        self.assertIn('runs-on: ubuntu-24.04', linux)
        self.assertNotIn('permissions:', linux)
        self.assertNotIn('github.token', linux)
        self.assertIn('ref: ${{ needs.kit.outputs.commit }}', linux)
        self.assertIn('X4MP_RELEASE: ${{ needs.kit.outputs.release }}', linux)
        self.assertIn("python-version: '3.10'", linux)   # the oldest Python the package supports (linuxplat.MIN_PYTHON)
        self.assertIn('-p test_linux_proton.py', linux)
        # made ONCE, by the kit job beside the Mac package from the kit the installer is made from (not a second
        # build here); this job checks that very package on Linux
        self.assertNotIn('--kit', linux)
        self.assertIn('name: x4-online-${{ inputs.version }}\n', linux)
        for ext in ('tar.gz', 'run'):
            self.assertIn(f'make_linux_package.py --check "dist/X4-Online-$X4MP_VERSION-linux-proton.{ext}"', linux)
        self.assertEqual(linux.count('--expect-release "$X4MP_RELEASE"'), 2)
        kit = self.jobs['kit']
        make = kit.index('python -B tools/make_linux_package.py --kit $env:X4MP_KIT --version $env:X4MP_VERSION --out dist'
                         ' --run --expect-release $env:X4MP_RELEASE')
        self.assertLess(kit.index('tools/make_mac_package.py --msi $msi'), make)
        self.assertLess(make, kit.index('SHA256SUMS.txt'))   # its sums in the one SHA256SUMS.txt
        self.assertIn('Linux package SHA-256', kit)
        self.assertIn("'test_linux_proton.py'", kit)
        draft = self.jobs['draft']
        self.assertNotIn('-linux-proton\n', draft)   # no second artifact: the kit job's holds every file
        self.assertLess(draft.index('[ -f "$linux.tar.gz" ] && [ -f "$linux.run" ]'), draft.index('gh release create'))
        self.assertIn('"$msi" "$mac" "$linux.tar.gz" "$linux.run"', draft)

    def test_no_expression_is_pasted_into_a_script(self):
        scripts = run_scripts(self.text)
        self.assertGreaterEqual(len(scripts), 6)
        for script in scripts:
            self.assertNotIn('${{', script)

    def test_the_build_steps(self):
        kit = self.jobs['kit']
        builds = [line for line in kit.splitlines() if 'build_native_gate.py' in line and not line.strip().startswith('#')]
        self.assertEqual(len(builds), 1)
        self.assertNotIn('--native-image', builds[0])   # the pinned X4.exe is never on a runner
        self.assertNotIn('--test', builds[0])
        # the master's URL only from the repository variable, and only when it is set
        self.assertIn('X4MP_MASTER: ${{ vars.X4MP_MASTER }}', kit)
        self.assertIn("if ($env:X4MP_MASTER) { $kitArguments += @('--master', $env:X4MP_MASTER) }", kit)
        self.assertEqual(self.text.count('vars.'), 1)
        # the quick tests run before anything is packaged
        tests = kit.index('unittest discover')
        self.assertIn("'test_release_kit*.py', 'test_release_workflow.py', 'test_playtest*.py'", kit)
        self.assertLess(tests, kit.index('build_native_gate.py --zig'))
        self.assertLess(tests, kit.index('python -B tools/make_release_kit.py @kitArguments'))
        self.assertIn("'test_dll_code_digest.py'", kit)
        self.assertIn('--python-embed', kit)
        self.assertIn('tools/make_playtest_msi.py --kit $env:X4MP_KIT --out $msi --version $env:X4MP_MSI_VERSION', kit)
        self.assertIn('$msi = "dist\\X4-Online-$env:X4MP_VERSION-windows.msi"', kit)
        self.assertEqual(kit.count('uses: actions/upload-artifact@v4'), 2)
        self.assertIn('include-hidden-files: true', kit)
        self.assertNotIn('gh release', kit)

    def test_every_release_has_the_mac_package_of_its_own_installer(self):
        """The owner, 11 Dec: every release publishes the Mac (CrossOver) zip beside the MSI, made from that same MSI."""
        kit = self.jobs['kit']
        make = kit.index('python -B tools/make_mac_package.py --msi $msi --out dist')
        self.assertLess(kit.index('tools/make_playtest_msi.py --kit'), make)
        self.assertLess(make, kit.index('SHA256SUMS.txt'))   # its sum in the list
        self.assertIn('$macZip = "dist\\X4-Online-$env:X4MP_VERSION-mac-crossover.zip"', kit)
        self.assertIn('Mac package SHA-256', kit)
        self.assertIn("'test_mac_package.py'", kit)
        draft = self.jobs['draft']
        self.assertIn('mac="dist/X4-Online-$X4MP_VERSION-mac-crossover.zip"', draft)
        (create,) = re.findall(r'gh release create [^\n]*', draft.replace('\\\n', ' '))
        self.assertIn('"$msi" "$mac"', create)
        self.assertLess(draft.index('[ -f "$msi" ] && [ -f "$mac" ]'), draft.index('gh release create'))

    def test_the_dll_is_checked_against_the_tested_one_before_packaging(self):
        kit = self.jobs['kit']
        check = kit.index('python -B tools/dev/dll_code_digest.py --expect $env:X4MP_EXPECTED_CODE_DIGEST $dll')
        self.assertLess(kit.index('build_native_gate.py --zig'), check)
        self.assertLess(check, kit.index('python -B tools/make_release_kit.py @kitArguments'))
        self.assertIn("$dll = '.local\\native-lockstep\\build\\x4lan_gate_64.dll'", kit)
        self.assertIn("'--gate-dll', '.local\\native-lockstep\\build\\x4lan_gate_64.dll'", kit)
        self.assertIn('if ($LASTEXITCODE) { throw "the gate DLL is not the tested code', kit)
        # without a digest the run says so in its summary
        self.assertIn('NOT CHECKED (no expected_code_digest)', kit)
        self.assertIn('$env:X4MP_CODE_CHECK', kit)
        self.assertIn('GITHUB_STEP_SUMMARY', kit)


if __name__ == '__main__':
    unittest.main()
