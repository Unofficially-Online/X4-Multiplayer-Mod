"""Plan op embassy_page (tools/dev/native_gate_bot_op_embassy_page.lua): this client's player clicks on the embassy's page.

Mocked: the op runs under LuaJIT through K.script with a page made of the fields X4's own drawing helper keeps (rows with
their data, cells with handlers and properties); which handler a click reaches and what a greyed-out thing answers, not
X4's page itself, which the live games use. The names and texts below are made up."""
import unittest

from mission_bot_harness import base


WORLD = r'''
  env.ReadText=function(page,id) return 'T'..page..'-'..id end
  env.OpenMenu=function(name,param) note('open:'..name..':'..tostring(param[3])) end
  env.GetDiplomaticActionTargetParameters=function(id) return id=='talk' and {{name='station',type='object'}} or {{name='a',type='faction'}} end
  local function button(id,off,name) return {type='button',colspan=1,properties={active=not off,text={text='T1001-'..id},icon={icon=''}},
    handlers={onClick=function() note('press:'..(name or id)) end}} end
  local function answer(at,off) return {type='button',colspan=2,properties={active=not off,text={text='Answer'},icon={icon='menu_radio_button_off'}},
    handlers={onClick=function() note('answer:'..at) end}} end
  local function drop(name,off,options) return {type='dropdown',properties={active=not off,options=options},
    handlers={onDropDownConfirmed=function(_,id) note('drop:'..name..':'..tostring(id)) end}} end
  function frame(...) return {content={{type='table',rows={{...}}}}} end
  PAGE={name='DiplomacyMenu',shown=true,mode='embassy',agents={1,2},
    actiontable={id=77,rows={{index=1},{index=4,rowdata={type='action',id='talk'}},{index=5,rowdata={type='action',id='talk',operationid=9ULL}}}},
    agenttable={id=78,rows={{index=2,rowdata={type='agent',id=1}},{index=3,rowdata={type='agent',id=2}}}}}
  PAGE.onRowChanged=function(row,data,tbl,modified,input)
    note('row:'..row..':'..tostring(data.id)..':'..tostring(data.operationid~=nil)..':'..tbl..':'..tostring(PAGE.lastactivetable==tbl)..':'..input) end
  local function tab(mode,icon) return {type='button',colspan=1,properties={active=true,icon={icon=icon}},
    handlers={onClick=function() note('tab:'..mode);PAGE.mode=mode end}} end
  function bar(...) PAGE.mainFrame=frame(tab('factions','mapst_factionrelation'),...) end
  TABS={tab('agents','mapst_agent'),tab('embassy','mapst_embassyaction'),tab('event','mapst_events')}
  bar(unpack(TABS))
  PAGE.onCloseElement=function(why) note('close:'..why) end
  PAGE.buttonSelectObject=function(id,i,target) note('goal:'..id..':'..i..':'..target.name) end
  MAPS={name='MapMenu',mode='diplomaticactionparam_object',FITS=true}
  MAPS.checkForDiplomaticActionParamObject=function(id) return MAPS.FITS and id~=MAPS.UNFIT end
  MAPS.buttonSelectHandler=function() note('map:'..MAPS.contextMenuMode..':'..tostring(MAPS.contextMenuData.component)) end
  env.ConvertStringTo64Bit=function(text) return text end
  tools={env=env,C=C,menu=function(name) return name=='DiplomacyMenu' and PAGE or name=='MapMenu' and MAPS or nil end,
    saved_id=function(id) return id..'ULL' end,
    ffi={cdef=function() end,new=function() return {} end}}
  OWNED={teal={'300','41','42'},blue={}}
  local function listed(rows) return function() return #rows end,function(list) for i,id in ipairs(rows) do list[i-1]=id..'ULL' end return #rows end end
  C.GetNumAllFactionStations=function(faction) return #OWNED[faction] end
  C.GetAllFactionStations=function(list,n,faction) local _,fill=listed(OWNED[faction]);return fill(list) end
  C.GetNumHQs=function(faction) return faction=='teal' and 1 or 0 end
  C.GetHQs=function(list,n,faction) list[0]='42ULL';return 1 end
  env.GetNPCs=function(station) return station=='42' and {'cook','envoy'} or {'cook'} end
  env.GetComponentData=function(person,what) return what=='typestring' and (person=='envoy' and 'agent' or 'trader') or what=='name' and 'The '..person or nil end
  ANSWERS={[1]={'T1-1 now',true},[4]={'where is Bo T2',false}}
  env.GetDialogOption=function(place) local a=ANSWERS[place] or {};return a[1],a[2] end
  env.SelectDialogOption=function(place) note('say:'..place) end
  env.StartConversationFromMenu=function(talk,person) note('talk:'..talk..':'..person) end
  PARTS={button=button,answer=answer,drop=drop}
  function click(...)
    local by=X4LAN_UI_REPLAY_CORE.script({{1,'embassy_page',...}},0,tools)
    return by[1][1].call()
  end
'''


class EmbassyPageTests(unittest.TestCase):

    def setUp(self):
        self.lua, self.g = base.lua_client()
        self.lua.execute(WORLD)

    def click(self, args):
        return self.lua.eval('click(%s)' % args)

    def calls(self):
        return base.values(self.g.calls)

    def test_the_op_is_a_players_call_not_a_fixture(self):
        self.lua.execute("by=X4LAN_UI_REPLAY_CORE.script({{5,'embassy_page','look'}},0,tools)")
        self.assertIsNone(self.lua.eval('by[5][1].canonical'))
        self.assertIsNone(self.lua.eval('by[5][1].scoped'))

    def test_a_closed_page_is_opened_on_its_first_tab_and_takes_no_click(self):
        self.lua.execute('PAGE.shown=false')
        self.assertEqual(self.click("'row','talk'"), 'no_page')
        self.assertEqual(self.click("'open','agents'"), 'opened')
        self.lua.execute('PAGE.shown=true')
        self.assertEqual(self.click("'open','agents'"), 'clicked tab agents')
        self.assertEqual(self.calls(), ['open:DiplomacyMenu:nil', 'tab:agents'])

    def test_an_open_page_changes_its_tab_once(self):
        self.click("'open','agents'")
        self.click("'open','agents'")
        self.assertEqual(self.calls(), ['tab:agents'])

    def test_a_tab_that_x4_does_not_draw_for_this_player_is_not_clicked(self):
        self.lua.execute("PAGE.mode='factions';bar()")
        self.assertEqual(self.click("'open','embassy'"), 'no_tab embassy tabs=none')
        self.assertIn(' tabs=none ', self.click("'look'"))
        self.lua.execute('bar(TABS[1],TABS[2])')
        self.assertEqual(self.click("'open','event'"), 'no_tab event tabs=agents,embassy')
        self.lua.execute('TABS[2].properties.active=false')
        self.assertEqual(self.click("'open','embassy'"), 'off tab embassy')
        self.assertEqual(self.calls(), [])

    def test_a_row_is_clicked_with_the_mouse_on_the_list_in_use(self):
        self.assertEqual(self.click("'row','talk'"), 'clicked row talk window=nil')
        self.click("'row','talk','running'")
        self.lua.execute("PAGE.mode='agents'")
        self.click("'row',2")
        self.assertEqual(self.calls(), ['row:4:talk:false:77:true:mouse', 'row:5:talk:true:77:true:mouse', 'row:3:2:false:78:true:mouse'])
        self.assertEqual(self.click("'row',3"), 'no_row rows=2')

    def test_a_drop_down_gives_the_choice_a_person_can_make(self):
        self.lua.execute("PAGE.contextFrame=frame(PARTS.drop('ship',false,{{id='none'},{id='11',active=false},{id='12'},{id='13'}}),PARTS.drop('gift',true,{{id='x'}}))")
        self.assertEqual(self.click("'drop',1,2"), 'clicked choice 13')
        self.assertEqual(self.click("'drop',1,'none'"), 'clicked choice none')
        self.assertEqual(self.click("'drop',1,'11'"), 'off 11')
        self.assertEqual(self.click("'drop',2,1"), 'off x')
        self.assertEqual(self.click("'drop',1,3"), 'no_choice none,off:11,12,13')
        self.assertEqual(self.click("'drop',3,1"), 'no_drop drops=2')
        self.assertEqual(self.calls(), ['drop:ship:13', 'drop:ship:none'])

    def test_a_button_is_found_by_its_text_and_a_question_window_comes_first(self):
        self.lua.execute("PAGE.contextFrame=frame(PARTS.button(12831),PARTS.button(2670))")
        self.assertEqual(self.click("'press','start'"), 'clicked start')
        self.assertEqual(self.click("'press','abort'"), 'no_button abort')
        self.lua.execute("PAGE.userQuestionMode='userquestion';PAGE.userQuestionFrame=frame(PARTS.button(2821,false,'yes'),PARTS.button(64))")
        self.assertEqual(self.click("'press','start'"), 'no_button start')
        self.assertEqual(self.click("'press','yes'"), 'clicked yes')
        self.assertEqual(self.calls(), ['press:12831', 'press:yes'])

    def test_a_greyed_out_button_is_not_pressed(self):
        self.lua.execute("PAGE.contextFrame=frame(PARTS.button(12831,true))")
        self.assertEqual(self.click("'press','start'"), 'off start')
        self.assertEqual(self.calls(), [])

    def test_an_event_is_answered_by_the_place_of_the_answer(self):
        self.lua.execute("PAGE.contextFrame=frame(PARTS.button(2670),PARTS.answer(1),PARTS.answer(2,true))")
        self.assertEqual(self.click("'answer',1"), 'no_window')
        self.lua.execute("PAGE.contextMenuMode='event'")
        self.assertEqual(self.click("'answer',1"), 'clicked answer 1 of 2')
        self.assertEqual(self.click("'answer',2"), 'off answer 2 of 2')
        self.assertEqual(self.calls(), ['answer:1'])

    def test_the_goal_is_chosen_on_the_map_and_only_one_that_fits(self):
        self.assertEqual(self.click("'goal'"), 'no_window')
        self.lua.execute("PAGE.contextMenuMode='actionconfig';PAGE.contextMenuData={id='talk'}")
        self.assertEqual(self.click("'goal'"), 'clicked goal 1')
        self.assertEqual(self.click("'goal_on_map','41'"), 'clicked goal 41')
        self.lua.execute('MAPS.FITS=false')
        self.assertEqual(self.click("'goal_on_map','42'"), 'off 42')
        self.assertEqual(self.calls(), ['goal:talk:1:station', 'map:select:41'])
        self.assertEqual(self.click("'goal_on_map',{'hq','blue'}"), 'no_station')
        self.lua.execute("MAPS.mode='other'")
        self.assertEqual(self.click("'goal_on_map','41'"), 'no_page')

    def test_a_goal_by_its_faction_is_the_headquarters_or_the_first_station_that_fits(self):
        self.lua.execute("MAPS.UNFIT='41'")
        self.assertEqual(self.click("'goal_on_map',{'hq','teal'}"), 'clicked goal 42')
        self.assertEqual(self.click("'goal_on_map',{'any','teal'}"), 'clicked goal 42')
        self.lua.execute("MAPS.UNFIT=nil")
        self.assertEqual(self.click("'goal_on_map',{'any','teal'}"), 'clicked goal 41')
        self.assertEqual(self.calls(), ['map:select:42', 'map:select:42', 'map:select:41'])

    def test_the_talk_finds_the_factions_agent_without_the_page(self):
        self.lua.execute('PAGE.shown=false')
        self.assertEqual(self.click("'talk','teal'"), 'talks envoy station=42')
        self.assertEqual(self.click("'talk','blue'"), 'no_agent stations=0 people=0')
        self.assertEqual(self.calls(), ['talk:default:envoy'])

    def test_the_talk_finds_a_person_by_name(self):
        self.lua.execute('PAGE.shown=false')
        self.assertEqual(self.click("'talk','teal','The envoy'"), 'talks envoy station=42')
        self.assertEqual(self.click("'talk','teal','The guest'"), 'no_agent stations=3 people=4')
        self.assertEqual(self.click("'talk',{'blue','teal'},'The envoy'"), 'talks envoy station=42')
        self.assertEqual(self.click("'talk','teal','type:agent'"), 'talks envoy station=42')
        self.assertEqual(self.click("'talk','teal','type:clown'"), 'no_agent stations=3 people=4')
        self.assertEqual(self.calls(), ['talk:default:envoy'] * 3)

    def test_an_answer_is_said_by_its_text_wherever_it_stands(self):
        self.lua.execute("PAGE.shown=false;env.ReadText=function(page,id) return ({[1]='T1-1',[2]='where is %1 T2',[3]='T3',[4]='T1-1 $FEE$'})[page] end")
        self.assertEqual(self.click("'say',1,1"), 'clicked said 1')
        self.assertEqual(self.click("'say',2,1"), 'off 4')
        self.assertEqual(self.click("'say',3,1"), 'no_answer shown=2')
        self.assertEqual(self.click("'say',4,1"), 'clicked said 1')         # a price the script puts in
        self.lua.execute('ANSWERS[4][2]=true')
        self.assertEqual(self.click("'say',2,1"), 'clicked said 4')
        self.assertEqual(self.calls(), ['say:1', 'say:1', 'say:4'])

    def test_the_look_reads_and_clicks_nothing(self):
        self.lua.execute("PAGE.contextFrame=frame(PARTS.button(12831,true),PARTS.drop('ship',false,{}))")
        self.assertEqual(self.click("'look'"), 'shown=true tab=embassy window=nil question=none agents=2 tabs=agents,embassy,event drops=1 buttons=off:T1001-12831')
        self.assertEqual(self.calls(), [])


if __name__ == '__main__':
    unittest.main()
