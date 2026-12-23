"""X4's restricted Lua functions and our wrappers (9 Dec, 0.26.5-pre1: the player information menu opened half on the host and
its onUpdate failed every frame).

X4 checks a restricted function's callers frame by frame (Lua::RegisteredFunctionWrapper: lua_getstack 1..n, every Lua frame
must come from one of the game's own files) and answers nil with "called from non-verified source" otherwise. A frame of this
extension under a stock menu function therefore broke the stock code that indexes the answer (OnlineGetUserItems in the player
information's empire and inventory pages). Covered here under LuaJIT with that check emulated by debug.getinfo, which walks
the same frames as lua_getstack (a tail call leaves no frame of its caller, in both): the faction view's wrapper in coop and
for slot 1 (a tail call), the open view for a slot with its own faction (the cover's answer), the cover itself, and the
inventory scope around the inventory page's Craft (the redraw left to the menu's own refresh field). Synthetic: the real
check runs in X4 only."""
from pathlib import Path
import sys
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
import test_native_gate_ui_replay as uirep  # noqa: E402
import test_native_gate_ui_faction as faction  # noqa: E402
import test_native_gate_ui_inventory as inventory  # noqa: E402

EXTENSION = '@./extensions/x4_lan_lab/ui/'
# The check as X4 makes it, for a function the stock menus call as a global (here a Lua stand-in: level 1 is itself).
X4_CHECK = r'''
  REFUSED={}
  function x4_restricted(name,answer)
    return function(...)
      for at=2,200 do
        local info=debug.getinfo(at,'S')
        if not info then break end
        if info.what~='C' and info.source:find('x4_lan_lab',1,true) then REFUSED[#REFUSED+1]=name;return nil end
      end
      return answer(...)
    end
  end
  env.OnlineGetUserItems=x4_restricted('OnlineGetUserItems',function() return {venture_item=true} end)
  env.getElapsedTime=function() return 100 end
'''


def runtime(stack=False):
    """The replay core (and the inventory core) loaded as X4 loads them, from the extension's folder; the harnesses of the
    replay, faction and inventory tests; X4's check. stack: the debug library is there for the cover's own look."""
    lua = LuaRuntime(unpack_returned_tuples=True)
    g = lua.globals()
    g.CORE_TEXT, g.INVENTORY_TEXT = uirep.CORE, inventory.CORE
    lua.execute(f"assert(loadstring(CORE_TEXT,'{EXTENSION}native_gate_ui_replay_core.lua'))()")
    lua.execute(uirep.HARNESS)
    lua.execute(f"assert(loadstring(INVENTORY_TEXT,'{EXTENSION}native_gate_ui_inventory_core.lua'))()")
    lua.execute(X4_CHECK)
    if stack:
        lua.execute('env.debug=debug')
    return lua, g


def values(table):
    return list(table.values()) if table is not None else []


# The player information menu as the stock one reads the venture items: its show (empire page) and its redraw
# (inventory page) index the answer at once.
INFO = r'''
  shown={}
  INFO={name='PlayerInfoMenu'}
  function INFO.onShowMenu() local items=env.OnlineGetUserItems();shown[#shown+1]='show:'..tostring(items.venture_item);INFO.mainFrame={} end
  function INFO.refreshInfoFrame() local items=env.OnlineGetUserItems();shown[#shown+1]='refresh:'..tostring(items.venture_item) end
  function INFO.onUpdate() if not INFO.mainFrame then error('mainFrame') end end
'''


class FactionViewTests(unittest.TestCase):
    PRELUDE = INFO + r'''
      VIEW_DEPTH=0
      gate.ui_faction_view=function(on)
        if on==1 then if VIEW_DEPTH>0 then return 2 end;if VIEW_RESULT then return VIEW_RESULT end;VIEW_DEPTH=1;return 1 end
        VIEW_DEPTH=0;return 1
      end
      env.Helper={getBlackLists=function() end,getFightRules=function() end,updateTradeRules=function() end}
      function view_session(slot)
        return X4LAN_UI_REPLAY_CORE.session({gate=gate,env=env,log=log,mask=1+32768,slot_ships=function() return SLOT_SHIPS end,own_slot=slot,
          slots=8,menus=function() return {INFO} end})
      end
    '''

    def show(self, slot, view_result, stack):
        lua, g = runtime(stack)
        lua.execute(faction.WORLD)
        lua.execute(self.PRELUDE)
        lua.execute(f"VIEW_RESULT={view_result};S=view_session({slot});S.frame(10)")
        self.assertIn('UI_FACTION_VIEW_WRAPPED table=PlayerInfoMenu functions=3', values(g.logs))
        lua.execute("ok,why=pcall(INFO.onShowMenu);ok2=pcall(INFO.onUpdate);ok3=pcall(INFO.refreshInfoFrame)")
        return lua, g

    def test_coop_and_slot_1_the_stock_functions_run_with_no_frame_of_ours(self):
        """The view is not needed (0: coop, slot 1; -1: refused): the wrapper calls the stock function as a tail call, so
        X4 sees the stock frames alone and answers (the venture items: true) - with or without the debug library."""
        for slot in (1, 3, 8):
            for result in ('0', '-1'):
                for stack in (False, True):
                    lua, g = self.show(slot, result, stack)
                    self.assertTrue(g.ok, (slot, result, stack, g.why))
                    self.assertTrue(g.ok2 and g.ok3)
                    self.assertEqual(values(g.shown), ['show:true', 'refresh:true'])
                    self.assertEqual(values(g.REFUSED), [])

    def test_an_open_view_answers_for_x4s_refused_function(self):
        """A slot with its own faction (the view opens: 1): a frame of ours stays to close the view, so the restricted
        function answers the cover's value (no venture items) instead of nil: the menu opens whole, its onUpdate runs."""
        for slot in (3, 8):
            for stack in (False, True):
                lua, g = self.show(slot, 'nil', stack)
                self.assertTrue(g.ok, (slot, stack, g.why))
                self.assertTrue(g.ok2 and g.ok3)
                self.assertEqual(values(g.shown), ['show:nil', 'refresh:nil'])
                self.assertEqual(values(g.REFUSED), [])
                self.assertEqual(g.VIEW_DEPTH, 0)                          # closed after each call
                self.assertIsNone(lua.eval('env.X4LAN_RESTRICTED_INSIDE'))   # and the cover's mark taken off


class CoverTests(unittest.TestCase):
    def test_the_cover_passes_stock_calls_through_and_answers_under_our_frames(self):
        lua, g = runtime(stack=True)
        lua.execute(faction.WORLD)
        lua.execute("S=faction_session(1)")
        logs = values(g.logs)
        self.assertIn('UI_RESTRICTED_COVER functions=1 stack=true', logs)
        # a stock caller: X4's function as a tail call, verified as before
        lua.execute("stock=function() return env.OnlineGetUserItems() end;a=stock()")
        self.assertTrue(g.a.venture_item)
        # a frame of the extension under the stock caller: the cover's answer, one row
        lua.execute(f"ours=assert(loadstring('local f=...;local r=f();return r','{EXTENSION}other.lua'));b=ours(stock);c=ours(stock)")
        self.assertEqual(list(g.b.keys()), [])
        self.assertEqual(values(g.REFUSED), [])
        self.assertEqual(sum('UI_RESTRICTED_COVERED name=OnlineGetUserItems' in row for row in values(g.logs)), 1)
        # once per Lua state: a second session wraps nothing again
        lua.execute("S2=faction_session(2);d=stock()")
        self.assertTrue(g.d.venture_item)
        self.assertEqual(sum('UI_RESTRICTED_COVER ' in row for row in values(g.logs)), 1)

    def test_without_the_debug_library_stock_calls_are_unchanged(self):
        lua, g = runtime(stack=False)
        lua.execute(faction.WORLD)
        lua.execute("S=faction_session(1);a=(function() return env.OnlineGetUserItems() end)()")
        self.assertTrue(g.a.venture_item)
        self.assertIn('UI_RESTRICTED_COVER functions=1 stack=false', values(g.logs))


class InventoryScopeTests(unittest.TestCase):
    def test_the_inventory_pages_craft_redraws_by_the_menus_own_refresh(self):
        """The Craft button of the inventory page ends with the stock redraw, which reads the venture items: inside the
        scope (a frame of ours) X4 refused them and the click failed whole (no event). The redraw is left to the menu's own
        refresh field now; the click is one event as before, for slots 1, 3 and 8."""
        for slot in (1, 3, 8):
            for stack in (False, True):
                lua, g = runtime(stack)
                lua.execute(inventory.WORLD)
                lua.execute(r'''
                  local info=menu('PlayerInfoMenu');local craft=info.buttonInventoryCraft
                  info.buttonInventoryCraft=function() local r=craft();info.refreshInfoFrame();return r end
                  info.refreshInfoFrame=function() local items=env.OnlineGetUserItems();drawn=tostring(items.venture_item) end
                  stock_refresh=info.refreshInfoFrame''')
                events = inventory.click(lua, g, slot, "CRAFT={'gadget',1};RESULT=menu('PlayerInfoMenu').buttonInventoryCraft()")
                logs = values(g.logs)
                self.assertFalse([row for row in logs if 'UI_INVENTORY_SCOPE_ERROR' in row], (slot, stack))
                self.assertEqual(g.RESULT, 'crafted')
                self.assertEqual([op for op, _ in events], [0x90])
                self.assertEqual(values(g.REFUSED), [])
                self.assertIsNone(g.drawn)                                      # not drawn inside the scope
                self.assertEqual(lua.eval("menu('PlayerInfoMenu').refresh"), 99)   # its onUpdate draws it next frame
                self.assertTrue(lua.eval("menu('PlayerInfoMenu').refreshInfoFrame==stock_refresh"))
                self.assertIsNone(lua.eval('env.X4LAN_RESTRICTED_INSIDE'))
                lua.execute("menu('PlayerInfoMenu').refreshInfoFrame()")      # the stock onUpdate's call: no frame of ours
                self.assertEqual(g.drawn, 'true')



# ---- Every wrapper module against X4's check (9 Dec audit of all menus) ----
# The stock functions here do what the stock ones under our wrappers do (an audit of 9.00's UI scripts: the player
# information's empire and inventory pages, the map's crew tab, property list and drop wares, the interact menu's "drop
# inventory", the station configuration's venture modules): they index OnlineGetUserItems, count with
# OnlineGetUserItemAmount and walk GetVentureOutcomes. Each module arms itself as in a session; then every function it put
# on a menu or on Helper is called. A wrapper that keeps a frame of ours under the stock function without K.held is
# refused by the emulated check (REFUSED) and fails the test, for every module listed here and any wrapper added to them.
ALL_MENUS = r"""
  env.OnlineGetUserItemAmount=x4_restricted('OnlineGetUserItemAmount',function() return 2 end)
  env.GetVentureOutcomes=x4_restricted('GetVentureOutcomes',function() return {} end)
  local clock=50
  env.GetCurRealTime=function() clock=clock+1;return clock end   -- the drag's slider rests run when their time is up
  env.OpenMenu=function(name) return env.OnlineGetUserItems().venture_item end   -- as if X4 opened the next menu at once
  CALLED={};ORIGINAL={}
  function stock(name)
    local f=function(...)
      local items=env.OnlineGetUserItems();local _=items.venture_item
      local amount=env.OnlineGetUserItemAmount('ware')+1
      local _=next(env.GetVentureOutcomes())
      CALLED[#CALLED+1]=name
      return true
    end
    ORIGINAL[f]=name
    return f
  end
  function stock_menu(name,fields)
    local m={name=name,shown=true}
    for _,f in ipairs(fields) do m[f]=stock(name..'.'..f) end
    return m
  end
  MAP=stock_menu('MapMenu',{'onUpdate','onRenderTargetMouseUp','cleanup','setupInfoSubmenuRows','setupCrewInfoSubmenuRows',
    'setupLoadoutInfoSubmenuRows','createOrderQueue','createStandingOrdersMenu','plotCourse','buttonNewOrder',
    'copyDefaultOrderForPlanning','buttonDefaultOrderConfirm','buttonDefaultOrderDiscard','refreshInfoFrame2','buttonBuyPlot',
    'buttonSellShips','selectCV','slidercellStorageWarePriceOverride','dropdownBuildRule'})
  MAP.searchTableMode='info'
  INTERACT=stock_menu('InteractMenu',{'insertInteractionContent','prepareActions','plotCourse','buttonPerformPlayerAction','buttonComm',
    'buttonInfo','buttonDeployToStation'})
  CRAFT=stock_menu('CraftingMenu',{'onUpdate','refreshInfoFrame','buttonInventoryCraft'})
  STATION=stock_menu('StationConfigurationMenu',{'buttonConfirmMoney','buttonSetMoneyToEstimate','buttonBuyPlot','buttonConfirm','buttonCancelTrade','dropdownBuildRule'})
  SHIPCONF=stock_menu('ShipConfigurationMenu',{'buttonConfirm','buttonInstallMod'})
  OVERVIEW=stock_menu('StationOverviewMenu',{'updateExpandedNode','display','setupFlowchartData'})
  ALL={MAP,INTERACT,CRAFT,STATION,SHIPCONF,OVERVIEW}
  env.Helper={getInputMouseOverText=function() return '' end}
  for _,f in ipairs({'closeMenuAndOpenNewMenu','closeMenu','buttonCancelTrade','getBlackLists','getFightRules','updateTradeRules'}) do
    env.Helper[f]=stock('Helper.'..f)
  end
  function menus() return ALL end
  function arm_all(slot)
    local K=X4LAN_UI_REPLAY_CORE
    K.cover_restricted(env,log)   -- as K.session does (no debug library: X4's UI has none)
    local O=K.other_ship_menus{env=env,menus=menus,log=log,other=function(id) if id==900 then return slot==1 and 2 or 1 end end}
    O.wrap()
    local CM=K.course_menus{env=env,menus=menus,gate={tempzone_local_course=function() return 0,0 end},log=log};CM.wrap()
    local P=K.order_page{env=env,C={GetPlannedDefaultOrder=function() return false end},menus=menus,log=log,wait=function() return nil end}
    P.wrap()
    local D=K.order_drag{env=env,C={},menus=menus,log=log,natives={}};D.wrap()
    K.docked_menu(env,{present=function() return false end,own=function() return true end,log=log})
    local U=X4LAN_UI_MENUS.session{env=env,gate={ui_replay_local=function() return 1 end},log=log,own_slot=slot,catchup=true,
      menus=menus,replaying=function() return false end}
    U.frame(10);U.due=true;U.frame(11)   -- the catch-up's own wrappers (the map's, the crafting menu's)
    B=new_build_guarded(slot)
    B.frame(40)
    return U
  end
  function call_all()
    local wrapped={}
    local tables={env.Helper}
    for _,m in ipairs(ALL) do tables[#tables+1]=m end
    local todo={}
    for _,t in ipairs(tables) do
      for name,f in pairs(t) do
        if type(f)=='function' and not ORIGINAL[f] and name~='getInputMouseOverText' then todo[#todo+1]={t,name} end
      end
    end
    table.sort(todo,function(a,b) return (a[1].name or 'Helper')..'.'..a[2]>(b[1].name or 'Helper')..'.'..b[2] end)
    for pass=1,2 do   -- twice: what a wrapper defers (the drag's slider) runs in the second pass
      for _,entry in ipairs(todo) do
        local t,name=entry[1],entry[2]
        local f=t[name]
        if pass==1 then wrapped[#wrapped+1]=(t.name or 'Helper')..'.'..name end
        if t==MAP and (name=='onUpdate') then MAP.orderdrag={isclick=true} end
        local ok,why=pcall(f,t==env.Helper and MAP or 'left',nil,'left')
        MAP.orderdrag=nil
        if not ok then ERRORS[#ERRORS+1]=(t.name or 'Helper')..'.'..name..': '..tostring(why) end
      end
    end
    table.sort(wrapped)
    return wrapped
  end
  ERRORS={}
"""
BUILD_GATE = r"""
  build_added={};lua_done={};notices={}
  gate.ui_replay_local=function() return 1 end
  gate.ui_build_add=function(id,hex) build_added[#build_added+1]=id;return 1 end
  gate.ui_build_flush=function() return 1 end
  gate.ui_build_frame=function(t) return 'UIBUILD_1:'..t..':0:0' end
  gate.ui_build_refusals=function() return nil end
  gate.ui_build_status=function() return 'ui_build=armed' end
  env.TransferPlayerMoneyTo=function() end
  env.GetPlayerMoney=function() return 10000 end
  function new_build_guarded(slot)
    local R=new_session({mask=4096+8192+4})
    return X4LAN_UI_BUILD_CORE.session{gate=gate,C=C,env=env,log=log,mask=4096+8192+4,replay=R,own_slot=1,
      notify=function(text) notices[#notices+1]=text end,menus=menus,present=function() return false end}
  end
"""
BUILD_CORE = (ROOT/'tools/dev/native_gate_ui_build_core.lua').read_text(encoding='utf-8')
# What the modules wrap today (a module that stops wrapping one of them, or a new wrapper, shows here first).
WRAPPED = {'Helper.closeMenu', 'Helper.closeMenuAndOpenNewMenu', 'InteractMenu.buttonDeployToStation',
           'InteractMenu.insertInteractionContent', 'InteractMenu.plotCourse', 'InteractMenu.prepareActions',
           'MapMenu.buttonBuyPlot', 'MapMenu.buttonDefaultOrderConfirm', 'MapMenu.buttonDefaultOrderDiscard',
           'MapMenu.buttonNewOrder', 'MapMenu.buttonSellShips', 'MapMenu.cleanup', 'MapMenu.copyDefaultOrderForPlanning',
           'MapMenu.createOrderQueue', 'MapMenu.createStandingOrdersMenu', 'MapMenu.dropdownBuildRule', 'MapMenu.onRenderTargetMouseUp', 'MapMenu.onUpdate',
           'MapMenu.plotCourse', 'MapMenu.selectCV', 'MapMenu.setupCrewInfoSubmenuRows', 'MapMenu.setupInfoSubmenuRows',
           'MapMenu.setupLoadoutInfoSubmenuRows', 'MapMenu.slidercellStorageWarePriceOverride', 'CraftingMenu.onUpdate',
           'ShipConfigurationMenu.buttonConfirm', 'ShipConfigurationMenu.buttonInstallMod',
           'StationConfigurationMenu.buttonBuyPlot', 'StationConfigurationMenu.buttonConfirm',
           'StationConfigurationMenu.buttonConfirmMoney', 'StationConfigurationMenu.buttonSetMoneyToEstimate',
           'StationConfigurationMenu.dropdownBuildRule'}



class AlertRowsTests(unittest.TestCase):
    def test_the_empire_page_is_made_under_the_cover(self):
        """The alert rows' wrapper of createEmpire (native_gate_ui_inventory_core.lua) keeps a frame of ours under the
        stock page, which reads the venture items: they answer the cover's value there, the page is made whole, and the
        mute icons are the wrapper's. Slots 1, 2, 3 and 8."""
        for slot in (1, 2, 3, 8):
            for stack in (False, True):
                lua, g = runtime(stack)
                lua.execute(inventory.WORLD)
                lua.execute(inventory.ALERT_WORLD)
                lua.execute(r'''
                  local info=menu('PlayerInfoMenu');local make=info.createEmpire
                  info.createEmpire=function(frame) local items=env.OnlineGetUserItems();PAGE=tostring(#items);return make(frame) end
                  ALERTS={{name='A',spaces='',muted=false}};drawn()''')
                lua.execute(f"inv_session({slot});S.frame(41);LOCAL=1;FR={{}};OK,WHY=pcall(menu('PlayerInfoMenu').createEmpire,FR);"
                            "FR.content[1].rows[2][3].handlers.onClick();LOCAL=0")
                self.assertTrue(g.OK, (slot, stack, g.WHY))
                self.assertEqual((g.PAGE, values(g.REFUSED)), ('0', []), (slot, stack))
                self.assertIsNone(lua.eval('env.X4LAN_RESTRICTED_INSIDE'))
                self.assertEqual([h[:2] for _, h in [(e[1], e[2]) for e in values(g.pushed)]], ['0c'], (slot, stack))


class AllMenusGuardTests(unittest.TestCase):
    def arm(self, slot):
        lua, g = runtime(stack=False)
        g.BUILD_TEXT = BUILD_CORE
        lua.execute(f"assert(loadstring(BUILD_TEXT,'{EXTENSION}native_gate_ui_build_core.lua'))()")
        lua.execute(BUILD_GATE)
        lua.execute(ALL_MENUS)
        lua.execute(f"U=arm_all({slot})")
        return lua, g

    def test_no_wrapper_leaves_a_frame_of_ours_under_a_restricted_call(self):
        """Slots 1, 2, 3 and 8: every function a wrapper module put on the map, the interact menu, the crafting menu, the
        station and ship configuration and Helper runs its stock function to the end; X4's emulated check refuses
        nothing; the cover's mark is off afterwards. Before 9 Dec the interact menu's actions, the map's info tabs, its
        onUpdate with a catch-up draw, Plot course, the orders page, the top level tabs and the build scopes kept a frame
        of ours and X4 refused the venture items there (the menus failed on the nil)."""
        for slot in (1, 2, 3, 8):
            lua, g = self.arm(slot)
            wrapped = list(lua.eval('call_all()').values())
            self.assertTrue(WRAPPED <= set(wrapped), (slot, sorted(WRAPPED - set(wrapped))))
            self.assertEqual(values(g.REFUSED), [], slot)
            self.assertEqual(values(g.ERRORS), [], slot)
            self.assertIsNone(lua.eval('env.X4LAN_RESTRICTED_INSIDE'), slot)
            called = set(values(g.CALLED))
            for name in ('InteractMenu.prepareActions', 'MapMenu.setupCrewInfoSubmenuRows', 'MapMenu.refreshInfoFrame2',
                         'CraftingMenu.refreshInfoFrame', 'Helper.closeMenuAndOpenNewMenu', 'StationConfigurationMenu.buttonConfirmMoney'):
                self.assertIn(name, called, (slot, name))

    def test_the_cover_answers_offline_for_every_value_the_stock_menus_read(self):
        """Under a frame of ours the restricted functions the stock menus read answer an offline game's values (the
        menus index or count them at once); a stock caller with no frame of ours still reaches X4's function."""
        lua, g = runtime(stack=False)
        lua.execute(faction.WORLD)
        lua.execute("S=faction_session(1)")
        answers = lua.eval('X4LAN_UI_REPLAY_CORE.RESTRICTED')
        for name in ('OnlineGetUserItems', 'OnlineGetUserItemAmount', 'GetVentureOutcomes', 'OnlineGetCurrentTeam',
                     'OnlineGetCurrentOperation', 'OnlineGetCurrentSeason', 'OnlineHasSession', 'OnlineIsOnlineModeActive'):
            self.assertIn(name, list(answers.keys()))
        lua.execute(r"""
          held=X4LAN_UI_REPLAY_CORE.held(env,function()
            return env.OnlineGetUserItems(),X4LAN_UI_REPLAY_CORE.RESTRICTED.OnlineGetCurrentTeam().isvalid,
              X4LAN_UI_REPLAY_CORE.RESTRICTED.OnlineGetUserItemAmount('w')+1
          end)""")
        self.assertTrue(lua.eval('held[1]'))
        self.assertEqual(list(lua.eval('held[2]').keys()), [])
        self.assertIs(lua.eval('held[3]'), False)
        self.assertEqual(lua.eval('held[4]'), 1)
        self.assertIsNone(lua.eval('env.X4LAN_RESTRICTED_INSIDE'))
        self.assertTrue(lua.eval('(function() return env.OnlineGetUserItems() end)().venture_item'))
        self.assertEqual(values(g.REFUSED), [])

if __name__ == '__main__':
    unittest.main()
