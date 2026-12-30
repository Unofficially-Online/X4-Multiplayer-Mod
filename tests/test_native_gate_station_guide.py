"""Use the booth at the guide's stand in a two-transporter office corridor."""
from pathlib import Path
import unittest

from lupa.luajit21 import LuaRuntime

PROBE = Path(__file__).resolve().parents[1] / 'tools' / 'dev' / 'native_gate_probe.lua'


class StationGuide(unittest.TestCase):
    def test_two_booths_and_duplicate_entries_in_the_same_room(self):
        text = PROBE.read_text(encoding="utf-8")
        start = text.index(" tools.transporter_guided=function()")
        handler = text[start:text.index(" tools.foot_figures={}", start)]
        LuaRuntime().execute("""local tools={guide_room={[2]='0xe98c7'},guide_place={},transporters={}}
local slot='2'
@GUIDED@
local near={x=602.725,y=-133.705,z=-1817.491,name='0xe98c7/connection01'}
local far={x=602.716,y=-133.713,z=-1805.393,name='0xe98c7/connection19'}
local other={x=602,y=-134,z=-1817,name='0xe98c70/connection01'}
local function select_one(list)
 tools.transporters[2]=list
 return tools.transporter_guided()
end
assert(not select_one({}))
assert(select_one({other,near})==near)
assert(select_one({near,near})==near)
assert(not select_one({far,near}))
tools.guide_place[2]={x=602,y=-134,z=-1817}
assert(select_one({other,far,near,far,near})==near)
assert(select_one({other,near,far})==near)
tools.guide_place[2].z=-1806
assert(select_one({near,far,other})==far)
local equal={x=far.x,y=far.y,z=far.z,name='0xe98c7/connection20'}
assert(not select_one({far,equal}))
assert(not select_one({other}))
tools.guide_room[2]=nil
assert(not select_one({near,far}))""".replace("@GUIDED@", handler))
