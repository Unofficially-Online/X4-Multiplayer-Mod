"""The reference scan's fast form (tools/dev/native_gate_refs_fast.py, X4MP_SCAN_FAST): what the continue asks of a scan
(judge, plan, the missions' owners, the active mission, the lines an edit is on) is answered as the line scan answers it, for
the saves of test_native_gate_player_refs and random worlds of pools, cues, scripts and AI scripts, at any block size.
Synthetic saves only."""
import os
import random
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import test_native_gate_player_refs as base
from test_native_gate_player_refs import P, SLOTS, refs, save_text, write
import native_gate_refs_fast as fast


def answers(s, objects):
    """Everything player_refs and the check command take from a Scan."""
    out = {k: getattr(s, k) for k in ('players', 'md', 'ai', 'missions', 'accepted', 'offers', 'boarding', 'md_vars', 'md_vars_line',
                                      'md_end_line', 'list_end_line', 'max_ref', 'line_ending', 'active', 'strings', 'objects')}
    scripts = {'Story_P2': 2, 'A1': 1}
    owners = refs.mission_owners(s, scripts, {'A2'})
    out.update(table=refs.owner_table(s), owners=owners, saved=refs.saved_owners(s, owners), keys=refs.mission_keys(s), active=refs.active_edit(s, owners),
               paths=[refs.cue_path(s, cue) for cue in s.accepted])
    for keep in (s.players[:1] or [None]) + s.players[1:2]:
        removed = {o for o in s.players if o != keep}
        findings, counts = refs.judge(s, objects, removed & set(objects), scripts, keep)
        out[f'judge {keep}'] = (findings, counts)
        try:
            out[f'plan {keep}'] = refs.plan(s, findings, objects, keep)
        except refs.RefsError as error:
            out[f'plan {keep}'] = str(error)
    return out


def world(rng, objects):
    """A save with every kind of holder: nested and cyclic pools, tables under names, groups, library cues, instances,
    AI scripts, missions, an owner table. objects: saved numbers."""
    obj = lambda: rng.choice(objects) if rng.random() < .15 else rng.randrange(0x900000, 0x900100)   # noqa: E731
    out = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<universe>']
    for n, o in enumerate(objects[:3]):
        out += [f'<component class="{"player" if n != 1 else "ship_s"}" macro="m" id="[0x{o:x}]">', '<offer id="x"/>', '</component>']
    out += ['</universe>', '<script lastid="9">', '<refs type="string">'] + [f'<ref id="{i}" string="$Key{i}"/>' for i in range(1, 6)] + ['</refs>']
    ident, pools = 10, {}
    for kind in ('list', 'table', 'group', 'list', 'other'):
        out.append(f'<refs type="{kind}">')
        if kind == 'list' and 'list' not in pools and rng.random() < .8:   # the owner table
            out += ['<ref id="7">', *[f'<value type="cue" value="{c}"/>' for c in range(101, 160, 3)], '</ref>',
                    '<ref id="8">', *[rng.choice(['<value type="integer"/>', '<value type="integer" value="2"/>']) for _ in range(20)], '</ref>']
        for _ in range(rng.randrange(1, 14)):
            ident += 1
            pools.setdefault(kind, []).append(ident)
            body = []
            for _ in range(rng.randrange(0, 5)):
                inner = rng.choice(('list', 'table', 'group'))
                value = rng.choice([f'type="component" value="[0x{obj():x}]"', f'type="{inner}" value="{rng.randrange(10, 60)}"',
                                    f'type="cue" value="{rng.randrange(100, 160)}"', f'type="integer" value="{rng.randrange(0, 4)}"',
                                    'type="integer"'])
                if kind == 'group':
                    body.append(f'<member id="[0x{obj():x}]"/>')
                elif kind == 'table':
                    body += [f'<key type="string" value="{rng.randrange(1, 7)}"/>', f'<value {value}/>']
                else:
                    body.append(f'<value {value}/>')
            out += [f'<ref id="{ident}">', *body, '</ref>'] if body else [f'<ref id="{ident}"/>']
        out.append('</refs>')
    lists = pools['list']
    out += ['</script>', '<md>', '<lastid id="4"/>']
    if rng.random() < .8:
        out += ['<vars>', f'<value name="$X4LAN_Owners" type="list" value="{rng.choice([7, 7, 7, *lists[:1]])}"/>',
                '<value name="$X4LAN_OwnerSlots" type="list" value="8"/>', '</vars>']
    cue = 100

    def cues(depth):
        nonlocal cue
        for _ in range(rng.randrange(1, 4)):
            cue += 1
            attrs = rng.choice(['', f' ref="{rng.randrange(100, 160)}"', f' base="{rng.randrange(100, 160)}"'])
            out.append(f'<cue id="{cue}" name="C{cue % 7}"{attrs} state="{rng.choice(["waiting", "active"])}">')
            out.append(f'<listener object="[0x{obj():x}]"/>')
            if rng.random() < .7:
                out.append('<vars>')
                for v in range(rng.randrange(0, 4)):
                    kind = rng.choice(('component', 'ship', 'list', 'table', 'group', 'operation', 'integer'))
                    value = f'[0x{obj():x}]' if kind in ('component', 'ship', 'operation') else str(rng.randrange(10, 60))
                    out.append(f'<value name="${"Operation" if kind == "operation" else "V%d" % v}" type="{kind}" value="{value}"/>')
                out.append('</vars>')
            if depth < 3 and rng.random() < .5:
                cues(depth + 1)
            out.append('</cue>')
    for n, name in enumerate(('A1', 'Boarding', 'A2', 'Story_P2', 'X4LAN_Own', 'A5', 'Guidance')):
        if rng.random() < .2:
            out.append(f'<script id="{n}" name="{name}Empty"/>')
        out.append(f'<script id="{n + 20}" name="{name}">')
        if rng.random() < .4:
            cue += 1
            out.append(f'<library id="{cue}" name="L{cue}">')
            cues(1)
            out.append('</library>')
        cues(0)
        out.append('</script>')
    out += ['</md>', '<missions>']
    for _ in range(rng.randrange(0, 6)):
        out += [f'<mission id="{rng.randrange(100, cue + 3)}"{rng.choice(["", refs.ACTIVE.decode()])}>', f'<target object="[0x{obj():x}]"/>', '</mission>']
    out += [f'<offer id="{rng.randrange(100, 160)}"/>', '</missions>', '<aidirector>']
    for _ in range(30):
        out += [f'<entity id="[0x{obj():x}]">', f'<script id="3" name="{rng.choice(["order.patrol", refs.ESCORT])}">',
                f'<value name="$target" type="component" value="[0x{obj():x}]"/>', f'<value name="$x" type="component" value="[0x{obj():x}]"/>',
                '</script>', '</entity>']
    out += ['</aidirector>', '<operations>', f'<operation id="[0x{objects[4]:x}]" class="boarding" faction="player">',
            f'<attacker object="[0x{objects[1]:x}]"/>', '</operation>', '</operations>', '</savegame>']
    return '\n'.join(out) + '\n'


class RefsFastTests(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = Path(held.name)

    def same(self, text, objects, how='fast', blocks=(None, 64, 300, 4096)):
        save = write(self.root / 'save.xml.gz', text)
        want = answers(refs.scan(save, objects, fast=False), objects)
        from lockstep.launcher import onecopy
        for block in blocks:
            with self.subTest(block=block), mock.patch.object(onecopy, 'BLOCK', block or onecopy.BLOCK), \
                    mock.patch.object(onecopy, 'READ', 7 if block else onecopy.READ):
                s = refs.scan(save, objects)
                self.assertTrue(s.how.startswith(how), s.how)
                got = answers(s, objects)
                for key in want:
                    self.assertEqual(got[key], want[key], key)
        return want

    def test_the_saves_of_the_reference_tests(self):
        for objects in (refs.objects_of(SLOTS), {}):
            found = self.same(save_text(), objects)
        self.assertTrue(self.same(save_text(), refs.objects_of(SLOTS))['md'])
        self.same(save_text().rstrip('\n'), refs.objects_of(SLOTS))
        self.assertFalse(found['md'])

    def test_random_worlds(self):
        rng, some = random.Random(19), {'md': 0, 'ai': 0, 'missions': 0, 'table': 0}
        numbers = [0x5000 + 16 * n for n in range(8)]
        objects = {numbers[n]: (n // 2 + 1, 'player' if n % 2 == 0 else 'ship') for n in range(6)}
        for turn in range(150):
            with self.subTest(turn=turn):
                found = self.same(world(rng, numbers), objects, blocks=(None, 200))
                for key in some:
                    some[key] += bool(found[key])
        self.assertTrue(all(n > 30 for n in some.values()), some)

    def test_another_shape_is_read_line_by_line(self):
        self.same(save_text().replace('\n', '\r\n'), refs.objects_of(SLOTS), 'line by line (CRLF')
        self.same(save_text().replace('\n<md>', '\n  <md>'), refs.objects_of(SLOTS), 'line by line (an indented')

    def test_the_switch(self):
        self.assertTrue(refs.fast_on({}))
        self.assertFalse(refs.fast_on({refs.FAST_SWITCH: '0'}))
        self.assertFalse(refs.fast_on({refs.SPANS_SWITCH: '0'}))
        save = write(self.root / 'save.xml.gz', save_text())
        with mock.patch.dict(os.environ, {refs.FAST_SWITCH: '0'}):
            self.assertEqual(refs.scan(save, refs.objects_of(SLOTS)).how, 'line by line')
        self.assertTrue(P and base and fast)


if __name__ == '__main__':
    unittest.main()
