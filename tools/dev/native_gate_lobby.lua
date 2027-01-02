-- Lobby (x4ls lobby): the session is chosen in X4's main menu, not on a command line.
--
-- x4ls lobby starts this PC's X4 with the play overlay installed but only this file listed in ui.xml (after config.lua and
-- sha256.lua). In the start menu it adds a "Multiplayer" entry to X4's own options menu (before Settings). The page has
-- one of three forms:
--   lobby.netplay (a release's menu extension, or x4ls lobby running netplay): the launcher's state table
--     (docs/NETPLAY.md, "The page and the launcher"): the state's lines, then by phase either Host a game (public or
--     private, 2..8 players, the start every player starts in, a name), Join a game (a text box for a join code, a long
--     invite code or an address; or the code on the clipboard), the public and LAN games, or the game being made: its
--     code (Copy), the connection, the players, Start for the host, Cancel.
--   lobby.server (a playtest kit with a server): "Join the game", and the start picker of a running game.
--   neither (the LAN lobby of before netplay): "Host a game" and "Join a game (invite code from the clipboard)".
-- The netplay page is drawn as X4 draws its own menus (docs/MULTIPLAYER-PAGE.md): one view per phase (start, progress,
-- game, error, restart, choosing) with X4's fonts, colours, icons, a games table with Join per row, a status bar, the
-- join code big; the launcher's lines are the status line's mouse-over. The rows below stay for every request and for an
-- options menu the views cannot draw into (draw_rows; the server and LAN pages always use them).
--
-- The game and the launcher talk in the two ways X4's UI Lua allows (it has no io library, and the Win32 calls of
-- LuaJIT's ffi are refused there: "Access to FFI function ... is restricted"):
--   game -> launcher: a log row "[X4LAN] LOBBY REQUEST <text>" (the contract's requests:
--     HOST|<public>|<players>|<name>[|<start>], JOINCODE|<text>, JOIN, BROWSE, JOINGAME|<id>, JOINLAN|<index>, START,
--     CANCEL, COPY; the LAN and server pages send HOST, JOIN, JOIN<k>, COPY and CANCEL as before); the launcher follows
--     the log. The launcher, not the game, reads and writes the clipboard.
--   launcher -> game: lobby/state.lua in the installed extension, a Lua file that returns a table (what the page shows);
--     loadfile reads it again a few times a second.
-- Once every player is there the launcher rewrites ui/config.lua with the session (relay, token, slot, the common load
-- second) and says so in the state. Then this file runs the new config.lua and the overlay's ui files in their ui.xml
-- order, as X4 would have, and the probe takes over: it loads the snapshot at the agreed second.
-- After the load X4 builds a new UI state and runs ui.xml again: config.lua now says lobby.session, and the overlay's
-- files are run at once, with no menu.
--
-- No stock file is changed. The menu functions are wrapped as the in-session page does (native_gate_probe.lua mp_menu),
-- through the menu table only (menu.displayOption, menu.displayOptions, menu.submenuHandler and the stock "multiplayer"
-- page definition), so X4's stock options menu and replacements that keep these (kuertee's UI Extensions) both work.
-- A missing function is one MENU_REFUSED row and the menu stays as it is; every row is drawn under pcall.
--
-- The same page in an X4 that Steam started (lobby.pipe, the menu extension of a kit): that X4 runs the player's own
-- profile, with no launcher behind it, no log file and X4's protected UI mode on (no package library). loadfile still
-- opens a named pipe there, so a helper outside the game (lockstep.launcher.steamplay) answers every open with the state,
-- and which pipe was opened is the request: <pipe>-state, the old requests by their old names (<pipe>-join, -join<k>;
-- the server and LAN pages also -host, -copy, -cancel), and every netplay request spelled through fixed names, as
-- typed text cannot be a pipe name the helper made beforehand: <pipe>-tbegin, one <pipe>-t0 .. -tf per digit of the
-- request's UTF-8 bytes in lowercase hex, <pipe>-tend (at most 200 bytes, all in one frame). The session cannot run
-- in the player's own profile: on Join the helper says "restart", this file quits X4, and the helper starts X4 again as
-- x4ls lobby does, in the disposable profile, where it joins by itself. Nothing of the player's profile is read or written.
local cfg = X4LAN_CONFIG
local lobby_config = type(cfg) == 'table' and cfg.lobby or nil
if type(lobby_config) ~= 'table' then
  return
end

local function note(text)
  DebugError('[X4LAN] LOBBY ' .. tostring(text))
end

local DIR = (type(cfg.extension_dir) == 'string' and cfg.extension_dir ~= '' and (cfg.extension_dir:gsub('[/\\]+$', '') .. '/'))
  or (type(lobby_config.extension_dir) == 'string' and lobby_config.extension_dir ~= '' and (lobby_config.extension_dir:gsub('[/\\]+$', '') .. '/'))
  or './extensions/x4_lan_lab/'
local PIPE = type(lobby_config.pipe) == 'string' and ('\\\\.\\pipe\\' .. lobby_config.pipe .. '-') or nil

-- A file of the installed extension as a chunk; nil and the reason when it is not there or does not compile.
local function chunk_of(name)
  local ok, chunk, why = pcall(loadfile, DIR .. name)
  if ok and chunk then
    return chunk
  end
  return nil, tostring(ok and why or chunk)
end

-- The overlay's ui files, in their ui.xml order, as X4's loader would have run them.
local function run_files()
  for _, name in ipairs(lobby_config.files or {}) do
    local chunk, why = chunk_of(name)
    if not chunk then
      note('ERROR missing ' .. name .. ' ' .. why)
      return false
    end
    local ok, err = pcall(chunk)
    if not ok then
      note('ERROR ' .. name .. ' ' .. tostring(err))
      return false
    end
  end
  note('SESSION_FILES run=' .. #(lobby_config.files or {}))
  return true
end

-- X4LAN_MP_UI: the parts the Multiplayer pages are drawn with, in the style of X4's own menus (docs/MULTIPLAYER-PAGE.md,
-- "How the page is drawn"): text styles, X4's colours by name, section headers, separators, buttons, icons, dropdowns,
-- status bars. They call X4's widget functions (Helper's table, row and cell handles) on tables X4 made or the page added
-- to X4's frame, and only while a page is drawn. Defined before the session branch, so that a session the lobby made has
-- them: the probe's in-session page draws with them there (UI.session_page).
local UI = {}
X4LAN_MP_UI = UI
-- What the mod is called (src/lockstep/launcher/modname.py; tools/dev/brand.py --check compares the two): every text here
-- takes it from UI.NAME, where the apostrophe ends no string.
UI.NAME = "Silver's Multiplayer Mod"
UI.FONT = 'Zekton outlined'           -- the options menu's text
UI.FONT_BOLD = 'Zekton bold outlined'
UI.FONT_CODE = 'Zekton bold fixed'    -- the join code: one width per character, so 8 and B, 5 and S read apart
UI.ROW = 26                           -- a row of text, a button, a dropdown, an edit box (1080p pixels, X4 scales): airier than
                                      -- X4's own 19, for these pages have few rows (the owner's pictures, 1 Jan 2027)
UI.SECTION = 30                       -- a section header
UI.INFO = 20                          -- a line of small text, an icon
UI.TEXT, UI.SMALL = 11, 10            -- their font sizes
UI.PANEL = {r = 6, g = 11, b = 16, a = 84}   -- behind these pages: a dark panel, as wide as they are
UI.CODE = 40                          -- the join code's row
UI.BAR = 12                           -- a status bar

-- An X4 colour by its mapping name (libraries/colors.xml); nil outside X4 or for a name this X4 does not have (rawget:
-- X4's own lookup logs every unknown name).
function UI.color(name)
  if type(name) ~= 'string' or type(Color) ~= 'table' then
    return nil
  end
  return rawget(Color, name)
end

-- Seconds of X4's clock (getElapsedTime); 0 without it.
function UI.now()
  if type(getElapsedTime) == 'function' then
    local ok, seconds = pcall(getElapsedTime)
    if ok and type(seconds) == 'number' then
      return seconds
    end
  end
  return 0
end

local STYLES = {
  section = {font = UI.FONT_BOLD, fontsize = UI.TEXT, x = 5, y = 7, minRowHeight = UI.SECTION, titleColor = 'row_title'},
  column = {font = UI.FONT_BOLD, fontsize = UI.SMALL, x = 5, y = 3, minRowHeight = UI.INFO, color = 'text_lowlight'},
  label = {font = UI.FONT, fontsize = UI.TEXT, x = 5, y = 4, minRowHeight = UI.ROW},
  strong = {font = UI.FONT_BOLD, fontsize = UI.TEXT, x = 5, y = 4, minRowHeight = UI.ROW},
  inactive = {font = UI.FONT, fontsize = UI.TEXT, x = 5, y = 4, minRowHeight = UI.ROW, color = 'text_inactive'},
  status = {font = UI.FONT, fontsize = UI.SMALL, x = 5, y = 3, minRowHeight = UI.INFO, color = 'text_lowlight'},
  info = {font = UI.FONT, fontsize = UI.SMALL, x = 5, y = 3, wordwrap = true, minRowHeight = UI.INFO, color = 'text_lowlight'},
  body = {font = UI.FONT, fontsize = UI.TEXT, x = 5, y = 4, wordwrap = true},
  warning = {font = UI.FONT, fontsize = UI.TEXT, x = 5, y = 4, wordwrap = true, color = 'text_warning'},
  title = {font = UI.FONT_BOLD, fontsize = 14, x = 8, y = 7, minRowHeight = 36},
  code = {font = UI.FONT_CODE, fontsize = 20, x = 10, y = 6, minRowHeight = UI.CODE},
  mono = {font = UI.FONT_CODE, fontsize = UI.SMALL, x = 5, y = 3, minRowHeight = UI.INFO},   -- the sync view's numbers
}
UI.STYLES = STYLES

-- Text properties for X4's createText: a style with its colour names as X4's colours, and extra properties over it
-- (a colour there may be a name too).
function UI.style(name, extra)
  local out = {}
  for key, value in pairs(STYLES[name] or STYLES.label) do
    out[key] = value
  end
  for key, value in pairs(extra or {}) do
    out[key] = value
  end
  for _, key in ipairs({'color', 'titleColor', 'cellBGColor'}) do
    if type(out[key]) == 'string' then
      out[key] = UI.color(out[key])
    end
  end
  return out
end

-- The cell of `row` at column `col`, spanning `span` columns (1 without it). A cell under the colspan of a cell to its
-- left (X4's options table gives column 3 a default colspan of 3) shrinks that one first, so it ends before `col`.
function UI.cell(row, col, span)
  local cell = row[col]
  if cell.colspan == 0 then
    for left = col - 1, 1, -1 do
      local owner = row[left]
      if (owner.colspan or 0) > 0 then
        owner:setColSpan(col - left)
        break
      end
    end
  end
  span = span or 1
  if cell.colspan ~= span then
    cell:setColSpan(span)
  end
  return cell
end

local function tip_of(cell, tip)
  if type(tip) == 'string' and tip ~= '' then
    cell.properties.mouseOverText = tip
  end
end

-- A text cell (text may be a function: X4 reads it again every frame).
function UI.text(row, col, span, text, style, extra, tip)
  local cell = UI.cell(row, col, span)
  cell:createText(text, UI.style(style, extra))
  tip_of(cell, tip)
  return cell
end

-- A button with centred text (a function too) in an X4 colour (by name, optional); its action never raises into X4's
-- menu (on_error gets the reason).
function UI.button(row, col, span, text, action, active, tip, on_error, text_color)
  local cell = UI.cell(row, col, span)
  local properties = {active = type(active) == 'function' and active or active ~= false}   -- (X4 reads a function at every update)
  if type(tip) == 'string' and tip ~= '' then
    properties.mouseOverText = tip
  end
  cell:createButton(properties):setText(text, {halign = 'center', fontsize = UI.TEXT, color = UI.color(text_color)})
  cell.handlers.onClick = function()
    local ok, why = pcall(action)
    if not ok and on_error then
      on_error(why)
    end
  end
  return cell
end

-- An icon of the small text's size, in an X4 colour (by name).
function UI.icon(row, col, icon, color_name, tip)
  local cell = UI.cell(row, col, 1)
  local size = type(Helper) == 'table' and type(Helper.scaleY) == 'function' and Helper.scaleY(UI.INFO) or UI.INFO
  local properties = {width = size, height = size, scaling = false, color = UI.color(color_name)}
  if type(tip) == 'string' and tip ~= '' then
    properties.mouseOverText = tip
  end
  cell:createIcon(icon, properties)
  return cell
end

-- A small square in a player's colour ({r, g, b}), or in an X4 colour (by name).
function UI.square(row, col, color, tip)
  local cell = UI.icon(row, col, 'solid', type(color) == 'string' and color or 'text_normal', tip)
  local scale = type(Helper) == 'table' and type(Helper.scaleY) == 'function' and Helper.scaleY or function(v) return v end
  cell.properties.width, cell.properties.height = scale(12), scale(12)
  cell.properties.x = scale(8)   -- (in the row's middle by X4 itself)
  if type(color) == 'table' and tonumber(color.r) then
    cell.properties.color = {r = color.r, g = color.g, b = color.b, a = 100}
  end
  return cell
end

-- A dropdown of X4's choices ({id, text, icon, displayremoveoption}); on_choose gets the chosen id. A choice's text2 is
-- drawn on its right (as X4's own dropdowns with a price or a state beside the name).
-- key (a test, X4LS_TEST_PAGE_PICKS): lobby_config.picks {'KEY=CHOICE',..}: the first time this dropdown is drawn while
-- active, its own confirm handler (the one X4 calls when a person chooses) takes that choice once (by id, or a custom
-- start by its name). UI.picks_done: the picks taken. 'continue' (the selected saved game's button) waits for the others.
function UI.take_pick(key, choices)
  local picks = type(lobby_config) == 'table' and type(lobby_config.picks) == 'table' and lobby_config.picks or nil
  if not picks or not key then return nil end
  UI.picks_done = UI.picks_done or {}
  for i in ipairs(key == 'continue' and picks or {}) do
    if not UI.picks_done[i] and not tostring(picks[i]):match('^continue=') then return nil end
  end
  for i, pick in ipairs(picks) do
    local k, v = tostring(pick):match('^([%w_]+)=(.+)$')
    if k == key and not UI.picks_done[i] then
      for _, choice in ipairs(choices) do
        if choice.active ~= false and (choice.id == v or choice.card == v) then
          UI.picks_done[i] = true
          note('TEST_PICK ' .. key .. '=' .. tostring(choice.id))
          return choice.id
        end
      end
    end
  end
  return nil
end
-- The same for a button (its cell): KEY=<id> presses it once, by the handler X4 calls at a person's click.
function UI.press_pick(cell, key, id)
  if cell.properties.active and UI.take_pick(key, {{id = id}}) then
    cell.handlers.onClick()
  end
end
function UI.dropdown(row, col, span, choices, current, on_choose, active, tip, key)
  local cell = UI.cell(row, col, span)
  local properties = {active = active ~= false, startOption = current, textOverride = ''}
  if type(tip) == 'string' and tip ~= '' then
    properties.mouseOverText = tip
  end
  local dropdown = cell:createDropDown(choices, properties):setTextProperties({halign = 'left'})
  for _, choice in ipairs(choices) do
    if choice.text2 ~= nil then
      dropdown:setText2Properties({halign = 'right', x = 5, fontsize = UI.SMALL, color = UI.color('text_lowlight')})
      break
    end
  end
  cell.handlers.onDropDownConfirmed = function(_, id)
    pcall(on_choose, id)
  end
  local pick = active ~= false and UI.take_pick(key, choices)
  if pick then
    cell.handlers.onDropDownConfirmed(nil, pick)
  end
  return cell
end

-- A status bar of a fraction 0..1 read every frame from value(); nil from it: smooth pulse sweep (nothing is measured).
function UI.bar(row, col, span, value)
  local cell = UI.cell(row, col, span)
  local function fraction()
    local ok, done = pcall(value)
    done = ok and tonumber(done) or nil
    if not done then
      local phase = (UI.now() % 2.4) / 1.2
      return phase <= 1 and phase or (2 - phase)
    end
    return math.max(0, math.min(1, done))
  end
  cell:createStatusBar({current = fraction, start = fraction, max = 1, height = UI.BAR,
    cellBGColor = UI.color('row_background_unselectable'), valueColor = UI.color('statusbar_value_default'),
    markerColor = UI.color('statusbar_marker_hidden')})
  return cell
end

-- A 1 px separator over the table's columns from `col`.
function UI.line(ftable, cols, col)
  col = col or 1
  local row = ftable:addRow(false, {})
  local border = type(Helper) == 'table' and Helper.borderSize or 3
  UI.cell(row, col, cols - col + 1):createText(' ', {fontsize = 1, height = border, cellBGColor = UI.color('row_separator')})
  return row
end

-- A clean vertical breather between sections (no-op on tables without addEmptyRow).
function UI.spacer(ftable, height)
  if type(ftable) == 'table' and type(ftable.addEmptyRow) == 'function' then
    ftable:addEmptyRow(height or math.floor(UI.SECTION / 2))
  end
end

-- A section header over the columns from `col`; right: a short text in its last `right_span` columns (1 without it),
-- or a function(row, col) that fills the last column (a button).
function UI.section(ftable, cols, title, right, col, right_span)
  col = col or 1
  right_span = right and (right_span or 1) or 0
  -- X4 takes a button only in a selectable row (row data other than nil or false)
  local row = ftable:addRow(type(right) == 'function' and true or false, {})
  UI.text(row, col, cols - col + 1 - right_span, title, 'section')
  if type(right) == 'function' then
    right(row, cols)
  elseif right then
    UI.text(row, cols - right_span + 1, right_span, right, 'section', {halign = 'right'})
  end
  return row
end

-- The connection of state.network in plain words, and its details for the mouse-over (NETPLAY.md: mode, mapping, ping).
local MAPPING_WORDS = {upnp = 'Your router opened the ports by itself (UPnP).', natpmp = 'Your router opened the ports by itself (NAT-PMP).',
  pcp = 'Your router opened the ports by itself (PCP).', manual = 'A port forwarded on your router reaches this PC.'}
UI.SECTORS_OFF = 'Dynamic sectors are off here: the lobby server is too old for them.'
function UI.connection(network)
  if type(network) ~= 'table' then
    return nil
  end
  local text, tip
  if network.mode == 'direct' and network.path == 'vlan' then
    text = 'Virtual LAN'
    tip = 'The players reach the host over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale); the game runs on the host\'s PC, not through the server.'
  elseif network.mode == 'direct' then
    text, tip = 'Direct connection', MAPPING_WORDS[network.mapping] or 'The other players reach this PC directly.'
  elseif network.mode == 'relay' and network.relay_only and not tonumber(network.drop_in) then
    text = 'Through the lobby server (relay only)'
    tip = 'You chose relay only: nothing is asked of your router (no port mapping); the game runs through the server.'
  elseif network.mode == 'relay' and tonumber(network.drop_in) then
    text = 'Through the lobby server (drop-in players join there)'
    tip = 'Drop-in games run through the server, which keeps the game for players who join later.'
  elseif network.mode == 'relay' then
    text = 'Through the lobby server'
    tip = 'Other players cannot reach this PC directly, so the game runs through the server. It works everywhere and adds a little delay.'
  elseif network.alone and network.room then   -- alone, and the waiting room takes his friends (letin.py)
    text, tip = 'You play alone until a friend joins', 'The game is then saved and loaded again, with the friend in it.'
  elseif network.alone then   -- the host started a continued game alone (nethost.alone_start)
    text = 'You play alone: nobody can join this round'
    tip = 'To play together, end it and host it again when your friends are ready to join.'
  elseif network.mode == 'lan' then
    text, tip = 'On your local network', 'The players reach each other on this network; no server is needed.'
  else
    text = 'Being set up...'
  end
  if network.sectors_off then   -- this game's relay cannot carry them (the launcher's netplay.sectors_as_the_relay_can)
    text = text .. ', dynamic sectors off'
    tip = (tip and tip .. ' ' or '') .. UI.SECTORS_OFF
  end
  local ping = tonumber(network.ping_ms)
  return text, tip, ping and (math.floor(ping + 0.5) .. ' ms') or nil, ping
end

-- An edit box in a cell (spec: name, hint, max, get, set, typing(on) while the player types, confirm on Enter).
function UI.edit(cell, spec)
  local box = cell:createEditBox({height = UI.ROW, description = spec.name, defaultText = spec.hint, maxChars = spec.max,
    active = spec.active ~= false})
  box:setText(tostring(spec.get() or ''), {fontsize = UI.TEXT, x = 5})
  tip_of(cell, spec.tip)
  local function typing(on)
    if spec.typing then
      pcall(spec.typing, on)
    end
  end
  cell.handlers.onEditBoxActivated = function()
    typing(true)
  end
  cell.handlers.onTextChanged = function(_, text)
    typing(true)
    if type(text) == 'string' then
      pcall(spec.set, text)
    end
  end
  cell.handlers.onEditBoxDeactivated = function(_, text, _, confirmed, by_click)
    typing(false)
    if type(text) == 'string' then
      pcall(spec.set, text)
    end
    if confirmed and not by_click and spec.confirm then
      pcall(spec.confirm)
    end
  end
  return cell
end

-- Send report (docs/NETPLAY.md, "Problem reports"): the request, the words the page shows for the state's report
-- fields, and the section the Multiplayer page, its error view and the in-session page draw (UI.report_section).
UI.REPORT_NOTE_BYTES = 150
UI.REPORT_TIP = "Sends the mod's logs of your last one or two games to the developers (text logs only: no saves, "
  .. 'nothing of your own X4 profile). Your Windows user name, PC name, Steam ID and IP addresses are taken out first; '
  .. 'your display / Steam username is included unless turned off.'

-- The request text: REPORT|<names 0/1>|<why>|<note> (the note one line, no '|', whole characters only).
function UI.report_request(names, why, note)
  local clean = tostring(note or ''):gsub('[%c|]', ' '):gsub('^%s+', ''):gsub('%s+$', '')
  local cut = UI.REPORT_NOTE_BYTES
  if #clean > cut then
    while cut > 0 do
      local byte = clean:byte(cut + 1)
      if not (byte and byte >= 0x80 and byte < 0xC0) then
        break
      end
      cut = cut - 1
    end
    clean = clean:sub(1, cut)
  end
  return 'REPORT|' .. (names and '1' or '0') .. '|' .. tostring(why or 'manual') .. '|' .. clean
end

-- The page's own word on a Send report, until the launcher's (28 Dec, a player: "the send report button takes like 5s to
-- respond": the button waited for the launcher's state, and the session page reads that every few seconds). report_press:
-- the button was pressed while the page showed `state`. report_now: the report as the page shows it: being sent from the
-- press on, then the launcher's word on this report (never the one on an earlier report); without a word for
-- REPORT_ANSWER_S the button is free again. report_due: true once when that time is over (the page is drawn again).
UI.REPORT_ANSWER_S = 90
-- A launcher that ended in the middle writes no state any more: its last word ('4.2 of 10.6 MB') would stand for good. The same
-- word for so long (every step of a report ends sooner: masterclient.HAND_ANSWER_S and its like), and the page says so.
UI.REPORT_STILL_S = 180
function UI.report_key(state)
  local report = type(state) == 'table' and type(state.report) == 'table' and state.report or {}
  return tostring(report.state) .. '|' .. tostring(report.code) .. '|' .. tostring(report.name) .. '|' .. tostring(report.why)
end

function UI.report_press(state)
  UI.report_asked = {at = UI.now(), was = UI.report_key(state)}
end

function UI.report_due()
  local asked = UI.report_asked
  if not asked or asked.silent or UI.now() - (asked.moved or asked.at) < (asked.moved and UI.REPORT_STILL_S or UI.REPORT_ANSWER_S) then
    return false
  end
  asked.silent = true
  return true
end

function UI.report_now(state)
  local report = type(state) == 'table' and type(state.report) == 'table' and state.report or nil
  local asked = UI.report_asked
  if report and report.state == 'sending' then
    if not asked then   -- asked before this page was there
      asked = {at = UI.now(), was = ''}
      UI.report_asked = asked
    end
    asked.seen = true
    local word = tostring(report.step) .. '|' .. tostring(report.doing) .. '|' .. tostring(report.sent) .. '|' .. tostring(report.again)
    if word ~= asked.word then
      asked.word, asked.moved, asked.silent = word, UI.now(), nil
    end
    UI.report_due()
    return asked.silent and {state = 'silent', made = report.step == 'sending' or report.step == 'answer'} or report
  end
  if not asked then
    return report
  end
  if asked.seen or UI.report_key(state) ~= asked.was then
    UI.report_asked = nil
    return report
  end
  UI.report_due()
  return {state = asked.silent and 'silent' or 'sending', step = 'making'}
end

-- The report's state in words: (title, text, colour name, code or nil).
function UI.report_words(report)
  if type(report) ~= 'table' then
    return nil
  end
  if report.state == 'sending' then
    local again = report.again and 'One report at a time: press again once this one is out. ' or ''
    if report.step == 'sending' and report.size then
      return 'Sending the report: ' .. tostring(report.sent) .. ' of ' .. tostring(report.size) .. ' MB.',
        again .. 'You can play on meanwhile.', 'text_lowlight'
    elseif report.step == 'answer' then
      return 'Sending the report: all ' .. tostring(report.size or '') .. ' MB are out.',
        again .. 'Waiting for its code from the server. You can play on meanwhile.', 'text_lowlight'
    elseif report.step == 'making' then
      return 'Making the report...', again .. tostring(report.doing or 'Collecting the logs, taking out personal data')
        .. '. This takes up to a minute; you can play on meanwhile.', 'text_lowlight'
    end
    return 'Sending the report...', 'Collecting the logs, taking out personal data, sending.', 'text_lowlight'
  end
  if report.state == 'sent' and type(report.code) == 'string' then
    local linked = report.linked and ' It is linked with the reports of the other players of this game.' or ''
    return 'Report ' .. report.code .. ' sent.', 'Paste the code to the developers'
      .. (report.later and ' (Copy puts it on your clipboard)' or ' (it is on your clipboard)') .. '. Sent: '
      .. tostring(report.what or 'the logs') .. '.' .. linked, 'text_positive', report.code
  end
  if report.state == 'there' then
    return 'Your report has arrived; its code was lost on the way.',
      'Nothing else to do: the developers find it by the game it belongs to.', 'text_positive'
  end
  if report.state == 'kept' and (report.slow or report.waiting) then
    return report.slow and 'Your line is too slow just now (' .. tostring(report.why) .. '): your report is kept on this PC.'
      or 'A report of yours is still kept on this PC.', UI.NAME .. ' sends it by itself while no game runs. Nothing else to do.',
      'text_warning'
  end
  if report.state == 'kept' then
    return 'The lobby server cannot be reached right now: your report is kept on this PC.', UI.NAME .. ' sends it by itself '
      .. 'when the server answers again (at the latest the next time the mod starts). Nothing else to do.', 'text_warning'
  end
  if report.state == 'saved' then
    return 'The lobby server did not take the report.', 'It is on your Desktop as ' .. tostring(report.name or 'a zip')
      .. ' (Explorer shows it): send that file to the developers.', 'text_warning'
  end
  if report.state == 'silent' and report.made then
    return 'Nothing more was heard of your report for ' .. math.floor(UI.REPORT_STILL_S / 60) .. ' minutes.',
      'It is kept on this PC and goes by itself, at the latest the next time ' .. UI.NAME .. ' starts.', 'text_warning'
  end
  if report.state == 'silent' then
    return UI.NAME .. ' has not answered.', 'Press the button once more to send the report.', 'text_warning'
  end
  if report.state == 'failed' then
    return 'No report was made.', tostring(report.why or 'See the helper log.'), 'text_error'
  end
  return nil
end

-- The one switch for all that goes out by itself (state.report_all = {on, left}, SENDALL|0/1; the owner, 1 Jan 2027).
UI.SEND_LABEL = 'Send logs and problem reports'
UI.SEND_TIP = 'On: after a game, after an autosave and when something goes wrong, ' .. UI.NAME .. " sends by itself: this PC's logs "
  .. 'and a description of the PC; the players\' names; the save a game began from and all inputs, as they are (names and '
  .. 'chat lines are in them); and this PC\'s logs to the host of the game. This is how the developers find faults. Who sends '
  .. 'the most may be named on our Discord server. Off: nothing goes by itself. Send report still works.'
-- A part switched off in an older release stays off until the switch is pressed.
UI.SEND_LEFT = {report_name = 'names are left out', save = 'the save and the inputs are not sent', host = 'nothing goes to the host'}
-- The switch: its value, its colour, its tip, the line below it, the request of a press; nil without one in the state.
function UI.send_switch(state)
  local all = type(state) == 'table' and type(state.report_all) == 'table' and state.report_all or nil
  if not all then
    return nil
  end
  local left = {}
  for _, name in ipairs(type(all.left) == 'table' and all.left or {}) do
    left[#left + 1] = UI.SEND_LEFT[name]
  end
  if not all.on then
    return 'Off', nil, UI.SEND_TIP, 'Nothing goes by itself.', 'SENDALL|1'
  end
  if #left > 0 then   -- the first press turns everything off, never on
    local text = table.concat(left, ', ')
    return 'Partly on', 'text_warning', 'As you chose before: ' .. text .. '. A press turns everything off. ' .. UI.SEND_TIP,
      'As you chose before: ' .. text .. '.', 'SENDALL|0'
  end
  return 'On', 'text_positive', UI.SEND_TIP, 'To the developers, to find faults. Off: nothing goes by itself.', 'SENDALL|0'
end

-- Players' logs to the host (hostreports.py): on the host, what arrived (state.host_reports = {rows = {text...}, count, folder}). Returns {kind, id, label, value, request, tip}.
function UI.host_report_rows(state)
  local out = {}
  local got = type(state) == 'table' and type(state.host_reports) == 'table' and state.host_reports or nil
  if got and type(got.rows) == 'table' and #got.rows > 0 then
    out[#out + 1] = {kind = 'button', id = 'x4lan_host_reports', label = 'Players\' logs: ' .. tostring(got.count or #got.rows)
      .. ' arrived', value = 'Open folder', request = 'OPENHOSTREPORTS', tip = tostring(got.folder or '')}
    for index, text in ipairs(got.rows) do
      out[#out + 1] = {kind = 'text', id = 'x4lan_host_report' .. index, label = tostring(text)}
    end
  end
  return out
end

-- The last automatic report (state.report_last): (title, text, code) or nil.
function UI.report_last_words(state)
  local last = type(state) == 'table' and state.report_last or nil
  if type(last) ~= 'table' or type(last.code) ~= 'string' or last.code == '' then
    return nil
  end
  return 'Last game\'s logs: ' .. last.code, 'Sent automatically. Quote this code to the developers when you tell them '
    .. 'about that game.', last.code
end

-- What the state says about the game's problems: a desync line, and who of the others sent a report.
function UI.report_notices(state)
  local out = {}
  if type(state) ~= 'table' then
    return out
  end
  local trouble = state.trouble
  if type(trouble) == 'table' and trouble.kind == 'desync' and trouble.verdict == 'healed' then
    -- (11 Dec) a split that matched again (the split rule): in sync, a quiet line
    local split = type(trouble.split) == 'table' and trouble.split or {}
    local steps = tonumber(split.steps) or 1
    local words = steps <= 1 and ('One step differed at step ' .. tostring(split.start or trouble.tick) .. ' and matched again')
      or (steps .. ' steps differed from step ' .. tostring(split.start or trouble.tick) .. ' and matched again')
    local code = trouble.report == 'sent' and type(trouble.code) == 'string' and trouble.code ~= '' and
      ((split.back and ' A report' or ' A small record') .. ' went to the developers (code ' .. trouble.code .. ').') or ''
    out[#out + 1] = {words .. ': the game is in sync.' .. code, 'text_normal'}
  elseif type(trouble) == 'table' and trouble.kind == 'desync' then
    local step = tostring(trouble.verdict == 'apart' and type(trouble.split) == 'table' and trouble.split.start or trouble.tick)
    if trouble.report == 'sent' and type(trouble.code) == 'string' and trouble.code ~= '' then
      out[#out + 1] = {'Out of sync at step ' .. step .. ' (a desync). A report was sent automatically: code ' .. trouble.code ..
        '. Tell us this code.', 'text_warning'}
    elseif trouble.report == 'sending' then
      out[#out + 1] = {'Out of sync at step ' .. step .. ' (a desync). A report is being sent automatically.', 'text_warning'}
    elseif trouble.report == 'later' then
      out[#out + 1] = {'Out of sync at step ' .. step .. ' (a desync). A report was made; it is sent after the game.',
        'text_warning'}
    else
      out[#out + 1] = {'The game went out of step at step ' .. step .. ' (a desync). A report helps us fix it: press Send report.',
        'text_warning'}
    end
  end
  if type(state.reports_others) == 'table' and #state.reports_others > 0 then
    local who = {}
    for _, row in ipairs(state.reports_others) do
      if type(row) == 'table' and tonumber(row.slot) then
        who[#who + 1] = 'Player ' .. tostring(row.slot) .. (tonumber(row.slot) == 1 and ' (host)' or '')
      end
    end
    if #who > 0 then
      out[#out + 1] = {table.concat(who, ', ') .. ' sent a problem report for this game: send yours too, so we can compare.',
        'text_warning'}
    end
  end
  return out
end

-- The section in a table of `cols` columns from column `col`. info: state (the lobby state), why ('manual', 'error',
-- 'ended', 'session'), send(text) (the request), note / set_note(text) (no edit box without
-- them), typing(on), active.
function UI.report_section(ftable, cols, col, info)
  col = col or 1
  UI.section(ftable, cols, 'Problem report', nil, col)
  UI.report_ask(ftable, cols, col, info)
  UI.report_switches(ftable, cols, col, info)
  UI.report_sent(ftable, cols, col, info)
end

-- Its parts (the Multiplayer page's settings draw them apart): what happened and Send report, ...
function UI.report_ask(ftable, cols, col, info)
  local span = cols - col + 1
  local state = type(info.state) == 'table' and info.state or {}
  local report = UI.report_now(state)
  local busy = report and report.state == 'sending'
  for _, notice in ipairs(UI.report_notices(state)) do
    local row = ftable:addRow(false, {})
    UI.text(row, col, span, notice[1], 'warning', {color = notice[2]})
  end
  if info.set_note then
    local row = ftable:addRow({id = 'x4lan_report_note'}, {})
    UI.edit(UI.cell(row, col, span), {name = 'What happened', hint = 'What happened? (optional)', max = UI.REPORT_NOTE_BYTES,
      get = function() return info.note and info.note() or '' end, set = info.set_note, typing = info.typing,
      active = info.active ~= false, tip = 'A few words for the developers: what you did when it went wrong'})
  end
  local row = ftable:addRow({id = 'x4lan_report_send'}, {})
  local half = math.max(1, math.floor(span / 2))
  UI.button(row, col + half, span - half, busy and 'Sending...' or 'Send report', function()
    if not busy then
      info.send(UI.report_request(false, info.why, info.note and info.note() or ''))   -- the chat stays out, always
    end
  end, info.active ~= false and not busy, UI.REPORT_TIP)
end

-- ... what goes out by itself (the one switch, and what arrived from the other players at the host) ...
function UI.report_switches(ftable, cols, col, info)
  local span = cols - col + 1
  local state = type(info.state) == 'table' and info.state or {}
  local left, row = math.max(1, math.floor(span / 2)), nil
  local value, color, tip, line, press = UI.send_switch(state)
  if value then
    row = ftable:addRow({id = 'x4lan_report_all'}, {})
    UI.text(row, col, left, UI.SEND_LABEL, 'label', nil, tip)
    UI.button(row, col + left, span - left, value, function()
      info.send(press)
    end, info.active ~= false, tip, nil, color)
    row = ftable:addRow(false, {})
    UI.text(row, col, span, line, 'info')
  end
  for _, item in ipairs(UI.host_report_rows(state)) do
    if item.kind == 'text' then
      row = ftable:addRow(false, {})
      UI.text(row, col, span, item.label, 'info')
    else
      row = ftable:addRow({id = item.id}, {})
      UI.text(row, col, left, item.label, 'label', nil, item.tip)
      local request_text = item.request
      UI.button(row, col + left, span - left, item.value, function()
        info.send(request_text)
      end, info.active ~= false, item.tip, nil, item.on and 'text_positive' or nil)
    end
  end
end

-- ... and what became of the last one.
function UI.report_sent(ftable, cols, col, info)
  local span = cols - col + 1
  local state = type(info.state) == 'table' and info.state or {}
  local row
  local title, text, color, code = UI.report_words(UI.report_now(state))
  if not title then
    title, text, code = UI.report_last_words(state)
    color = 'text_lowlight'
  end
  if title then
    row = ftable:addRow(code and {id = 'x4lan_report_copy'} or false, {})
    UI.text(row, col, code and math.max(1, span - 1) or span, title, 'strong', {color = color})
    if code and span > 1 then
      UI.button(row, cols, 1, 'Copy', function()
        info.send('COPYREPORT')
      end, true, 'Put the report code on the clipboard')
    end
    row = ftable:addRow(false, {})
    UI.text(row, col, span, text, 'info')
  end
end

-- An X4 colour name for a ping: quick, normal, slow.
function UI.ping_color(ping)
  ping = tonumber(ping)
  if not ping then
    return nil
  end
  if ping < 80 then
    return 'text_positive'
  end
  return ping >= 160 and 'text_warning' or nil
end

-- One row per pair of other players in a peer-to-peer game (the host's launcher, from its relay's P2P row: netplay.py
-- p2p_paths): 'Players 2 and 3' and the one word 'direct' or 'via host'. Nothing else is shown (no address, no ms).
UI.P2P_TIPS = {direct = 'These two players send their inputs to each other directly as well as through the host.',
  ['via host'] = 'These two players reach each other through the host only (no direct path, or a slower one).'}

-- The in-session "Multiplayer session" page (native_gate_probe.lua's mp_menu) into the table X4 made for it: the status
-- line, the join code with Copy, the players, the connection, the playing time, Leave with its question. info: slot,
-- clients, active() (the gate runs), left, minutes (the game time as text, a function), lobby (the state table), copy(),
-- copied() (Copy pressed in the last 2 s), leave(), confirming (Leave was pressed once), confirm(bool). No address is
-- drawn on this page except behind the sync section's Show (info.sync.address, off by default).
-- info.ended ({title, text, paused}, the session's end: docs/MULTIPLAYER-PAGE.md, "When the session ends"): the page
-- says what happened and that the game is paused, with Back to the Multiplayer page (info.to_page, a lobby's session) and
-- Quit X4 (info.quit) instead of the session's rows.
UI.ENDED_VIEW = true
-- The ended page's line under Back to the Multiplayer page: that way out restarts X4 (in its multiplayer profile).
UI.END_RESTART = 'Back to the Multiplayer page restarts X4 in its multiplayer profile; Quit X4 just closes it.'
local function ended_view(ftable, info, cols)
  local ended = info.ended
  local card = {bgColor = UI.color('optionsmenu_cell_background')}
  local row = ftable:addRow(false, {fixed = true, bgColor = UI.color('optionsmenu_cell_background')})
  UI.text(row, 2, cols - 1, ended.title, 'title', {color = 'text_warning'})
  row = ftable:addRow(false, card)
  UI.text(row, 2, cols - 1, ended.text, 'body')
  row = ftable:addRow(false, card)
  UI.text(row, 2, cols - 1, ended.paused or 'The game is paused.', 'info')
  UI.restart_ended(ftable, cols, info.restart)
  UI.spacer(ftable, 6)
  UI.line(ftable, cols, 2)
  UI.spacer(ftable, 4)
  if type(info.to_page) == 'function' then
    row = ftable:addRow({id = 'x4lan_mp_page'}, {})
    UI.button(row, 3, 3, 'Back to the Multiplayer page', function() info.to_page() end, true,
      'X4 restarts: it closes and opens again in its multiplayer profile, on the Multiplayer page, to host or join another game (not your single-player profile: for that, Quit X4 and start X4 from Steam or GOG)')
    row = ftable:addRow(false, {})
    UI.text(row, 2, cols - 1, UI.END_RESTART, 'info')
  end
  row = ftable:addRow({id = 'x4lan_mp_quit'}, {})
  UI.button(row, 3, 3, 'Quit X4', function() info.quit() end, type(info.quit) == 'function', 'X4 closes')
  UI.session_report(ftable, info, cols, 'ended')
end

-- The in-session page's Problem report (info.report from the probe: send, names, set_names, note, set_note, typing);
-- nothing with a probe that has none. why: 'ended' on the ended view, 'desync' once the state says so, else 'session'.
function UI.session_report(ftable, info, cols, why)
  local report = info.report
  if type(report) ~= 'table' or type(report.send) ~= 'function' then
    return
  end
  local state = type(info.lobby) == 'table' and info.lobby or {}
  if why == 'session' and type(state.trouble) == 'table' and state.trouble.kind == 'desync' then
    why = 'desync'
  end
  UI.spacer(ftable, 6)
  UI.line(ftable, cols, 2)
  UI.report_section(ftable, cols, 2, {state = state, why = why, send = report.send,
    note = report.note, set_note = report.set_note, typing = report.typing})
end

-- The Host menu's Autosave (lobby.autosave_row): off, or every so many minutes.
UI.AUTOSAVE_CHOICES = {
  {id = 'off', text = 'Off', icon = '', displayremoveoption = false},
  {id = 'm5', text = 'Every 5 minutes', icon = '', displayremoveoption = false},
  {id = 'm10', text = 'Every 10 minutes', icon = '', displayremoveoption = false},
  {id = 'm15', text = 'Every 15 minutes', icon = '', displayremoveoption = false},
  {id = 'm20', text = 'Every 20 minutes', icon = '', displayremoveoption = false},
  {id = 'm30', text = 'Every 30 minutes', icon = '', displayremoveoption = false},
  {id = 'm60', text = 'Every 60 minutes', icon = '', displayremoveoption = false},
}
UI.TRANSFER_MAP = 'To give a ship or a station: right-click your own on the map, then "Give to" and the player\'s name, twice.'
UI.TRANSFER_MAP_SHIP = 'To give a ship: right-click your own on the map, then "Give to" and the player\'s name, twice.'

-- The session page's Resync section (playtest 7 Dec item 21; the resync module's state and trigger, docs/NETPLAY.md "When
-- the host leaves"): info.resync = {host, state() -> {flagged, running, phase, slot, why}, start()}. Shown while a desync
-- is flagged, a resync runs or just ended, or the session is long (state().long: the share of the runtime IDs used, the
-- probe's mp_menu.ids_watch); for the host always (10 Dec, the owner: a resync in a game in sync too, as a way out of a
-- stuck game). The host's Resync is active while no resync runs; in a game in sync it asks first (resync.ask/asked: the
-- second press within the probe's RESYNC_ASK_S restarts, a mis-click restarts nobody's game). Every player sees what a
-- resync does (a resync pauses every player's game); in sync the others see nothing new.
UI.RESYNC_TIP = "Save the game and load it again for everyone from the host's world: X4 stays open (about 2 minutes)"
UI.RESYNC_COLORS = {saving = 'text_warning', restarting = 'text_warning', waiting = 'text_warning', back = 'text_positive',
  failed = 'text_error', cancelled = 'text_warning', healed = 'text_normal', checking = 'text_normal'}
UI.RESYNC_ASK = 'Restart the game for everyone from a save taken now? (about 2 minutes) Press Yes, restart to confirm.'
UI.RESYNC_IN_SYNC = 'In sync. If the game is stuck, Resync restarts it for everyone from a save taken now (about 2 minutes).'
-- The words of a reload that runs for a friend who joins: Hotjoin (the probe's X4LAN_JOIN_SAYS; the launcher's texts are so already).
function UI.says(text)
  return type(X4LAN_JOIN_SAYS) == 'function' and X4LAN_JOIN_SAYS(text) or text
end
function UI.hotjoin()
  return type(X4LAN_RESYNC_JOIN) == 'table' and X4LAN_RESYNC_JOIN.hot == true
end
function UI.resync_text(s, host, asked)
  if type(s) ~= 'table' then
    return nil
  end
  local phase = s.phase
  -- the restart after a desync (docs/NETPLAY.md "Restart after a desync"): its launcher's own words for the phase
  if type(s.text) == 'string' and s.text ~= '' then
    return s.text, UI.RESYNC_COLORS[phase] or 'text_warning'
  end
  if phase == 'saving' then
    return "Resync: every player's PC saves the game...", 'text_warning'
  elseif phase == 'loading' then
    return 'Resync: every game is paused while player ' .. tostring(s.slot or '?') .. ' loads the world again...', 'text_warning'
  elseif phase == 'back' then
    return 'Resync: back in sync.', 'text_positive'
  elseif phase == 'failed' then
    return 'Resync failed' .. (s.why and (': ' .. tostring(s.why)) or '') .. '.', 'text_error'
  end
  if s.running then
    return 'Resync running...', 'text_warning'
  end
  if s.flagged then
    if s.by_itself then   -- the host's launcher does it (rejoin.py)
      return 'Out of sync: the game resyncs by itself after ' .. tostring(s.by_itself) .. ' minutes, ' .. (host and 'or now when you press Resync'
        or s.server and 'or now when a player types /resync in the chat' or 'or sooner when the host does it')
        .. ' (it is saved and loaded again for everyone, about 2 minutes).', 'text_warning'
    end
    -- nothing restarts by itself (rejoin.py): the host presses Resync when ready, the others ask the host
    return host and 'Out of sync: press Resync when you are ready (the game is saved and loaded again for everyone, about 2 minutes).'
      or 'Out of sync: only the host can resync. Ask the host to resync when ready (about 2 minutes for everyone).', 'text_warning'
  end
  if tonumber(s.long) then
    -- a long session (the probe's mp_menu.ids_watch): the runtime IDs one session can hand out run low; a resync starts afresh
    local left = s.long_left and (', ' .. tostring(s.long_left) .. ' left at this pace') or ''
    local head = 'A long game: ' .. math.floor(tonumber(s.long)) .. ' % of the object IDs one session can hand out are used' .. left .. '. '
    return head .. (host and 'Press Resync at a convenient moment: the game is saved and goes on for everyone from a fresh load (about 2 minutes).'
      or 'The host can resync at a convenient moment (about 2 minutes for everyone).'),
      tonumber(s.long) >= 95 and 'text_error' or 'text_warning'
  end
  if host then   -- in sync: the host's way out of a stuck game, asked once
    return asked and UI.RESYNC_ASK or UI.RESYNC_IN_SYNC, asked and 'text_warning' or 'text_normal'
  end
  return nil
end
-- A press whose button the next view replaces by its Cancel in the same place (Resync -> Cancel the resync): a click on
-- that Cancel within UI.SECOND_CLICK_S is the same press clicked twice and does nothing (lobbyfix-1, 11 Dec; the
-- Multiplayer page's own requests: lobby.second_click).
UI.SECOND_CLICK_S = 1.5
UI.pressed_at = {}
function UI.clock()
  if type(getElapsedTime) == 'function' then
    local ok, seconds = pcall(getElapsedTime)
    if ok and type(seconds) == 'number' then
      return seconds
    end
  end
  return nil
end
function UI.pressed(what)
  UI.pressed_at[what] = UI.clock()
end
function UI.second_click(what)
  local at, now = UI.pressed_at[what], UI.clock()
  if at and now and now >= at and now - at < UI.SECOND_CLICK_S then
    DebugError('[X4LAN] ' .. what .. ': a second click of the same press ignored (' .. string.format('%.1f', now - at) .. ' s)')
    return true
  end
  return false
end
-- The session page's Chat section (18 Dec, the owner: "people can't open the chat with / or \\"): the keys that open the
-- chat on this keyboard (info.chat.keys(): the chat's own names) and Open chat, which closes this menu and opens the
-- chat's box (the probe's info.chat.open: X4LAN_CHAT.open_input('page')), for a keyboard whose keys still do not.

-- The host's Restart from the last save (the probe's info.restart: host, state() -> {save, when, running, phase, text},
-- start(), ask()/asked(), line() the ended page's words; 10 Dec, the owner: "a similar /restart like command for situations
-- like last time where the game breaks"): every player back in the newest save of the session, no save of now. On the
-- session page (the host) it asks first: the second press within the probe's RESYNC_ASK_S restarts. On the ended page
-- (UI.restart_ended) every player reads who can restart, and the host's one press restarts (the session is over already).
UI.RESTART_TIP = 'Every player comes back in the newest save of this game: X4 closes and comes back by itself'
function UI.restart_save(s)
  return s.when and ('the save of ' .. tostring(s.when)) or 'the last save'
end
function UI.restart_ask_text(s)
  return 'Restart everyone from ' .. UI.restart_save(s) .. '? Progress since then is lost.'
end
function UI.restart_ended(ftable, cols, restart)
  if type(restart) ~= 'table' or type(restart.line) ~= 'function' then
    return
  end
  local row = ftable:addRow(false, {})
  UI.text(row, 2, cols - 1, function()
    local ok, text = pcall(restart.line)
    return ok and tostring(text or '') or ''
  end, 'info', {color = 'text_warning'})
  if restart.host and type(restart.start) == 'function' then
    row = ftable:addRow({id = 'x4lan_mp_restart'}, {})
    local ok, s = pcall(restart.state)
    UI.button(row, 3, 3, 'Restart from the last save', function()
      restart.start()
    end, not (ok and type(s) == 'table' and s.running), UI.RESTART_TIP, nil, 'text_positive')
  end
end

-- The session page's "Sync & network" section (the probe's info.sync from ui/native_gate_syncview.lua: lines() ->
-- {label, text, color, slot}, overlay() and toggle(); address(), address_shown(), show_address(on)): the relay's verdict,
-- the step, the digests, the speed, the connection's kind and the players, read again four times a second while the page
-- is open; the overlay's switch; and the address behind its own Show (off by default, never in the lines or the box).
-- Presentation only (docs/NETPLAY.md "Sync view").
UI.SYNC_KEY = 'Ctrl+Shift+S'

-- The host's Remove of a player (playtest 7 Dec item 17): the first press asks ("Sure?"), the second removes the player
-- (KICK|<slot>: the relay drops it at once and its page says the host removed it). asked() is the slot asked about, ask(slot)
-- sets it. "Sure?" stands where "Remove" stood: the same press clicked twice (UI.SURE_PAUSE_S) is no answer, and after
-- UI.SURE_HOLD_S the button is "Remove" again (26 Dec: a player was removed 15 s after they came, and nobody knew why).
UI.KICK_TIP = 'Remove this player from the game: press again to confirm'
UI.SURE_PAUSE_S = 0.5
UI.SURE_HOLD_S = 5
function UI.kick_button(row, col, slot, kick, asked, ask)
  local function since()   -- seconds since "Sure?" came up for this player, nil when it is not up
    local at = type(asked) == 'function' and asked() == slot and UI.kick_at and UI.now() - UI.kick_at
    return at and at < UI.SURE_HOLD_S and at or nil
  end
  return UI.button(row, col, 1, function() return since() and 'Sure?' or 'Remove' end, function()
    local at = since()
    if type(ask) ~= 'function' or (at and at >= UI.SURE_PAUSE_S) then
      kick(slot)
    elseif not at then
      UI.kick_at = UI.now()
      ask(slot)
    end
  end, true, UI.KICK_TIP, nil, since() and 'text_warning' or nil)
end

-- The friends who wait to come in (the safe way to join, letin.py: state.room, on the host's PC only). info.let_in(): the game
-- is saved and reloaded now; info.let_in(slot): this friend of a public game may come in, at the next reload.
UI.ROOM_TIP = 'Hotjoin: the game is saved now and loaded again for everybody, with the friends who are ready'
UI.ROOM_ASK_TIP = 'Let this player in (Hotjoin): the game is then saved and loaded again for everybody'


-- ---- the page during a game (the owner, 1 Jan 2027) ----------------------------------------------------------------
-- On it stands what one needs while playing: in sync or not, the join code, the players (who waits at the door on top),
-- sending credits, leaving. Two pages of their own hang on it, as X4's pages open each other (Back returns): Advanced stats
-- (UI.stats_view: every number there is) and Send report (UI.report_view). Autosave, SETA and the companies' relations are
-- set in the Host menu before the game, saving is X4's own save menu, the chat has its keys.
-- info comes from the probe (native_gate_probe.lua, mp_menu): options (X4's menu), view (nil, 'stats', 'report'), open(view).
UI.BIG = 46
UI.GAME_TITLES = {stats = 'Advanced stats', report = 'Send report'}

-- The frame as wide as X4's list pages (Load, Extensions).
function UI.widen(options, frame)
  local wide = tonumber(options.widthExtraWide)
  if wide and tonumber(frame.properties.width) and frame.properties.width < wide then
    frame.properties.width = wide
  end
  if type(frame.setBackground) == 'function' then
    frame:setBackground('solid', {color = UI.PANEL})
  end
end

-- Where the body starts: right under the head as it is now.
function UI.body_y(head)
  return head.properties.y + head:getVisibleHeight() + Helper.borderSize
end

-- The head (X4's title row) as wide as X4's list pages, with this title; returns where the body starts and its width.
function UI.wide(options, frame, head, title)
  UI.widen(options, frame)
  local width = tonumber(options.table.widthExtraWide) or options.table.width
  if tonumber(head.properties.width) and head.properties.width < width then
    head.properties.width = width
  end
  local named = head.rows and head.rows[1] and head.rows[1][2]
  if named and named.type == 'text' then   -- X4 draws the title of its own page
    named.properties.text = title or named.properties.text
    named.properties.titleColor = {r = 0, g = 0, b = 0, a = 0}   -- X4's line under it ends where its own, narrower table did
  end
  return UI.body_y(head), width
end

-- A table of the page's own in X4's frame, with the option menu's button, dropdown and edit box sizes.
function UI.sizes(ftable)   -- also for X4's own head table, whose rows the lobby and the progress page use
  if type(ftable.setDefaultCellProperties) ~= 'function' or type(ftable.setDefaultComplexCellProperties) ~= 'function' then
    return
  end
  for _, kind in ipairs({'button', 'dropdown'}) do
    ftable:setDefaultCellProperties(kind, {height = UI.ROW})
    ftable:setDefaultComplexCellProperties(kind, 'text', {x = 5, fontsize = UI.TEXT})
  end
end
function UI.body_table(frame, cols, x, y, width, height, tab_order)
  local ftable = frame:addTable(cols, {tabOrder = tab_order, x = x, y = y, width = width, maxVisibleHeight = height})
  UI.sizes(ftable)
  return ftable
end

function UI.big_button(row, col, span, text, action, active, tip, on_error, color)
  local cell = UI.cell(row, col, span)
  local properties = {active = type(active) == 'function' and active or active ~= false, height = UI.BIG}
  if type(tip) == 'string' and tip ~= '' then
    properties.mouseOverText = tip
  end
  cell:createButton(properties):setText(text, {halign = 'center', font = UI.FONT_BOLD, fontsize = 14, color = UI.color(color)})
  cell.handlers.onClick = function()
    local ok, why = pcall(action)
    if not ok and on_error then
      on_error(why)
    end
  end
  return cell
end

function UI.chain(head, ...)   -- the keyboard's and the controller's way through the screen's tables
  local tables = {head}
  for _, each in ipairs({...}) do
    if each then
      tables[#tables + 1] = each
    end
  end
  for index = 2, #tables do
    tables[index - 1].properties.nextTable = tables[index].index
    tables[index].properties.prevTable = tables[index - 1].index
  end
end

-- What the keyboard and the controller stand on. X4 takes the first table of the screen, which is the page's head: its back
-- arrow (seen in a real X4, 1 Jan 2027). A page opened anew begins at the first thing in it that can be pressed, and not at
-- one that changes the game for everybody; a page drawn again (a new list, a player who comes) keeps the place it had.
-- tables: {{name, table}, ...} in their order.
UI.NOT_FIRST = {x4lan_mp_resync = true, x4lan_mp_resync_offer = true, x4lan_mp_letin = true, x4lan_mp_friend1 = true,
  x4lan_mp_friend2 = true, x4lan_mp_friend3 = true}
function UI.note_focus()   -- right before the open page is drawn again
  local seen, kept = UI.focus, nil
  if seen and type(seen.frame) == 'table' and seen.frame.id and type(GetInteractiveObject) == 'function' then
    local now, rows, cols = GetInteractiveObject(seen.frame.id), Helper.currentTableRow or {}, Helper.currentTableCol or {}
    kept = {page = seen.page, at = 'head'}
    for _, each in ipairs(seen.tables) do
      local id = each[2].id
      if id and id == now then
        local row = each[2].rows[rows[id] or 0]
        kept.at, kept.row, kept.col = each[1], row and type(row.rowdata) == 'table' and row.rowdata.id or nil, cols[id]
      end
    end
  end
  UI.kept = kept
end
function UI.give_focus(frame, page, tables, options)
  local kept = UI.kept and UI.kept.page == page and UI.kept or nil
  UI.kept, UI.focus = nil, {frame = frame, page = page, tables = tables}
  if kept and kept.at == 'head' then
    return
  end
  local function choose(ftable, index, col)
    ftable.properties.defaultInteractiveObject = true
    ftable:setSelectedRow(index)
    if col then ftable:setSelectedCol(col) end
  end
  local back = options and options.preselectOption   -- the row that opened the page one comes back from
  local first, same
  for _, each in ipairs(tables) do
    for index, row in ipairs(each[2].rows or {}) do
      local id = type(row.rowdata) == 'table' and row.rowdata.id
      if id and (kept and kept.at == each[1] and kept.row == id or not kept and back == id) then
        return choose(each[2], index, kept and kept.col)
      elseif id and not UI.NOT_FIRST[id] then
        first = first or {each[2], index}
        if kept and kept.at == each[1] then same = same or {each[2], index} end   -- its row is gone: the same table's first
      end
    end
  end
  first = same or first
  if first then choose(first[1], first[2]) end
end

-- A page during a game: its foot (six equal columns, filled by foot(table)) at the frame's lower edge, its body above it.
function UI.game_tables(head, info, title, foot_rows)
  local options, frame = info.options, info.options.optionsFrame
  local y, width = UI.wide(options, frame, head, title)
  local geometry = options.table
  local bottom = geometry.y + geometry.height
  local foot = UI.body_table(frame, 6, geometry.x, y, width, geometry.height, 3)
  foot_rows(foot)
  foot.properties.y = bottom - foot:getVisibleHeight()
  local body = UI.body_table(frame, 5, geometry.x, y, width, math.max(Helper.scaleY(UI.BIG), foot.properties.y - y - 2 * Helper.borderSize), 2)
  body:setColWidthPercent(1, 3)
  body:setColWidthPercent(2, 34)
  body:setColWidthPercent(3, 24)
  body:setColWidthPercent(5, 16)
  UI.chain(head, body, foot)
  UI.drawn_tables = {{'body', body}, {'foot', foot}}
  return body, foot
end

function UI.game_section(body, title, right)
  body:addEmptyRow(UI.SECTION / 2)
  UI.section(body, 5, title, right, 1, right and 1 or nil)
  UI.line(body, 5, 1)
end

function UI.called(what, default)   -- a function of the probe's, or the default when it fails or is not there
  if type(what) ~= 'function' then
    return default
  end
  local ok, value = pcall(what)
  if ok and value ~= nil then
    return value
  end
  return default
end

-- The one line on top: in sync or not, in words. Returns the text, its colour and what its button does ('now', 'cancel', nil).
UI.LONG_PCT = 95   -- a long game says so here from this share of X4's object numbers on (before: Advanced stats alone)
function UI.sync_words(info)
  if info.left then
    return 'You left the session.', 'text_warning'
  elseif not UI.called(info.active, false) then
    return 'The session has ended.', 'text_warning'
  end
  local resync = type(info.resync) == 'table' and info.resync or {}
  local s = UI.called(resync.state, {})
  local may = resync.host or (s.server and resync.anybody) or false
  if s.running or s.phase then
    local text, color = UI.resync_text(s, resync.host, false)
    return UI.says(text or 'Resync running...'), color or 'text_warning', resync.host and s.running and resync.cancel and 'cancel' or nil
  elseif s.flagged then
    local left = tonumber(UI.called(resync.left))
    if left then
      left = math.max(0, math.ceil(left))
      return 'Out of sync. ' .. (left > 0 and string.format('Resyncs by itself in %d:%02d', math.floor(left / 60), left % 60)
        or 'Resyncs by itself now'), 'text_warning', may and 'now' or nil
    end
    return may and 'Out of sync.' or 'Out of sync. Only the host can resync.', 'text_warning', may and 'now' or nil
  elseif (tonumber(s.long) or 0) >= UI.LONG_PCT then
    return 'A long game: ' .. math.floor(s.long) .. " % of X4's object numbers are used. "
      .. (may and 'Resync at a quiet moment.' or 'The host can resync at a quiet moment.'), 'text_warning',
      may and 'now' or nil
  end
  return 'In sync', 'text_positive'
end
-- What that line's row is drawn by: the page is drawn again when it changes (the probe's mp_menu_tick).
function UI.sync_key(info)
  local _, color, act = UI.sync_words(info)
  local s = UI.called(type(info.resync) == 'table' and info.resync.state, {})
  return tostring(color) .. ' ' .. tostring(act) .. ' ' .. tostring(type(s.offer) == 'table' and s.offer.tick) .. ' ' .. tostring(UI.called(info.mods))
end

function UI.sync_line(body, info)
  local resync = type(info.resync) == 'table' and info.resync or {}
  local _, _, act = UI.sync_words(info)
  local row = body:addRow(act and {id = 'x4lan_mp_resync'} or false, {fixed = true, bgColor = UI.color('optionsmenu_cell_background')})
  local function color()
    local _, name = UI.sync_words(info)
    return UI.color(name)
  end
  UI.text(row, 1, act and 4 or 5, function() return (UI.sync_words(info)) end, 'title', {color = color})
  if act == 'cancel' then
    UI.button(row, 5, 1, 'Cancel', function()
      if not UI.second_click('resync') then   -- the press that put this button there, clicked twice (lobbyfix-1)
        resync.cancel()
      end
    end, true, UI.hotjoin() and 'End the running Hotjoin: the game goes on at once, without the friend'
      or 'End the running resync: every game goes on at once, the parted player stays out of sync')
  elseif act then
    UI.button(row, 5, 1, 'Resync now', function()
      UI.pressed('resync')
      resync.start()
    end, true, UI.RESYNC_TIP, nil, 'text_positive')
  end
  local mods = UI.called(info.mods)   -- whose mods differ: why this game parted, so it stands on the page itself
  if type(mods) == 'string' and mods ~= '' then
    row = body:addRow(false, {fixed = true})
    UI.text(row, 1, 5, mods, 'warning')
  end
  -- X4 refuses the resync's save for a minute (a call or cutscene): the launcher offers the last earlier save, the host's choice
  local s = UI.called(resync.state, {})
  if resync.host and s.running and type(s.offer) == 'table' and type(resync.offer) == 'function' then
    row = body:addRow({id = 'x4lan_mp_resync_offer'}, {})
    UI.text(row, 1, 4, "Or restart from the last save ('" .. tostring(s.offer.label or '?') .. "'): play since then is lost.", 'label')
    UI.button(row, 5, 1, 'Take that save', function() resync.offer() end, true,
      UI.says('The resync goes on from this earlier save instead of waiting for the save of now'))
  end
end

-- A name as the page draws it: one line, no field separator.
function UI.plain_name(name)
  return type(name) == 'string' and (name:gsub('[%c|]', ' '):gsub('^%s+', ''):gsub('%s+$', '')) or ''
end

-- Who waits at the door (state.room, letin.py): a row each, with the host's LET IN for those the host is asked about; and
-- when the others come in by themselves, with Let them in now.
function UI.door_rows(body, room, let_in)
  local may = 0
  for index, one in ipairs(type(room) == 'table' and type(room.friends) == 'table' and room.friends or {}) do
    if type(one) == 'table' then
      local ask = one.ask == true and type(let_in) == 'function' and room.no ~= true
      local row = body:addRow(ask and {id = 'x4lan_mp_friend' .. index} or false, {bgColor = UI.color('optionsmenu_cell_background')})
      local name = UI.plain_name(one.name)
      UI.square(row, 1, 'text_warning')
      UI.text(row, 2, 1, (name ~= '' and name or 'A friend') .. ' waits at the door', 'strong', {color = 'text_warning'})
      UI.text(row, 3, 2, one.ready and 'Ready' or 'Getting ready', 'label', {color = one.ready and 'text_positive' or 'text_lowlight'})
      if ask then
        UI.button(row, 5, 1, 'LET IN', function() let_in(tonumber(one.slot)) end, true, UI.ROOM_ASK_TIP, nil, 'text_positive')
      elseif one.ready then
        may = may + 1
      end
    end
  end
  if type(room) ~= 'table' or type(room.friends) ~= 'table' or #room.friends == 0 then
    return
  end
  local left = tonumber(room.left)
  if room.no == true and not room.under_way then   -- (letin.Door.refused)
    UI.text(body:addRow(false, {}), 2, 4, 'This game makes no saves while it runs, so nobody can be let in. They come in when you '
      .. 'restart it from its last save.', 'info')
  elseif room.under_way or left then
    local now = not room.under_way and may > 0 and type(let_in) == 'function'
    local row = body:addRow(now and {id = 'x4lan_mp_letin'} or false, {})
    UI.text(row, 2, now and 3 or 4, room.under_way and (UI.hotjoin() and 'Hotjoin: t' or 'T') .. 'he game is being saved and loaded again.'
      or 'Hotjoin: the game reloads for everybody in ' .. (left > 90 and math.ceil(left / 60) .. ' minutes.' or math.floor(left) .. ' s.'), 'info')
    if now then
      UI.button(row, 5, 1, 'Let them in now', function() let_in() end, true, UI.ROOM_TIP)
    end
  end
end

-- The players: colour, name, host or you, company; only when it applies what is the matter; the host's Remove (asks once).
-- No row says where a player is (the owner).
function UI.player_rows(body, info, state)
  local players = type(state.players) == 'table' and state.players or {}
  local total = tonumber(info.clients)
  UI.game_section(body, 'Players', total and (#players .. ' of ' .. math.floor(total)) or tostring(#players))
  UI.door_rows(body, state.room, info.let_in)
  for index, player in ipairs(players) do
    if type(player) == 'table' then
      local slot = tonumber(player.slot) or index
      local you = slot == info.slot
      local kick = not you and not player.host and type(info.kick) == 'function'
      local row = body:addRow(kick and {id = 'x4lan_mp_player' .. slot} or false, {})
      local color = type(info.color) == 'function' and UI.called(function() return info.color(slot) end) or nil
      UI.square(row, 1, color, 'Player ' .. slot)
      local name = UI.plain_name(player.name)
      local role = player.host and (you and 'Host, you' or 'Host') or you and 'You' or nil
      UI.text(row, 2, 1, (name ~= '' and name or 'Player ' .. slot) .. (role and '   (' .. role .. ')' or ''), you and 'strong' or 'label',
        you and {color = 'text_player_current'} or nil, 'Player ' .. slot)
      UI.text(row, 3, 1, type(info.company) == 'function' and UI.called(function() return info.company(slot) end, '') or '', 'label',
        {color = 'text_lowlight'})
      UI.text(row, 4, kick and 1 or 2, function()
        return type(info.slow) == 'function' and not you and UI.called(function() return info.slow(slot) end, false) and 'slow connection' or ''
      end, 'label', {color = 'text_warning'})
      if kick then
        UI.kick_button(row, 5, slot, info.kick, info.kick_asked, info.ask_kick)
      end
    end
  end
end

function UI.grouped(number)
  local text = string.format('%.0f', math.floor(tonumber(number) or 0))
  return (text:reverse():gsub('(%d%d%d)', '%1,'):reverse():gsub('^,', ''))
end
-- Whole credits as a player types them: 50000, 50,000, 50.000 or 50 000; nil for anything else (1.5 is no 15).
function UI.credits_of(text)
  text = tostring(text or ''):gsub('^%s+', ''):gsub('%s+$', '')
  if text:match('^%d+$') then
    return tonumber(text)
  end
  local head, mark = text:match("^(%d%d?%d?)([,%.' ])")
  if not head then
    return nil
  end
  local rest = text:sub(#head + 1)
  local digits = head
  while rest ~= '' do
    local three = rest:sub(1, 1) == mark and rest:match('^.(%d%d%d)')
    if not three then
      return nil
    end
    digits, rest = digits .. three, rest:sub(5)
  end
  return tonumber(digits)
end

-- Send credits (the owner: "just have a send credits with a dropdown to select the player"): one line, one press. Own
-- companies alone; in one shared company the money is everybody's, and the line is not there.
UI.CREDITS_TIP = 'Whole credits from your company\'s account. It cannot be undone. '
function UI.credit_rows(body, tr)
  if type(tr) ~= 'table' or not UI.called(tr.own, false) then
    return
  end
  local list = UI.called(tr.receivers, {})
  if type(list) ~= 'table' or #list == 0 then
    return
  end
  UI.game_section(body, 'Send credits')
  local choices, current = {}, nil
  for _, p in ipairs(list) do
    local company = UI.plain_name(p.company)
    choices[#choices + 1] = {id = tostring(p.slot), text = UI.plain_name(p.name) .. (company ~= '' and '  (' .. company .. ')' or ''),
      icon = '', displayremoveoption = false}
    if tr.to() == p.slot then
      current = tostring(p.slot)
    end
  end
  current = current or choices[1].id
  local function over()
    local credits, have = UI.credits_of(tr.amount()), tonumber(UI.called(tr.balance))
    return credits ~= nil and have ~= nil and credits > have
  end
  local row = body:addRow({id = 'x4lan_mp_credits'}, {})
  UI.dropdown(row, 1, 2, choices, current, function(id) tr.set_to(tonumber(id)) end, true,
    tr.stations and UI.TRANSFER_MAP or UI.TRANSFER_MAP_SHIP)
  local cell = UI.cell(row, 3, 1)
  UI.edit(cell, {name = 'Credits', hint = 'Amount', max = 16, get = tr.amount, set = tr.set_amount, typing = tr.typing, tip = UI.CREDITS_TIP})
  UI.text(row, 4, 1, function()
    local said = UI.called(tr.said)
    if said then
      return said
    end
    local have = tonumber(UI.called(tr.balance))
    return have and 'You have ' .. UI.grouped(have) .. ' Cr' or ''
  end, 'label', {halign = 'right', color = function()
    local said, good = nil, nil
    if type(tr.said) == 'function' then
      said, good = tr.said()
    end
    return UI.color(said and (good and 'text_positive' or 'text_warning') or over() and 'text_warning' or 'text_lowlight')
  end})
  local send = UI.button(row, 5, 1, 'SEND', function()
    local credits = UI.credits_of(tr.amount())
    if credits and credits > 0 and not over() and not UI.second_click('credits') then   -- a double click sends once
      UI.pressed('credits')
      tr.send(tr.to() or tonumber(current), credits)
    end
  end, true, UI.CREDITS_TIP .. (tr.stations and UI.TRANSFER_MAP or UI.TRANSFER_MAP_SHIP))
  send.properties.active = function()
    return (UI.credits_of(tr.amount()) or 0) > 0 and not over()
  end
end

-- LEAVE (asks once) and the small buttons below it: Restart from the last save (the host, asks once), Send report,
-- Advanced stats.
function UI.game_foot(foot, info)
  local can_leave = not info.left and UI.called(info.active, false)
  local row
  if info.confirming then
    UI.text(foot:addRow(false, {}), 1, 6, info.hosts and "Leave? You host: the game is saved on the others' PCs and ends for them too."
      or 'Leave? The others play on without you; this game pauses.', 'warning', {halign = 'center'})
    row = foot:addRow({id = 'x4lan_mp_leave_confirm'}, {})
    UI.big_button(row, 2, 2, 'LEAVE', function() info.leave() end, can_leave, 'Stop taking part now', nil, 'text_warning')
    UI.big_button(row, 4, 2, 'STAY', function() info.confirm(false) end, true)
  else
    row = foot:addRow({id = 'x4lan_mp_leave'}, {})
    UI.big_button(row, 3, 2, 'LEAVE', function() info.confirm(true) end, can_leave,
      info.hosts and "Stop taking part: you host, so the game is saved on the others' PCs and ends for them too"
        or 'Stop taking part: the others play on without you, this game pauses')
  end
  foot:addEmptyRow(UI.SECTION / 2)
  local restart = type(info.restart) == 'table' and type(info.restart.state) == 'function' and info.restart.host and info.restart or nil
  local function asked()
    return restart ~= nil and UI.called(restart.asked, false) == true
  end
  if restart and (asked() or UI.called(restart.state, {}).running) then
    UI.text(foot:addRow(false, {}), 1, 6, function()
      local s = UI.called(restart.state, {})
      if s.running then
        return s.phase == 'restarting' and tostring(s.text or '') or 'Restarting...'
      end
      return asked() and UI.restart_ask_text(s) or ''
    end, 'warning')
  end
  UI.line(foot, 6, 1)
  row = foot:addRow({id = 'x4lan_mp_foot'}, {})
  local col = 1
  if restart then
    UI.button(row, col, 1, function() return asked() and 'Yes, restart' or 'Restart from the last save' end, function()
      if UI.called(restart.state, {}).running then
        return
      end
      if asked() or type(restart.ask) ~= 'function' then
        if not (asked() and UI.second_click('restart ask')) then   -- double-clicked: its 'Yes, restart' not taken (lobbyfix-1)
          restart.start()
        end
      else
        UI.pressed('restart ask')
        restart.ask()
      end
    end, not UI.called(restart.state, {}).running, 'If the game breaks. ' .. UI.RESTART_TIP)
    col = col + 1
  end
  UI.button(row, col, 1, 'Send report', function() info.open('report') end, true, UI.REPORT_TIP)
  UI.button(row, col + 1, 1, 'Advanced stats', function() info.open('stats') end, true,
    'Step, digest, speed, every player\'s connection, the sync box on the screen')
end

-- What the launcher says about the code (state.code_note: text, home, hint, copied; homecode.py). home: the code is not for
-- everybody, because the lobby server was not reached; hint: the line under the code, what to do now; copied: only of a code
-- that works everywhere, which came later; false: nothing to say. A launcher that sends no such field: the code itself is looked at, X4MP- with an address that no one
-- outside the host's network reaches.
UI.CODE_NOTE = 'This code only works in your home network. A friend somewhere else cannot use it.'
function UI.code_note(state)
  local said = state.code_note
  if said ~= nil then
    return type(said) == 'table' and type(said.text) == 'string' and said.text ~= '' and said or nil
  end
  local a, b = tostring(state.invite or state.code or ''):match('^X4MP%-(%d+)%.(%d+)%.%d+%.%d+%-')
  a, b = tonumber(a), tonumber(b)
  if a and (a == 10 or a == 127 or a == 192 and b == 168 or a == 172 and b >= 16 and b <= 31 or a == 169 and b == 254) then
    return {text = UI.CODE_NOTE, home = true, hint = 'For players in your home network: press Copy.'}
  end
end

function UI.game_view(head, info)
  local state = type(info.lobby) == 'table' and info.lobby or {}
  local body = UI.game_tables(head, info, 'Multiplayer', function(foot) UI.game_foot(foot, info) end)
  UI.sync_line(body, info)
  local code = type(state.code) == 'string' and state.code ~= '' and state.code or nil
  if code or state.invite then
    body:addEmptyRow(UI.SECTION / 2)
    local short = code and #code <= 12
    local row = body:addRow({id = 'x4lan_mp_copy'}, {})
    UI.text(row, 1, 2, short and 'Join code' or 'Invite code', 'label')
    UI.text(row, 3, 2, short and code or 'press Copy and send it', short and 'title' or 'label', short and {font = UI.FONT_CODE} or nil, not short and (code or state.invite) or nil)
    UI.button(row, 5, 1, function() return UI.called(info.copied, false) and 'Copied' or 'Copy' end, info.copy, true,
      'Put the code on the clipboard to send it to another player')
    local note = UI.code_note(state)
    if note and note.home then
      UI.text(body:addRow(false, {}), 1, 5, note.text, 'warning')
    end
  end
  UI.player_rows(body, info, state)
  UI.credit_rows(body, info.transfer)
end

-- Advanced stats: every line of the sync view (native_gate_syncview.lua), the ways the players' PCs reach each other, the
-- box on the screen, the address (hidden), and all of it as text on the clipboard.
function UI.stats_rows(info)   -- {label, text, color}, live
  local out = {}
  for _, line in ipairs(UI.called(type(info.sync) == 'table' and info.sync.lines, {})) do
    out[#out + 1] = line
  end
  local state = type(info.lobby) == 'table' and info.lobby or {}
  local way, _, ping, ping_ms = UI.connection(state.network)
  out[#out + 1] = {label = 'Connection', text = (way or 'Relay') .. (ping and '   ' .. ping or ''), color = UI.ping_color(ping_ms)}
  for _, path in ipairs(type(state.p2p_paths) == 'table' and state.p2p_paths or {}) do
    local i, j = tostring(type(path) == 'table' and path.pair or ''):match('^(%d+)%-(%d+)$')
    if i and UI.P2P_TIPS[path.way] then
      out[#out + 1] = {label = '', text = 'players ' .. i .. ' and ' .. j .. ': ' .. path.way}
    end
  end
  out[#out + 1] = {label = 'Playing for', text = tostring(UI.called(info.minutes, '-'))}
  local s = UI.called(type(info.resync) == 'table' and info.resync.state, {})
  if tonumber(s.long) then
    out[#out + 1] = {label = 'Object numbers', text = math.floor(s.long) .. ' % used' .. (s.long_left and ', ' .. tostring(s.long_left) .. ' left at this pace' or '')}
  end
  return out
end
function UI.stats_text(info)   -- for a report: no address, and the players as numbers
  local out = {UI.NAME .. ', Advanced stats'}
  for _, line in ipairs(UI.stats_rows(info)) do
    local text = tostring(line.text or '')
    if line.slot then
      text = text:gsub('^(%d+) .-   +', '%1   ', 1)
    end
    out[#out + 1] = string.format('%-15s %s', tostring(line.label or ''), text)
  end
  return table.concat(out, '\n')
end
-- A Back button: X4's own Back, with nothing of ours left on the stack (a tail call). X4 refuses its online calls while one
-- of our functions called the page that asks (its Settings list does; seen 1 Jan 2027 as an X4 error line: 'Restricted
-- function ... called from non-verified source').
function UI.to_x4(cell, options)
  if type(cell) == 'table' and cell.handlers and type(options) == 'table' and type(options.onCloseElement) == 'function' then
    cell.handlers.onClick = function() return options.onCloseElement('back') end
  end
  return cell
end
function UI.back_foot(info)
  return function(foot)
    UI.line(foot, 6, 1)
    foot:addEmptyRow(Helper.borderSize)
    UI.to_x4(UI.big_button(foot:addRow({id = 'x4lan_mp_back'}, {}), 1, 1, 'Back', function() info.back() end, true), info.options)
  end
end
UI.BOX_SIZES = {off = 'Off', full = 'On', line = 'One line'}
function UI.stats_view(head, info)
  local body = UI.game_tables(head, info, UI.GAME_TITLES.stats, UI.back_foot(info))
  local cache = {at = -1, rows = {}}
  local function rows()
    local t = UI.now()
    if t - cache.at >= 0.25 or cache.at < 0 then
      cache.at, cache.rows = t, UI.stats_rows(info)
    end
    return cache.rows
  end
  for i = 1, #rows() do
    local row = body:addRow(false, {})
    UI.text(row, 1, 2, function() return tostring((rows()[i] or {}).label or '') end, 'label', {color = 'text_lowlight'})
    UI.text(row, 3, 3, function() return tostring((rows()[i] or {}).text or '') end, 'mono', {color = function()
      return UI.color((rows()[i] or {}).color or 'text_normal')
    end})
  end
  local sync = type(info.sync) == 'table' and info.sync or {}
  local row
  if type(info.map) == 'function' then
    UI.game_section(body, 'Dynamic sectors')
    row = body:addRow({id = 'x4lan_mp_map'}, {})
    UI.text(row, 1, 4, 'Whose PC works out which sector, as a map', 'label')
    UI.button(row, 5, 1, 'Open the map', function() info.open('map') end, true, "The sectors in the players' colours, and each player's bubble")
  end
  UI.game_section(body, 'For videos and for help')
  if type(sync.toggle) == 'function' then
    row = body:addRow({id = 'x4lan_mp_syncview'}, {})
    UI.text(row, 1, 4, 'A small box on the screen: in sync, speed, players', 'label', nil, 'At the top right (' .. UI.SYNC_KEY .. ' in the game)')
    UI.button(row, 5, 1, function() return UI.BOX_SIZES[UI.called(sync.overlay, 'off')] or 'Off' end, function() sync.toggle() end, true,
      'Off, the whole box, or its first line alone for a video (' .. UI.SYNC_KEY .. ' in the game)')
  end
  -- The relay's address, for a support request only: hidden until Show is pressed on this page (off at every start), and
  -- never in the lines above, in the text of Copy all or in the box, so a video of the game does not show the host's address.
  if type(sync.address) == 'function' and type(sync.address_shown) == 'function' and type(sync.show_address) == 'function' then
    row = body:addRow({id = 'x4lan_mp_address'}, {})
    UI.text(row, 1, 2, 'Address', 'label', nil, 'The address this game sends to, for a support request. Hidden by default: a video or stream would show it.')
    UI.text(row, 3, 2, function() return sync.address_shown() and tostring(sync.address() or '-') or 'hidden' end, 'mono', {color = 'text_lowlight'})
    UI.button(row, 5, 1, function() return sync.address_shown() and 'Hide' or 'Show' end, function() sync.show_address(not sync.address_shown()) end, true,
      'Show the address for a support request; hide it again before a video or stream')
  end
  if type(info.copy_text) == 'function' then
    row = body:addRow({id = 'x4lan_mp_copyall'}, {})
    UI.text(row, 1, 4, 'Everything on this page as text, for a report', 'label', nil, 'Without the address and without names')
    UI.button(row, 5, 1, function() return UI.called(info.text_copied, false) and 'Copied' or 'Copy all' end,
      function() info.copy_text(UI.stats_text(info)) end, true, 'Put it on the clipboard')
  end
end

-- ---- who works out what: the sectors and the players' bubbles -------------------------------------------------------
-- The owner, 1 Jan 2027: "a special overview to show how various sectors are being split between players as well like a map
-- ... also for the sectors map show the player bubbles". A page on Advanced stats: a hexagon a sector at its place on X4's
-- map, in the colour of the player whose PC works it out, white where every PC does; each player's bubble (the sectors near
-- them, by the very table the split is made by) as a line round them, and a mark where they are. Read only, this PC's own
-- numbers (native_gate_syncview.lua M.map); drawn with X4's own graph widget. info.map() -> {sectors = {{name, x, y, slot,
-- near, here, since, opening}}, spacing}, nil in a game that shares no sectors.
UI.GAME_TITLES.map = 'Who works out what'
UI.MAP_OFF = 'Dynamic sectors are off in this game: every PC works out every sector.'
UI.MAP_WAIT = 'Every PC works out every sector just now: a game begins, or somebody is joining.'
UI.MAP_WORDS = 'Each PC works out its own sectors and tells the others. Where the bubbles of two players touch, every PC works the '
  .. 'sector out itself. The ms are what a PC works on one step: about alike is fair.'
UI.MAP_OPEN = {r = 232, g = 236, b = 240, a = 100}

function UI.slot_bit(mask, slot)   -- player 1 = 1, 2 = 2, 3 = 4, 4 = 8 ...
  return math.floor((tonumber(mask) or 0) / 2 ^ (slot - 1)) % 2 == 1
end

-- The line round some places, `out` away from them, closed: a polygon of `sides` sides, each against the outermost place in
-- its direction (so it never cuts one off, whatever the number of sides), side + 1 points.
function UI.map_hull(places, out, sides)
  if #places == 0 then
    return {}
  end
  local lines = {}
  for k = 0, sides - 1 do
    local angle = (k + 0.5) * 2 * math.pi / sides
    local c, s, far = math.cos(angle), math.sin(angle), nil
    for _, place in ipairs(places) do
      far = math.max(far or -math.huge, place.x * c + place.y * s)
    end
    lines[k] = {c = c, s = s, far = far + out}
  end
  local hull = {}
  for k = 0, sides - 1 do   -- where a side meets the next one
    local a, b = lines[k], lines[(k + 1) % sides]
    local cross = a.c * b.s - a.s * b.c
    hull[#hull + 1] = {x = (a.far * b.s - b.far * a.s) / cross, y = (b.far * a.c - a.far * b.c) / cross}
  end
  hull[#hull + 1] = hull[1]
  return hull
end

-- X4 draws 200 points in a graph, one graph a page, and leaves out whole records that do not fit (READ, and seen in a real
-- X4 on 1 Jan 2027: 152 sectors, two bubbles missing). The sectors come first, then what is left is shared by the players:
-- the sides of a bubble (4 to 16) and a mark of one point or two. A galaxy with more sectors than fit: those farthest from
-- every player are left out and the page says how many.
UI.MAP_POINTS = 200
function UI.map_share(sectors, players)
  local here, near = {}, {}
  for _, s in ipairs(sectors) do
    for slot = 1, players do
      if UI.slot_bit(s.here, slot) then here[slot] = s end
      if UI.slot_bit(s.near, slot) then near[slot] = true end
    end
  end
  local present = 0
  for slot = 1, players do
    present = present + ((here[slot] or near[slot]) and 1 or 0)
  end
  local shown, out = sectors, math.max(0, #sectors - (UI.MAP_POINTS - 6 * present))
  if out > 0 then
    local order = {}
    for index, s in ipairs(sectors) do
      local far = math.huge
      for _, h in pairs(here) do
        far = math.min(far, (s.x - h.x) ^ 2 + (s.y - h.y) ^ 2)
      end
      order[index] = {s = s, far = s.near ~= 0 and -1 or far, index = index}
    end
    table.sort(order, function(a, b) return a.far < b.far or a.far == b.far and a.index < b.index end)
    shown = {}
    for index = 1, #sectors - out do
      shown[index] = order[index].s
    end
  end
  local each = present > 0 and math.floor((UI.MAP_POINTS - #shown) / present) or 0
  local ring = each >= 10
  return shown, out, math.max(4, math.min(16, each - (ring and 3 or 2))), ring, here
end

-- The part of the galaxy the map shows, for a picture of this shape: x and y from, to, and pixels a unit.
function UI.map_frame(sectors, spacing, width, height)
  local x1, x2, y1, y2
  for _, s in ipairs(sectors) do
    x1, x2 = math.min(x1 or s.x, s.x), math.max(x2 or s.x, s.x)
    y1, y2 = math.min(y1 or s.y, s.y), math.max(y2 or s.y, s.y)
  end
  local pad = spacing * 1.2
  x1, x2, y1, y2 = x1 - pad, x2 + pad, y1 - pad, y2 + pad
  local scale = math.min(width / (x2 - x1), height / (y2 - y1))
  local spare_x, spare_y = (width / scale - (x2 - x1)) / 2, (height / scale - (y2 - y1)) / 2
  return x1 - spare_x, x2 + spare_x, y1 - spare_y, y2 + spare_y, scale
end

function UI.map_color(info, slot)
  local c = slot > 0 and type(info.color) == 'function' and UI.called(function() return info.color(slot) end) or nil
  return type(c) == 'table' and tonumber(c.r) and {r = c.r, g = c.g, b = c.b, a = 100} or UI.MAP_OPEN
end

-- A sector is drawn in a darker shade of its player's colour: the bubble and the mark in the colour itself stand out on it.
function UI.map_dark(c)
  return {r = math.floor(c.r * 0.5), g = math.floor(c.g * 0.5), b = math.floor(c.b * 0.5), a = 100}
end

function UI.map_tip(info, s, step, hz)
  local who = 'Every PC works it out'
  if s.slot > 0 then
    who = UI.map_player(info, s.slot) .. "'s PC works it out"
  end
  local minutes = tonumber(s.since) and step and math.floor((step - s.since) / hz / 60)
  return (s.name or 'A sector you have not found') .. ': ' .. who
    .. (minutes and minutes >= 1 and ', for ' .. minutes .. (minutes == 1 and ' minute' or ' minutes') or '')
    .. (s.opening and ', being handed over' or '')
end
function UI.map_player(info, slot)
  for index, player in ipairs(type(info.lobby) == 'table' and type(info.lobby.players) == 'table' and info.lobby.players or {}) do
    if (tonumber(player.slot) or index) == slot and UI.plain_name(player.name) ~= '' then
      return UI.plain_name(player.name)
    end
  end
  return 'Player ' .. slot
end

function UI.map_graph(row, info, map, width, height)
  local x1, x2, y1, y2, scale = UI.map_frame(map.sectors, map.spacing, width, height)
  local graph = row[1]:createGraph({width = width, height = height, scaling = false})
  local clear = {r = 0, g = 0, b = 0, a = 0}
  graph:setXAxis({startvalue = x1, endvalue = x2, granularity = x2 - x1, offset = 0, grid = false, color = clear, gridcolor = clear})
  graph:setYAxis({startvalue = y1, endvalue = y2, granularity = y2 - y1, offset = 0, grid = false, color = clear, gridcolor = clear})
  local size = math.max(6, math.floor(map.spacing * scale * 0.82))
  local players = tonumber(info.clients) or 0
  local shown, left_out, sides, ring, where = UI.map_share(map.sectors, players)
  for slot = 0, players do
    local record
    for _, s in ipairs(shown) do
      if s.slot == slot then
        record = record or graph:addDataRecord({markertype = UI.MAP_MARKER, markersize = size, markercolor = UI.map_dark(UI.map_color(info, slot))})
        record:addData(s.x, s.y, nil, UI.map_tip(info, s, map.step, map.hz))
      end
    end
  end
  for slot = 1, players do   -- the bubbles, and where each player is
    local near, here = {}, where[slot]
    for _, s in ipairs(map.sectors) do
      if UI.slot_bit(s.near, slot) then near[#near + 1] = s end
    end
    local color = UI.map_color(info, slot)
    if #near > 0 then
      local line = graph:addDataRecord({linetype = 'normal', linewidth = 4, linecolor = color, mouseOverText = UI.map_player(info, slot)})
      for _, p in ipairs(UI.map_hull(near, map.spacing * (0.62 + 0.05 * slot), sides)) do   -- two bubbles on the same sectors stay apart
        line:addData(p.x, p.y)
      end
    end
    if here then
      local beside = 0
      for other = 1, slot - 1 do
        beside = beside + (UI.slot_bit(here.here, other) and 1 or 0)
      end
      local x = here.x + beside * map.spacing * 0.3
      local tip = UI.map_player(info, slot) .. (here.name and ', in ' .. here.name or '')
      local marks = ring and {{0.66, {r = 8, g = 14, b = 20, a = 100}}, {0.44, color}} or {{0.5, color}}
      for _, mark in ipairs(marks) do
        graph:addDataRecord({markertype = 'diamond',   -- (X4 draws its 'circle' stretched, as a blob: seen 1 Jan 2027)
          markersize = math.max(5, math.floor(size * mark[1])), markercolor = mark[2]})
          :addData(x, here.y, nil, tip)
      end
    end
  end
  return graph, left_out
end
UI.MAP_MARKER = 'square'

function UI.map_view(head, info)
  local options, frame = info.options, info.options.optionsFrame
  local y, width = UI.wide(options, frame, head, UI.GAME_TITLES.map)
  local geometry = options.table
  local foot = UI.body_table(frame, 6, geometry.x, y, width, geometry.height, 3)
  UI.back_foot(info)(foot)
  foot.properties.y = geometry.y + geometry.height - foot:getVisibleHeight()
  local map, why = nil, nil
  if type(info.map) == 'function' then
    local ok
    ok, map, why = pcall(info.map)
    if not ok then
      map, why = nil, nil
    end
  end
  if not map then
    local body = UI.body_table(frame, 5, geometry.x, y, width, geometry.height, 2)
    UI.text(body:addRow(false, {}), 1, 5, why == 'wait' and UI.MAP_WAIT or UI.MAP_OFF, 'body')
    UI.chain(head, foot)
    UI.drawn_tables = {{'foot', foot}}
    return
  end
  local gap = Helper.scaleX(20)
  local side = math.floor(width * 0.31)
  local wide, high = width - side - gap, foot.properties.y - y - 2 * Helper.borderSize
  local left = UI.body_table(frame, 1, geometry.x, y, wide, high, 0)
  local _, left_out = UI.map_graph(left:addRow(false, {}), info, map, wide, high)
  local right = UI.body_table(frame, 4, geometry.x + wide + gap, y, side, high, 2)
  right:setColWidthPercent(1, 8)
  right:setColWidthPercent(3, 27)
  right:setColWidthPercent(4, 23)
  UI.section(right, 4, 'Players', nil, 1)
  UI.line(right, 4, 1)
  local counts, here = {}, {}
  for _, s in ipairs(map.sectors) do
    counts[s.slot] = (counts[s.slot] or 0) + 1
    for slot = 1, tonumber(info.clients) or 0 do
      if UI.slot_bit(s.here, slot) then here[slot] = s end
    end
  end
  for slot = 1, tonumber(info.clients) or 0 do
    local row = right:addRow(false, {})
    UI.square(row, 1, UI.map_color(info, slot))
    UI.text(row, 2, 1, UI.map_player(info, slot), slot == info.slot and 'strong' or 'label')
    UI.text(row, 3, 1, (counts[slot] or 0) .. ' sectors', 'label', {halign = 'right'})
    UI.text(row, 4, 1, function()
      local ms = type(info.step_ms) == 'function' and UI.called(function() return info.step_ms(slot) end)
      return ms and ms .. ' ms' or ''
    end, 'label', {halign = 'right', color = 'text_lowlight'}, 'What this PC works on one step, waiting not counted')
    if here[slot] and here[slot].name then
      UI.text(right:addRow(false, {}), 2, 3, 'in ' .. here[slot].name, 'info')
    end
  end
  local row = right:addRow(false, {})
  UI.square(row, 1, UI.MAP_OPEN)
  UI.text(row, 2, 1, 'Every PC', 'label', {color = 'text_lowlight'}, 'Every PC works these sectors out itself')
  UI.text(row, 3, 1, (counts[0] or 0) .. ' sectors', 'label', {halign = 'right'})
  right:addEmptyRow(UI.SECTION / 2)
  UI.text(right:addRow(false, {}), 1, 4, "A line round some sectors is a player's bubble: their sector and one jump around it. The diamond is where they are.", 'info')
  UI.text(right:addRow(false, {}), 1, 4, UI.MAP_WORDS, 'info')
  if left_out > 0 then
    UI.text(right:addRow(false, {}), 1, 4, left_out .. ' sectors far from every player are not drawn.', 'info')
  end
  UI.chain(head, foot)
  UI.drawn_tables = {{'foot', foot}}
end

-- Send report: a few words, the button, what became of it; the one switch for what goes out by itself.
function UI.report_view(head, info)
  local state = type(info.lobby) == 'table' and info.lobby or {}
  local body = UI.game_tables(head, info, UI.GAME_TITLES.report, UI.back_foot(info))
  local why = type(state.trouble) == 'table' and state.trouble.kind == 'desync' and 'desync' or 'session'
  local r = info.report
  UI.report_section(body, 5, 1, {state = state, why = why, send = r.send, note = r.note, set_note = r.set_note, typing = r.typing})
end

function UI.session_page(ftable, info)
  if type(info.ended) == 'table' then
    return ended_view(ftable, info, 5)
  end
  local view = UI.GAME_TITLES[info.view] and info.view or 'game'
  UI.drawn_tables = nil
  UI[view .. '_view'](ftable, info)
  if UI.drawn_tables then
    UI.give_focus(info.options.optionsFrame, view, UI.drawn_tables, info.options)
  end
end

if lobby_config.session then   -- after the load: the session is on, no menu
  -- This UI state was built with the session's config: the game loaded, or X4 is back in its start menu after it (X4's
  -- own Exit to the main menu). There the probe's page is the Multiplayer entry (native_gate_probe.lua,
  -- mp_menu_back_at_start): this X4 holds the gate, and the next game needs it started again.
  X4LAN_LOBBY_AFTER_LOAD = true
  run_files()
  return
end

local PAGE = 'x4lan_lobby'                -- the page's id in the options menu
local STATE_LINES = 6                     -- the state table's header lines
local DEFAULT_GAME_NAME = 'X4 game'
local MAX_NAME_BYTES = 40                 -- as the LAN announcement's name
local MAX_CODE_BYTES = 100                -- a join code, a long invite code or an address
local MAX_LISTED_GAMES = 30               -- rows of one games list
local POLL_FRAMES = 20                    -- the state is read every POLL_FRAMES frames ...
local PIPE_POLL_FRAMES = 40               -- ... and through a pipe every PIPE_POLL_FRAMES frames
local QUIT_DELAY_S = 1.5                  -- the restart notice stays this long before X4 quits (else state.quit_after)
local EDIT_HOLD_S = 2.5                   -- a redraw waits for typing in an edit box at most this long after a key
local INSTALL_TRIES = 3600                -- frames to wait for X4's options menu
local MIN_PLAYERS = 2
local MAX_PLAYERS = 8
local MAX_DROP_IN = MAX_PLAYERS - 1      -- drop-in slots: players who join while the game runs (the host may start alone)
local MAX_START_BYTES = 64                -- a gamestart id (HOST's last field)
local MAX_STARTS_SHOWN = 20               -- the Start dropdown's options at most

-- form: what the player chose or typed on the page; it outlives redraws (X4 draws the page anew for every state).
-- form.start: the start chosen in the Start dropdown (a gamestart id of state.host_starts); nil: the state's default.
local form = {public = false, players = MIN_PLAYERS, open = 0, name = '', code = '', start = nil, company = 'shared',
  seta = 'all', relations = 'friendly', report_note = '', saves = {},
  selected_save_game = nil, save_options_open = false,
  join_start = '', join_fresh = false}

local function join_suffix()
  local out = ''
  if type(form.join_start) == 'string' and form.join_start ~= '' then
    out = out .. '|start=' .. form.join_start
  end
  if form.join_fresh then
    out = out .. '|fresh=1'
  end
  return out
end
-- The form's Company: one company the players share (coop) or a company of each player's own (factions mode); HOST's
-- last field company=shared|own (netplay.parse_host).
local COMPANY_CHOICES = {
  {id = 'shared', text = 'Shared company', icon = '', displayremoveoption = false},
  {id = 'own', text = 'Own companies', icon = '', displayremoveoption = false},
}
local COMPANY_TIP = 'Shared company: the players share one company, its money, ships and stations. '
  .. 'Own companies: every player has a company of its own, with its own money, ships, stations, research and relations.'
local lobby = {
  state = {phase = 'starting', lines = {'Starting...'}},
  installed = false,
  tries = 0,
  loaded = false,
  form = form,
  -- Drop-in joins (open slots: players who join while the game runs). OFF in 0.24.1: a drop-in session made by the
  -- release diverged for the joiner from T+1, at k=6 and at k=1. The Host form keeps 0 drop-in slots and greys the
  -- choice out (DROP_IN_OFF), and HOST never carries slots. Every drop-in path stays as it was: true turns them on again.
  drop_in = false,
}
-- The form's SETA: who has to vote before the game runs at SETA speed for everybody (session/seta.h, docs/SETA.md);
-- HOST's field seta=<rule> (netplay.parse_host), none for 'all' (the default). Fields of the lobby table: the page's main
-- chunk is at LuaJIT's 200 locals.
lobby.SETA_CHOICES = {
  {id = 'all', text = 'All players vote', icon = '', displayremoveoption = false},
  {id = 'majority', text = 'A majority votes', icon = '', displayremoveoption = false},
  {id = 'host', text = 'The host decides', icon = '', displayremoveoption = false},
  {id = 'off', text = 'Off', icon = '', displayremoveoption = false},
}
lobby.SETA_RULE_IDS = {all = true, majority = true, host = true, off = true}
-- The Host menu's Autosave, for a new game and for one that goes on (autosavechoice.py): state.autosave = {minutes} is the
-- host's last choice for a new game (20 without one), a saved game's own stands in its row (game.autosave). HOST's and
-- CONTINUE's field autosave=<off|minutes> goes out when the host chose another one than that. No state: no row (a native
-- Linux X4 does not save in a game).
lobby.AUTOSAVE_TIP = 'The game saves itself on every player\'s PC, all at the same moment, and then plays on. The newest three '
  .. 'autosaves of a game are kept. It stays as it is set here until the game ends'
function lobby.autosave_default(game)
  local state = type(lobby.state.autosave) == 'table' and lobby.state.autosave or nil
  local minutes = state and (type(game) == 'table' and tonumber(game.autosave) or tonumber(state.minutes))
  return minutes and (minutes > 0 and 'm' .. string.format('%d', minutes) or 'off') or nil
end
function lobby.autosave_key(game)
  return type(game) == 'table' and tostring(game.game or game.id) or 'new'
end
function lobby.autosave_of(game)
  local default = lobby.autosave_default(game)
  return default and ((form.autosave or {})[lobby.autosave_key(game)] or default)
end
function lobby.choose_autosave(game, id)
  form.autosave = form.autosave or {}
  form.autosave[lobby.autosave_key(game)] = id
end
function lobby.autosave_field(game)
  local id, was = lobby.autosave_of(game), lobby.autosave_default(game)
  return id and id ~= was and ('|autosave=' .. id:gsub('^m', '')) or ''
end
-- The form's Relations (own companies only): how the players' companies stand to each other at the start; HOST's field
-- relations=<word> (netplay.parse_host), none for 'friendly' (the default, split companies D1).
lobby.RELATION_CHOICES = {
  {id = 'friendly', text = 'Friendly', icon = '', displayremoveoption = false},
  {id = 'neutral', text = 'Neutral', icon = '', displayremoveoption = false},
  {id = 'hostile', text = 'Hostile', icon = '', displayremoveoption = false},
}
lobby.RELATION_IDS = {friendly = true, neutral = true, hostile = true}
lobby.RELATION_TIP = 'Own companies: how the players\' companies stand to each other at the start (friendly: allies; '
  .. 'hostile: their ships fight). It changes in the game as with any other faction.'
lobby.SETA_TIP = 'Each player presses SETA to vote; the game runs at SETA speed for everybody when the rule is met. '
  .. 'Anyone pressing SETA again, danger to any player, a player joining or leaving, or a stall stops it and clears every vote.'
-- The players' own custom starts (customstarts.py, 17 Dec; the launcher's switch X4LS_CUSTOM_CARDS): state.my_cards =
-- {items = {{name, chosen, ship, money, base} or {name, refused}}, chosen, rules = {rule, budget}}: this profile's
-- editor saves (X4's Custom Game Start editor, Save) for "Your custom start" (CARD|<name>; none: the host's start) and
-- this PC's rules for the games it hosts (CARDRULES|off|budget|creative|<budget>). Without the field: no rows.
lobby.CARD_RULE_CHOICES = {
  {id = 'off', text = 'Off: everyone plays the start above', icon = '', displayremoveoption = false},
  {id = 'budget', text = 'Own starts: budgeted only', icon = '', displayremoveoption = false},
  {id = 'creative', text = 'Own starts: budgeted and creative', icon = '', displayremoveoption = false},
}
lobby.CARD_RULE_IDS = {off = true, budget = true, creative = true}
lobby.CARD_BUDGETS = {0, 1000000, 5000000, 25000000, 100000000}
lobby.CARD_RULE_TIP = 'Players may bring their own start from X4\'s Custom Game Start editor: their own ship, money and '
  .. 'place in this game\'s universe, and with own companies their company\'s faction relations. The universe (known '
  .. 'space, stories, stations) stays the host\'s'
lobby.MY_CARD_TIP = 'A start you saved with Save (Export) inside X4\'s Custom Game Editor: pick that saved name to '
  .. 'bring its ship, money and place when the host allows own starts'
lobby.NO_CARDS_HINT = 'No custom starts found: open New Game -> Custom Game Editor, click Save (Export) inside the editor (not an in-game save), then pick that saved name here.'
lobby.CARD_BLANK_START_WARNING = 'Starts a blank Custom Game. To use a saved Custom Game Editor start, click Save (Export) inside the editor, enable Own starts under More settings, and pick that saved name.'
lobby.SHARED_START = 'One shared company: its relations, research and blueprints stay as they are'
function lobby.shared_start_line()   -- beside a joiner's own start: what it does not bring (nil: a company each, or not known)
  local game = lobby.state and lobby.state.game
  return not lobby.state.host and type(game) == 'table' and game.mode == 'coop' and lobby.SHARED_START or nil
end
function lobby.my_cards()
  local view = lobby.state and lobby.state.my_cards
  return type(view) == 'table' and view or nil
end
function lobby.has_saved_custom_starts()
  local view = lobby.my_cards()
  local items = view and type(view.items) == 'table' and view.items or nil
  if not items then return false end
  for i = 1, math.min(#items, 32) do
    local item = items[i]
    if type(item) == 'table' and type(item.name) == 'string' and item.name ~= '' then
      return true
    end
  end
  return false
end
function lobby.chosen_custom_card()
  local view = lobby.my_cards()
  local items = view and type(view.items) == 'table' and view.items or nil
  if not items then return nil end
  for i = 1, math.min(#items, 32) do
    local item = items[i]
    if type(item) == 'table' and item.chosen == true and type(item.name) == 'string' and item.name ~= ''
      and not (type(item.refused) == 'string' and item.refused ~= '') then
      return item
    end
  end
  return nil
end
function lobby.is_custom_editor_start(id)
  return id == 'custom_creative' or id == 'custom_budgeted'
end
local function credits(value)
  local text = tostring(math.floor(tonumber(value) or 0))
  return (text:reverse():gsub('(%d%d%d)', '%1,'):reverse():gsub('^,', ''))
end
function lobby.card_rule_label(rule, budget)
  if rule == 'off' then
    return 'Own starts: Off'
  end
  local b = tonumber(budget) or 0
  local lim = b > 0 and (' (max ' .. credits(b) .. ' Cr)') or ''
  if rule == 'creative' then
    return 'Own starts: Budgeted & Creative' .. lim
  end
  if rule == 'budget' then
    return 'Own starts: Budgeted' .. lim
  end
  return nil
end
function lobby.my_card_choices(cards_only)
  local view = lobby.my_cards()
  local choices = {{id = 'none', text = cards_only and 'None: use the game\'s Start' or 'None: the host\'s start', icon = '', displayremoveoption = false}}
  local current = 'none'
  local items = type(view.items) == 'table' and view.items or {}
  for i = 1, math.min(#items, 32) do
    local item = items[i]
    if type(item) == 'table' and type(item.name) == 'string' and item.name ~= '' then
      local name = item.name:gsub('[%c|]', '')
      local refused = type(item.refused) == 'string' and item.refused ~= ''
      local text = refused and (name .. ': cannot be brought')
        or (name .. ' (' .. (tostring(item.ship or '') ~= '' and tostring(item.ship):gsub('_macro$', '') or 'the editor\'s own ship')
            .. ', ' .. credits(item.money) .. ' Cr'
            .. (item.base == 'creative' and ', creative' or '') .. ')')
      choices[#choices + 1] = {id = 'card' .. i, text = text, icon = '', displayremoveoption = false, active = not refused,
        mouseovertext = refused and item.refused or nil, card = name}
      if item.chosen then
        current = 'card' .. i
      end
    end
  end
  if cards_only then
    return choices, current
  end
  -- the game's own starts a player may take (starts-mod: a base game start, a game mod's start with its own copy;
  -- CARD|start:<id>): the host's game checks the pick against its own start's list (customstarts.lobby_picks)
  local starts = type(lobby.state.host_starts) == 'table' and lobby.state.host_starts or {}
  local host_universe = nil
  local gstart = type(lobby.state) == 'table' and type(lobby.state.game) == 'table' and lobby.state.game.start or nil
  if type(gstart) == 'string' and gstart ~= '' then
    for _, entry in ipairs(starts) do
      if type(entry) == 'table' and entry.id == gstart and type(entry.universe) == 'string' then
        host_universe = entry.universe
        break
      end
    end
  end
  -- the starts the joined host's game cannot give (netjoin.start_fields): no DLC pack for them there, or not on its list
  local gone = {}
  local missing = type(lobby.state) == 'table' and type(lobby.state.game) == 'table' and lobby.state.game.no_starts or nil
  for _, entry in ipairs(type(missing) == 'table' and missing or {}) do
    if type(entry) == 'table' and type(entry.id) == 'string' and type(entry.why) == 'string' then
      gone[entry.id] = entry.why
    end
  end
  local greyed = {}   -- behind them the starts this player cannot have here, each with its reason
  for i = 1, math.min(#starts, 64) do
    local entry = starts[i]
    local id = type(entry) == 'table' and type(entry.id) == 'string' and entry.id or ''
    local fits
    if host_universe then
      fits = entry.universe == host_universe and entry.others == true
    else
      fits = (entry.galaxy ~= true or entry.players == true) and entry.universe == nil
    end
    if #id <= 64 and id:match('^[a-z0-9_]+$') and not lobby.is_custom_editor_start(id) then
      local label = (type(entry.label) == 'string' and entry.label ~= '' and entry.label or id):gsub('[%c|]', '')
      if fits and not gone[id] then
        choices[#choices + 1] = {id = 'start' .. i, text = label .. (entry.galaxy == true and ' (a copy for you)' or ' (game start)'),
          icon = '', displayremoveoption = false, card = 'start:' .. id}
        if view.start == id then
          current = 'start' .. i
        end
      else
        local why = gone[id] or type(entry.players_why) == 'string' and entry.players_why ~= '' and entry.players_why
          or entry.universe ~= host_universe and 'Another galaxy than the host\'s' or 'Only the host of a new game can have this start'
        greyed[#greyed + 1] = {id = 'start' .. i, text = label, icon = '', displayremoveoption = false, active = false,
          mouseovertext = why:gsub('[%c|]', ' '):sub(1, 200)}
      end
    end
  end
  for _, choice in ipairs(greyed) do
    choices[#choices + 1] = choice
  end
  return choices, current
end
function lobby.choose_card(choices, id)
  for _, choice in ipairs(choices) do
    if choice.id == id and choice.active ~= false then
      return 'CARD|' .. (choice.card or '')
    end
  end
  return nil
end
function lobby.card_budget_choices()
  local choices = {}
  for _, value in ipairs(lobby.CARD_BUDGETS) do
    choices[#choices + 1] = {id = tostring(value), text = value == 0 and 'No limit' or ('At most ' .. credits(value) .. ' Cr'),
      icon = '', displayremoveoption = false}
  end
  local rules = (lobby.my_cards() or {}).rules or {}
  return choices, tostring(math.floor(tonumber(rules.budget) or 0))
end
function lobby.card_rules_request(rule, budget, relations)
  return 'CARDRULES|' .. rule .. '|' .. ((tonumber(budget) or 0) > 0 and tostring(math.floor(tonumber(budget))) or '')
    .. (lobby.CARD_RELATION_IDS[relations] and ('|' .. relations) or '')
end
function lobby.card_rule()
  local rules = (lobby.my_cards() or {}).rules or {}
  return lobby.CARD_RULE_IDS[rules.rule] and rules.rule or 'off', tonumber(rules.budget) or 0,
    rules.relations == 'off' and 'off' or 'on'
end
-- A player's own faction relations from its start (own companies: its company's; one shared company: the host's always).
lobby.CARD_RELATION_CHOICES = {
  {id = 'on', text = 'Allowed: each company its own', icon = '', displayremoveoption = false},
  {id = 'off', text = 'Not allowed: the host\'s for all', icon = '', displayremoveoption = false},
}
lobby.CARD_RELATION_IDS = {on = true, off = true}
lobby.CARD_RELATION_TIP = 'With own companies, a player\'s own start may set its company\'s relations to the factions, as '
  .. 'its editor set them. In a shared-company game the faction relations are the host\'s'
function lobby.card_relations_request(choice)
  local rule, budget = lobby.card_rule()
  return lobby.CARD_RELATION_IDS[choice] and lobby.card_rules_request(rule, budget, choice) or nil
end
function lobby.card_mismatch_warning(start_override)
  local view = lobby.my_cards()
  if not view or view.cards == false then
    return nil
  end
  local rule, budget = lobby.card_rule()
  local chosen_item = lobby.chosen_custom_card()
  local start_id = start_override
  if start_id == nil then
    local entry = lobby.chosen_start and lobby.chosen_start() or nil
    start_id = entry and entry.id or form.start
  end
  if chosen_item then
    if chosen_item.base == 'creative' and (rule == 'off' or rule == 'budget') then
      return "Your selected custom start is Creative: set Own starts to 'budgeted and creative' to use it."
    end
    if rule == 'off' then
      return 'Own starts is Off: enable Own starts under More settings to use your selected custom start.'
    end
    local cost = tonumber(chosen_item.value) or tonumber(chosen_item.money) or 0
    if budget > 0 and cost > budget then
      return 'Your selected custom start exceeds the budget limit above.'
    end
  end
  if lobby.is_custom_editor_start(start_id) and (rule == 'off' or not chosen_item) then
    return lobby.CARD_BLANK_START_WARNING
  end
  return nil
end
-- The form's Direct connections between players (peer-to-peer input paths): HOST's field p2p=on|off (netplay.parse_host)
-- when it differs from the default (netkit.P2P_DEFAULT, the same): the session's own settings carry it to every player.
lobby.P2P_DEFAULT = 'off'
lobby.P2P_CHOICES = {
  {id = 'on', text = 'On', icon = '', displayremoveoption = false},
  {id = 'off', text = 'Off', icon = '', displayremoveoption = false},
}
lobby.P2P_IDS = {on = true, off = true}
lobby.P2P_TIP = 'On: each player\'s moves also go straight to the other players, so the game waits less for the slowest path. '
  .. 'A pair whose routers do not allow it stays connected via the host. Off: everything goes via the host.'
form.p2p = lobby.P2P_DEFAULT
function lobby.p2p_field()   -- HOST's p2p=<on|off>, none for the default
  return (form.p2p ~= lobby.P2P_DEFAULT and lobby.P2P_IDS[form.p2p]) and ('|p2p=' .. form.p2p) or ''
end
-- The form's Dynamic Sector Loading: the launcher keeps the choice (LOADING|0/1, loadingchoice.py) and says it in the
-- state (loading = {on, fixed}); fixed: the variable set on this PC that decides instead. No state: an older launcher,
-- no row. It counts for a new and for a continued game, and the host's holds for every player. old_server: the lobby
-- server's relay cannot carry it, so a game over that relay plays without it, and the line says so.
lobby.LOADING_CHOICES = {
  {id = 'on', text = 'On', icon = '', displayremoveoption = false},
  {id = 'off', text = 'Off', icon = '', displayremoveoption = false},
}
lobby.LOADING_LINES = {
  on = 'Faster while players are in different sectors. A captain the other players hire while apart, a ship paint '
    .. 'chosen at a refit, and mods on new equipment are lost at a Resync: do that while all are in one sector.',
  off = 'Slower while players are in different sectors. A Resync carries everything over.',
}
lobby.LOADING_OLD_SERVER = 'Off in games over the lobby server: it is too old for it. On in direct and local games.'
lobby.LOADING_TIP = 'On: each PC computes the full detail only around its own player while the players are in different '
  .. 'sectors. At a Resync, a Continue or a late join the host\'s world counts. Off: every PC computes every player\'s '
  .. 'sector. For the games you host or continue; it holds for every player in them, and it is remembered.'
function lobby.loading_view()   -- nil, or on ('on' / 'off'), its line, whether the page may change it
  local view = type(lobby.state) == 'table' and type(lobby.state.loading) == 'table' and lobby.state.loading or nil
  if not view then
    return nil
  end
  local on = view.on and 'on' or 'off'
  local fixed = type(view.fixed) == 'string' and view.fixed or ''
  local text = (view.on and view.old_server) and lobby.LOADING_OLD_SERVER or lobby.LOADING_LINES[on]
  return on, text .. (fixed ~= '' and (' Set on this PC by ' .. fixed .. '.') or ''), fixed == ''
end
function lobby.loading_request(choice)   -- the request of a choice, nil for none
  local on, _, open = lobby.loading_view()
  if open and (choice == 'on' or choice == 'off') and (choice ~= on or lobby.loading_sent) then
    lobby.loading_sent = true   -- the state read last may be older than the last click: from the first on, every choice is sent
    return 'LOADING|' .. (choice == 'on' and '1' or '0')
  end
  return nil
end
-- The form's Joining: how a friend comes into the game while it runs. The launcher keeps the choice (JOINWAY|safe or fast,
-- joinchoice.py) and says it in the state (join_way = {way, fixed}). No state: nothing to choose, no row; everybody reloads
-- (joinchoice.FAST_OFFERED is off). The host's alone.
lobby.JOINING_CHOICES = {
  {id = 'safe', text = 'Everybody reloads (safe)', icon = '', displayremoveoption = false},
  {id = 'fast', text = 'Only the friend loads (fast, experimental)', icon = '', displayremoveoption = false},
}
lobby.JOINING_LINES = {
  safe = 'A friend who joins the running game waits until it is saved and loaded again for everybody, at most every five '
    .. 'minutes. Everybody stands for a few minutes and keeps everything.',
  fast = 'Experimental. You play on while a second player loads; their game can differ from yours, until a Resync. From the '
    .. 'third player on everybody reloads, as with the safe way.',
}
lobby.JOINING_EVERY = 'Experimental. You play on while a friend loads; their game can differ from yours, until a Resync.'
lobby.JOINING_TIP = 'For friends who come while the game runs (Hotjoin). Safe: the game is saved and everybody loads it, with the '
  .. 'friend in it. Fast: only the friend loads. For the games you host or continue; it is remembered.'
function lobby.joining_view()   -- nil, or the way ('safe' / 'fast'), its line, whether the page may change it
  local view = type(lobby.state) == 'table' and type(lobby.state.join_way) == 'table' and lobby.state.join_way or nil
  if not view or not lobby.JOINING_LINES[view.way] then
    return nil
  end
  local fixed = type(view.fixed) == 'string' and view.fixed or ''
  local line = view.way == 'fast' and view.every == true and lobby.JOINING_EVERY or lobby.JOINING_LINES[view.way]
  return view.way, line .. (fixed ~= '' and (' Set on this PC by ' .. fixed .. '.') or ''), fixed == ''
end
function lobby.friend_alone()   -- whether a friend can come into the running game alone while the others play on
  return (lobby.joining_view()) == 'fast'
end
function lobby.later_tip()   -- the drop-in slots' tip, while there are such
  return lobby.friend_alone() and 'More players who join while the game runs (it plays on the lobby server)'
    or 'Places for players who come while the game runs: it is then saved and loaded again for everybody, with them in it'
end
function lobby.joining_request(choice)   -- the request of a choice, nil for none (sent as loading_request's)
  local way, _, open = lobby.joining_view()
  if open and lobby.JOINING_LINES[choice] and (choice ~= way or lobby.joining_sent) then
    lobby.joining_sent = true
    return 'JOINWAY|' .. choice
  end
  return nil
end
X4LAN_LOBBY = lobby   -- tests reach it
local DROP_IN_OFF = 'Drop-in joins are turned off in this version while we fix them'
-- Lobby joins only (0.27.0): the launcher's one default (netplay.DROP_IN_JOINS) turns them on through the state field
-- drop_in; without it every player joins in the lobby before the host starts and a running game is listed as started.
local function drop_in_on()
  return lobby.drop_in == true or (type(lobby.state) == 'table' and lobby.state.drop_in == true)
end
lobby.drop_in_on = drop_in_on   -- tests reach it
lobby.STARTED_LINE = 'This game has already started. In this version players join in the lobby before the host starts.'

-- Requests --------------------------------------------------------------------------------------------------------------

local log_place, RETRIED, request   -- set in the block below, read after it
do   -- the requests: their locals end with the block (the chunk is at LuaJIT's 200 locals)
local MAX_REQUEST_BYTES = 200   -- a spelled request: at most 400 opens of a digit pipe
local OPEN_TRIES = 100          -- a busy pipe (all its instances serving) is opened again at once
-- The marks around a spelled request's digits (-t0 .. -tf). Not -tb and -te: those are the digits b and e.
local SPELL_BEGIN = 'tbegin'
local SPELL_END = 'tend'

local function hex_byte(character)
  return string.format('%02x', character:byte())
end

-- A request spelled through the fixed pipes (docs/NETPLAY.md): every netplay request but Join (clipboard), the start
-- picker's JOIN<k> (the pipe names the helper knew before, as every request of the server and LAN pages) and OPENLOG
-- (a fixed name of its own: the log folder opens when a spelled request cannot get through).
local function spelled(text)
  if not lobby_config.netplay then
    return false
  end
  return text ~= 'JOIN' and text ~= 'OPENLOG' and not text:match('^JOIN%d+$')
end

-- One open of <pipe>-<name>: the helper's answer as a chunk, or nil and why. An open that did not reach the helper
-- (loadfile says "cannot open": no helper, or every instance of that pipe busy) is tried again; any other failure is
-- an open the helper saw, so it is not repeated.
local function open_pipe(name)
  local message = 'no answer'
  for _ = 1, OPEN_TRIES do
    local ok, chunk, why = pcall(loadfile, PIPE .. name)
    if ok and chunk then
      return chunk
    end
    message = tostring(ok and why or chunk)
    if not message:find('cannot open', 1, true) then
      return nil, message
    end
  end
  return nil, message .. ' (' .. OPEN_TRIES .. ' tries)'
end

-- Where the helper's log is (state.log, from the helper), for the page's lines.
function log_place()
  local where = lobby.state.log
  if type(where) == 'string' and where ~= '' then
    return where
  end
  return "helper.log in the mod's folder (%LOCALAPPDATA%\\X4 Online\\repo\\.local)"
end
lobby.log_place = log_place

-- A request that did not get through (task #130): a row of X4's log, and the page says so in its error view (the
-- helper's next new state replaces it), with what to try. It never asks for a log: that holds names, and Send report
-- leaves them out. Nothing is left waiting.
local function unsent(text, why)
  local kind = text:match('^[A-Z]+') or 'request'
  note('REQUEST_UNSENT ' .. kind .. ': ' .. tostring(why))
  local state = lobby.state
  lobby.state = {stamp = state.stamp, phase = 'error', log = state.log, host_starts = state.host_starts,
    steam_play = state.steam_play, x4_copy = state.x4_copy, shop = state.shop, lines = {
      "The mod's helper did not get the request (" .. kind .. '):',
      tostring(why):sub(1, 150),
      'Try again. If it happens again, close X4, start "' .. UI.NAME .. '" from its shortcut and press Send report here.'}}
  lobby.redraw_next = true
end
lobby.unsent = unsent

-- <pipe>-tbegin (the helper clears its buffer), one open of <pipe>-t0 .. -tf per digit of the request's UTF-8 bytes in
-- lowercase hex, <pipe>-tend (the helper runs the request). The opens run in order (loadfile waits for each answer);
-- the end's answer is the state now (applied at the next frame). An end answered without a state is a request the
-- helper could not take (its log says why).
local function send_spelled(text)
  if #text > MAX_REQUEST_BYTES then
    unsent(text, 'it is longer than ' .. MAX_REQUEST_BYTES .. ' bytes')
    return
  end
  local chunk, why = open_pipe(SPELL_BEGIN)
  if not chunk then
    unsent(text, 'no helper answers: ' .. why)
    return
  end
  local hex = text:gsub('.', hex_byte)
  local index = 0
  for digit in hex:gmatch('.') do
    index = index + 1
    chunk, why = open_pipe('t' .. digit)
    if not chunk then
      unsent(text, 'the helper stopped answering at ' .. index .. ' of ' .. #hex .. ': ' .. why)
      return
    end
  end
  chunk, why = open_pipe(SPELL_END)
  if not chunk then
    unsent(text, 'the helper did not answer its end: ' .. why)
    return
  end
  local ok, state = pcall(chunk)
  if ok and type(state) == 'table' then
    lobby.answer = state
  else
    unsent(text, 'the helper did not confirm it' .. (ok and '' or (': ' .. tostring(state))))
  end
end

-- What the page asks to host or join (Try again sends it once more), and when Copy was pressed (Copied for a moment).
RETRIED = {HOST = true, JOIN = true, JOINCODE = true, JOINGAME = true, JOINLAN = true}

-- The double-click trap (lobbyfix-1, 11 Dec: the owner's Continue was followed 0.4 s later by a Cancel, on the Cancel
-- button that had taken Continue's place; the continue was cancelled and X4 closed later all the same). A press that
-- starts something (TAKING) is noted; within SECOND_CLICK_S after it a Cancel or a Leave, which the next view draws
-- where the pressed button was (the progress view's Cancel, the loading view's Leave the game, the restart notice's
-- Cancel), and the very same request again are a second click of that press: not sent, one log row. Until the
-- launcher's next state (TAKEN_HOLD_S at most) the start view's buttons are greyed out (free) and the pressed one says
-- 'Preparing...' (lobby.taken_label), so nobody presses twice. (Fields of lobby: the main chunk is at Lua's 200 locals.)
lobby.SECOND_CLICK_S = 1.5
lobby.TAKEN_HOLD_S = 10
lobby.TAKING = {HOST = true, CONTINUE = true, JOIN = true, JOINCODE = true, JOINGAME = true, JOINLAN = true,
  START = true, SLOT = true}
lobby.SECOND_CLICKS = {CANCEL = true, LEAVE = true}
function lobby.second_click(text)
  local taken = lobby.taken
  if not taken or not lobby.now then
    return false
  end
  local kind = text:match('^[A-Z]+')
  if kind == 'MOD' or kind == 'MODS' or kind == 'DLC' then
    return false
  end
  local since = lobby.now() - taken.at
  if since < 0 or since >= lobby.SECOND_CLICK_S or not (lobby.SECOND_CLICKS[kind] or text == taken.text) then
    return false
  end
  -- not a REQUEST row: the launcher reads those as requests
  note('SECOND_CLICK ' .. kind .. ' not sent: ' .. string.format('%.1f', since) .. ' s after ' .. taken.kind
    .. ' (the same press clicked twice)')
  return true
end
-- True while a pressed Host / Continue / Join waits for the launcher's answer (its next state).
function lobby.taken_pending()
  local taken = lobby.taken
  if not taken or taken.kind == 'START' or taken.kind == 'SLOT' or not lobby.now then
    return false
  end
  local state = lobby.state or {}
  return state.stamp == taken.stamp and lobby.now() - taken.at < lobby.TAKEN_HOLD_S
end
-- The label of a start view's button: 'Preparing...' on the one just pressed (match: its request's text or kind, or a
-- test of it). Drawn again at once after the press (request: redraw_next) and with the launcher's next state.
function lobby.taken_label(label, match)
  local taken = lobby.taken
  if taken and lobby.taken_pending() then
    local hit
    if type(match) == 'function' then
      hit = match(taken)
    else
      hit = taken.text == match or taken.kind == match
    end
    if hit then
      return 'Preparing...'
    end
  end
  return label
end

function request(text)
  if lobby.second_click(text) then
    return false
  end
  note('REQUEST ' .. text)
  local kind = text:match('^[A-Z]+')
  if lobby.TAKING[kind] then
    lobby.taken = {at = lobby.now and lobby.now() or 0, text = text, kind = kind,
      stamp = type(lobby.state) == 'table' and lobby.state.stamp or nil}
    if lobby.TAKEN_HOLD_S > 0 then
      lobby.redraw_next = true   -- greyed out and 'Preparing...' at once, before the launcher's state
    end
  end
  if kind == 'REPORT' then
    UI.report_press(lobby.state)
    lobby.redraw_next = true   -- 'Sending...' at once, before the launcher's state
  end
  if RETRIED[kind] then
    lobby.last_request = text
  elseif kind == 'COPY' then
    lobby.copied_at = lobby.now and lobby.now() or 0
  end
  if not PIPE then
    return
  end
  if spelled(text) then
    send_spelled(text)
  else
    local chunk, why = open_pipe(text:lower())   -- the helper sees which pipe was opened
    if not chunk then
      unsent(text, why)
    end
  end
end
lobby.request = request
end

-- The Problem report section's functions on this page (UI.report_section): the request goes as every other one.
local function report_info(why)
  return {state = lobby.state, why = why, send = request,
    note = function() return form.report_note end,
    set_note = function(text) form.report_note = tostring(text or '') end,
    typing = function(on)
      lobby.editing = on and true or false
      lobby.typed_at = lobby.now and lobby.now() or 0
    end}
end
lobby.report_info = report_info

local function is_continuation_byte(byte)
  return byte ~= nil and byte >= 0x80 and byte < 0xC0
end

-- Typed text as one field of a request: no control characters, no '|', trimmed, at most max_bytes bytes of whole
-- UTF-8 characters (a request is one log row, and a spelled request has at most MAX_REQUEST_BYTES bytes).
local function field(text, max_bytes)
  local clean = tostring(text or ''):gsub('[%c|]', ' ')
  clean = clean:gsub('^%s+', '')
  clean = clean:gsub('%s+$', '')
  if #clean <= max_bytes then
    return clean
  end
  local cut = max_bytes
  while cut > 0 and is_continuation_byte(clean:byte(cut + 1)) do
    cut = cut - 1
  end
  local short = clean:sub(1, cut):gsub('%s+$', '')
  return short
end
lobby.field = field

-- State ------------------------------------------------------------------------------------------------------------------

local function line(index)
  local lines = lobby.state.lines
  if type(lines) == 'table' and lines[index] then
    return tostring(lines[index])
  end
  return ''
end

local function phase()
  return lobby.state.phase or 'idle'
end

-- Phases in which the page may start something (host, join, browse); the error phase says why and lets the player retry.
local function free()
  if lobby.taken_pending and lobby.taken_pending() then   -- a Host / Continue / Join just pressed (lobby.second_click)
    return false
  end
  local current = phase()
  return current == 'idle' or current == 'browsing' or current == 'error'
end

-- Phases with something to cancel (joined: the launcher's waiting phase before netplay).
local CANCELS = {
  choosing = true,
  preparing = true,
  hosting = true,
  joining = true,
  joined = true,
  waiting = true,
  loading = true,
  error = true,
}

local function cancellable()
  return CANCELS[phase()] == true
end

local function start_session()
  if lobby.loaded then
    return
  end
  lobby.loaded = true
  local chunk, why = chunk_of('ui/config.lua')
  if not chunk then
    note('ERROR config ' .. why)
    return
  end
  local ok, err = pcall(chunk)
  local config = X4LAN_CONFIG
  if not ok or type(config) ~= 'table' or type(config.lobby) ~= 'table' or not config.lobby.session then
    note('ERROR config has no session ' .. tostring(err))
    return
  end
  cfg = config
  lobby_config = config.lobby
  note('SESSION slot=' .. tostring(cfg.slot) .. ' clients=' .. tostring(cfg.native_gate_clients)
    .. ' arm_at=' .. tostring(cfg.native_gate_arm_at))
  run_files()
end

local function page_open()
  local options = lobby.options
  return options ~= nil and lobby.PAGES ~= nil and lobby.PAGES[options.currentOption] ~= nil
end

-- The page keeps its place when it is drawn again. X4's refresh keeps the place of its own table, the page's head, alone;
-- the start view's tables (lobby.body: the games, the forms) began at their first row again at every choice, and what the
-- choice had opened stood out of sight below. note_places keeps each one's first shown row and its chosen row (by id: rows
-- come and go) before the draw, give_places hands them to the same view's new tables (X4 never scrolls past a table's
-- end). Opened anew, or another view between: from the top. (Fields of lobby: the main chunk is at Lua's 200 locals.)
function lobby.note_places()
  local places = {}
  for name, drawn in pairs(type(lobby.body) == 'table' and lobby.body or {}) do
    if drawn.id == nil then   -- drawn, but not shown yet (X4 gives the number then): the place it was given stays
      places[name] = lobby.places and lobby.places[name]
    elseif type(GetTopRow) == 'function' then
      local top = tonumber((GetTopRow(drawn.id)))
      local chosen = drawn.rows[type(Helper.currentTableRow) == 'table' and Helper.currentTableRow[drawn.id] or 0]
      local data = chosen and chosen.rowdata
      places[name] = {top = top, id = type(data) == 'table' and data.id or nil}
    end
  end
  lobby.places = places
end
function lobby.give_places()
  for name, drawn in pairs(lobby.redrawing and lobby.body or {}) do
    local place = lobby.places and lobby.places[name] or {}
    if place.top then
      drawn:setTopRow(place.top)
    end
    for index, row in ipairs(place.id ~= nil and drawn.rows or {}) do
      if type(row.rowdata) == 'table' and row.rowdata.id == place.id then
        drawn:setSelectedRow(index)
      end
    end
  end
end

-- The open page drawn again (a new state); held while an edit box is active, so typing is not cut off.
local function redraw()
  local options = lobby.options
  if not page_open() or type(options.refresh) ~= 'function' then
    return
  end
  if lobby.editing then
    lobby.stale = true
    return
  end
  if lobby.native.window_open() then   -- Join with code over the page: it alone is drawn again, until the join is under way
    if free() or phase() == 'idle' or phase() == 'browsing' then
      lobby.under_window = true
      pcall(lobby.native.draw_join)
      return
    end
    lobby.native.close_window()
  end
  lobby.under_window = nil
  local ok = pcall(lobby.note_places)
  pcall(UI.note_focus)
  lobby.redrawing = ok
  pcall(options.refresh)
  lobby.redrawing = false
end

-- Seconds since the page ran first (X4's getElapsedTime; frames at 60 per second without it).
local frames_run = 0
local function now()
  if type(getElapsedTime) == 'function' then
    local ok, seconds = pcall(getElapsedTime)
    if ok and type(seconds) == 'number' then
      return seconds
    end
  end
  return frames_run / 60
end
lobby.now = now
UI.now = now

-- The host's Start (startbtn-1, 11 Dec: the owner pressed it twice, 0.8 s apart; the first press had taken but the page
-- showed nothing until the launcher's next state). A press shows at once that it took: "Starting..." on the button and a
-- line under it (native.start_line); another press while it is under way sends nothing. A press before every player is
-- ready sends nothing and says why under the button for START_REFUSED_S. (Fields of lobby: the main chunk is at Lua's
-- 200 locals.)
lobby.START_HOLD_S = 20       -- a START without the launcher's next phase this long: the button is pressable again
lobby.START_REFUSED_S = 8
function lobby.start_pending()
  return lobby.start_asked_at ~= nil and now() - lobby.start_asked_at < lobby.START_HOLD_S
    and lobby.state.phase == 'hosting'
end
-- The host is alone in the lobby of a game nobody can join once it runs (state.late_joins false: the launcher knows it; one
-- that does not say it is not asked about): Start asks once, with the choice to wait (26 Dec: a host started alone, their
-- friend typed the code while the game ran and was refused). A friend who comes answers the question by coming.
lobby.START_QUESTION = 'Your friends cannot join once the game runs. Start anyway, or wait for them?'
function lobby.alone_for_good()
  local state = lobby.state
  return state.phase == 'hosting' and state.can_start == true and state.late_joins == false
    and not (type(state.players) == 'table' and #state.players > 1)
end
function lobby.start_question()   -- when it was asked, nil while it is not up
  if lobby.start_question_at and not (lobby.alone_for_good() and lobby.start_question_code == lobby.state.code) then
    lobby.start_question_at = nil
  end
  return lobby.start_question_at
end
function lobby.start_wait()
  lobby.start_question_at = nil
  note('START_WAITS the host waits for the others')
  redraw()
end
function lobby.start_press()
  if lobby.state.can_start ~= true then
    lobby.start_refused_at = now()
    note('START_REFUSED not every player is ready')
    return false
  end
  lobby.start_refused_at = nil
  if lobby.start_pending() then
    note('START_AGAIN ignored: the first press is under way')
    return true
  end
  if lobby.alone_for_good() then
    local asked = lobby.start_question()
    if not asked then
      lobby.start_question_at, lobby.start_question_code = now(), lobby.state.code
      note('START_ASKS the host is alone and nobody can join once the game runs')
      redraw()
      return false
    elseif now() - asked < UI.SURE_PAUSE_S then
      return false   -- the same press clicked twice
    end
    lobby.start_question_at = nil
  end
  lobby.start_asked_at = now()
  request('START')
  return true
end

-- Lines made from the state ------------------------------------------------------------------------------------------------

local function whole(number)
  return math.floor(number + 0.5)
end

local network_line, progress_line
do   -- their names end with the block (the chunk is near LuaJIT's 200 locals)
local MAPPING_NAMES = {upnp = 'UPnP', natpmp = 'NAT-PMP', pcp = 'PCP', manual = 'forwarded port'}

-- state.network as one line: 'Connection: direct (UPnP), ping 38 ms'; before the game starts (the way is chosen then)
-- 'Connection: ready, ping 38 ms'.
function network_line(network)
  if type(network) ~= 'table' then
    return nil
  end
  local how
  if network.mode == 'direct' and network.path == 'vlan' then
    how = 'virtual LAN'
  elseif network.mode == 'direct' then
    local mapping = MAPPING_NAMES[network.mapping]
    how = mapping and ('direct (' .. mapping .. ')') or 'direct'
  elseif network.mode == 'relay' then
    how = "through the server's relay"
  elseif network.alone then
    return network.room and 'You play alone until a friend joins' or 'You play alone: nobody can join this round'
  elseif network.mode == 'lan' then
    how = 'local network'
  end
  local ping = tonumber(network.ping_ms)
  if not how and not ping then
    return nil
  end
  local text = 'Connection: ' .. (how or 'ready') .. (network.sectors_off and ', dynamic sectors off' or '')
  if ping then
    text = text .. ', ping ' .. whole(ping) .. ' ms'
  end
  return text
end
lobby.network_line = network_line

local PROGRESS_NAMES = {
  download = 'Downloading the session',
  overlay = 'Preparing the game files',
  session = 'Making the session',
  prepare = 'Preparing your first game',   -- netprep.py: the first game, made in the background
}

-- state.progress as one line: 'Downloading the session: 40%'.
function progress_line(progress)
  if type(progress) ~= 'table' then
    return nil
  end
  local what = PROGRESS_NAMES[progress.what] or 'Working'
  local done = tonumber(progress.done)
  if not done then
    return what .. '...'
  end
  local percent = math.floor(math.max(0, math.min(1, done)) * 100)
  return what .. ': ' .. percent .. '%'
end
end

-- The starts a game hosted here may have (state.host_starts, every phase: {id, page, line, label, story, default}).
-- A row without a gamestart id is left out.
local function host_starts(list)   -- list: another one of that form (a saved game's: ADD.table)
  list = list or lobby.state.host_starts
  local out = {}
  if type(list) ~= 'table' then
    return out
  end
  for _, entry in ipairs(list) do
    local id = type(entry) == 'table' and type(entry.id) == 'string' and entry.id or ''
    if #out < MAX_STARTS_SHOWN and #id <= MAX_START_BYTES and id:match('^[a-z0-9_]+$') then
      out[#out + 1] = entry
    end
  end
  return out
end
lobby.host_starts = host_starts

local PREFIX = 'x4ep1_gamestart_'

-- A start's name: X4's own text in the player's language (ReadText of its name reference), else the launcher's label
-- (the game's English text), else its id.
local function start_name(entry)
  local page, line_id = tonumber(entry.page), tonumber(entry.line)
  if page and line_id and type(ReadText) == 'function' then
    local ok, text = pcall(ReadText, page, line_id)
    if ok and type(text) == 'string' and text ~= '' and not text:match('^ReadText') then
      return field(text, MAX_NAME_BYTES)
    end
  end
  local label = field(entry.label, MAX_NAME_BYTES)
  if label ~= '' then
    return label
  end
  local id = tostring(entry.id or '')
  return id:sub(1, #PREFIX) == PREFIX and id:sub(#PREFIX + 1) or id
end
lobby.start_name = start_name

-- The start the Host form has now: the chosen one while the list has it, else the list's default, else its first.
local function chosen_start()
  local starts = host_starts()
  local default
  for _, entry in ipairs(starts) do
    if entry.id == form.start then
      return entry
    end
    if entry.default == true and not default then
      default = entry
    end
  end
  return default or starts[1]
end
lobby.chosen_start = chosen_start

-- The game's starts as X4 lists them (GetRegisteredModules: name, description and image in the player's language), once.
local modules
local function start_module(id)
  if type(id) ~= 'string' then
    return nil
  end
  if modules == nil then
    modules = {}
    local ok, list = false, nil
    if type(GetRegisteredModules) == 'function' then
      ok, list = pcall(GetRegisteredModules)
    end
    for _, module in ipairs(ok and type(list) == 'table' and list or {}) do
      if type(module) == 'table' and type(module.id) == 'string' then
        local image = type(module.image) == 'string' and module.image ~= '' and module.image or 'gamestart_default'
        modules[module.id] = {name = module.name, description = module.description, image = image}
      end
    end
  end
  return modules[id]
end

-- The name of a listed game's start (game.start: its gamestart id, all the master's row carries): this PC's name of it
-- when the launcher listed it (host_starts: X4's text of the start in the player's language, else its label), else X4's
-- own name of that start (GetRegisteredModules), else the id's short form.
local function game_start_name(id)
  if type(id) ~= 'string' or not id:match('^[a-z0-9_]+$') or #id > MAX_START_BYTES then
    return nil
  end
  if id == 'x4mp_waiting_room' then   -- waitroom.MARK: a running public game's room in the list
    return 'Waiting room'
  end
  for _, entry in ipairs(host_starts()) do
    if entry.id == id then
      return start_name(entry)
    end
  end
  local module = start_module(id)
  if module and type(module.name) == 'string' and module.name ~= '' then
    return field(module.name, MAX_NAME_BYTES)
  end
  return start_name({id = id})
end
lobby.game_start_name = game_start_name

local GAME_STATE_NAMES = {lobby = 'open', loading = 'loading', running = 'running', started = 'running'}

-- A public or LAN game as one line, and whether it can be joined (if not, the line ends with the reason).
local function game_line(game)
  local name = field(game.name, MAX_NAME_BYTES)
  local parts = {name ~= '' and name or DEFAULT_GAME_NAME}
  local players = tonumber(game.players)
  local max = tonumber(game.max)
  if players then
    parts[#parts + 1] = players .. '/' .. (max or '?')
  end
  if game.state then
    parts[#parts + 1] = type(game.runs) == 'table' and 'running' or GAME_STATE_NAMES[game.state] or field(game.state, 20)
  end
  local start = game_start_name(game.start)
  if start then
    parts[#parts + 1] = start
  end
  local ping = tonumber(game.ping_ms)
  if ping then
    parts[#parts + 1] = whole(ping) .. ' ms'
  end
  -- a running game of the master takes players only in its drop-in slots (game.open: the free ones)
  local running = game.state == 'started' or game.state == 'running'
  local free_slots = tonumber(game.open)
  if running and free_slots and free_slots > 0 and drop_in_on() then
    parts[#parts + 1] = whole(free_slots) .. ' drop-in'
  end
  local why
  if game.compatible == false then
    why = 'another release'
  elseif running and not drop_in_on() then   -- lobby joins only (0.27.0): a running game takes nobody
    why = 'already started'
  elseif running and free_slots ~= nil then
    if free_slots < 1 then
      why = 'no drop-in slot free'
    end
  elseif players and max and players >= max then
    why = 'full'
  end
  local text = table.concat(parts, ', ')
  if why then
    return text .. ' (' .. why .. ')', false
  end
  return text, true
end

-- Rows -------------------------------------------------------------------------------------------------------------------

-- A button row; its callback never raises into X4's menu.
local function button(id, name, value, action, selectable, tip)
  local function callback()
    local ok, why = pcall(action)
    if not ok then
      note('ACTION_ERROR ' .. id .. ' ' .. tostring(why))
    end
  end
  return {id = id, name = name, value = value, valuetype = 'button', mouseOverText = tip, selectable = selectable,
    callback = callback}
end

-- A row of text that cannot be selected (X4 draws it in the normal text colour, over the whole row).
local function info(id, name)
  return {id = id, name = name, interactive = false}
end

local function header(name)
  return {id = 'header', name = name}
end

-- One button row per game of state.games (kind 'game') or state.lan (kind 'lan'); the number drawn, nil without a list.
local function add_games(rows, list, kind)
  if type(list) ~= 'table' then
    return nil
  end
  local shown = 0
  for index, game in ipairs(list) do
    if type(game) == 'table' and shown < MAX_LISTED_GAMES then
      local text, joinable = game_line(game)
      local key
      local join_request
      if kind == 'lan' then
        key = tonumber(game.index) or index
        join_request = 'JOINLAN|' .. key
      else
        key = field(game.id, 64)
        if key ~= '' then
          join_request = 'JOINGAME|' .. key
        end
      end
      joinable = joinable and join_request ~= nil
      local function can_join()
        return free() and joinable
      end
      local function join()
        if can_join() then
          request(join_request .. join_suffix())
        end
      end
      local tip = joinable and 'Join this game' or 'This game cannot be joined from here'
      rows[#rows + 1] = button('x4lan_lobby_' .. kind .. '_' .. key, text, 'Join', join, can_join, tip)
      shown = shown + 1
    end
  end
  if #list > shown then
    rows[#rows + 1] = info('x4lan_lobby_' .. kind .. '_more', 'and ' .. (#list - shown) .. ' more')
  end
  return shown
end

local function host()
  if not free() then
    return
  end
  local name = field(form.name, MAX_NAME_BYTES)
  if name == '' then
    name = DEFAULT_GAME_NAME
  end
  local public = form.public and 1 or 0
  if not drop_in_on() then
    lobby.fit_counts()   -- no drop-in slots (lobby.drop_in): 0 of them and at least MIN_PLAYERS players (defined below)
  end
  local players = form.players .. ''   -- a broken form fails here (the action's error row), not as a bad request
  if form.open > 0 then
    players = players .. '+' .. form.open   -- HOST|<public>|<players>+<drop-in slots>|<name>
  end
  local start = chosen_start()   -- HOST|...|<name>|<start> once the launcher listed the starts; without: its default
  local company = form.company == 'own' and '|company=own' or ''   -- shared: no field (the launcher's default, coop)
  local seta = (form.seta ~= 'all' and lobby.SETA_RULE_IDS[form.seta]) and ('|seta=' .. form.seta) or ''   -- all: no field
  local relations = (form.company == 'own' and form.relations ~= 'friendly' and lobby.RELATION_IDS[form.relations])
    and ('|relations=' .. form.relations) or ''   -- friendly (the default) or shared: no field
  request('HOST|' .. public .. '|' .. players .. '|' .. name .. (start and ('|' .. start.id) or '') .. company .. seta
    .. relations .. lobby.others_field(start) .. lobby.slots_field() .. lobby.p2p_field() .. lobby.autosave_field())
end

lobby.join_suffix = join_suffix

local function join_typed()
  local text = field(form.code, MAX_CODE_BYTES)
  if text ~= '' and free() then
    request('JOINCODE|' .. text .. join_suffix())
  end
end
lobby.host = host
lobby.join_typed = join_typed

-- The players dropdown's options, as X4's dropdowns take them.
local PLAYER_CHOICES = {}
local PLAYER_CHOICES_TOGETHER = {}   -- without drop-in joins (lobby.drop_in off): no game of 1 player
for count = 1, MAX_PLAYERS do
  local text = tostring(count)
  if count == 1 then
    text = '1 (you; the others come later)'
  end
  local choice = {id = tostring(count), text = text, icon = '', displayremoveoption = false}
  PLAYER_CHOICES[#PLAYER_CHOICES + 1] = choice
  if count >= MIN_PLAYERS then
    PLAYER_CHOICES_TOGETHER[#PLAYER_CHOICES_TOGETHER + 1] = choice
  end
end
local function player_choices()
  return drop_in_on() and PLAYER_CHOICES or PLAYER_CHOICES_TOGETHER
end
local DROP_IN_CHOICES = {}
for count = 0, MAX_DROP_IN do
  local text = count == 0 and 'none' or tostring(count)
  DROP_IN_CHOICES[#DROP_IN_CHOICES + 1] = {id = tostring(count), text = text, icon = '', displayremoveoption = false}
end

-- The players at the start and the drop-in slots, kept valid together (parse_host's rule): together at most
-- MAX_PLAYERS, and a game without drop-in slots has at least MIN_PLAYERS players.
local function fit_counts(changed)
  if not drop_in_on() then   -- drop-in joins off: no slots, every player loads together
    form.open = 0
    if form.players < MIN_PLAYERS then
      form.players = MIN_PLAYERS
    end
    return
  end
  if form.players + form.open > MAX_PLAYERS then
    if changed == 'open' then
      form.players = MAX_PLAYERS - form.open
    else
      form.open = MAX_PLAYERS - form.players
    end
  end
  if form.open == 0 and form.players < MIN_PLAYERS then
    if changed == 'open' then
      form.players = MIN_PLAYERS
    else
      form.open = 1
    end
  end
end
lobby.fit_counts = fit_counts

-- The Start dropdown (only once the launcher listed the starts): every player of the game starts in that start.
local STORY_TIP = 'Every player starts in this start\'s own ship, at its place, with its money, and plays its story as their own'
local SHIP_TIP = 'Every player starts in this start\'s own ship, at its place, with its money'
-- A game mod's own start (state.host_starts entry.galaxy, the launcher's hoststarts.py): the host's alone. X4 makes it for
-- the host as in single player (the mod's fleets, stations and crews); the other players start in a start of the base
-- game beside that galaxy (the Other players row: form.others; HOST's others=<id>). (Fields of the lobby table: the main
-- chunk is at LuaJIT's 200 locals.)
lobby.GALAXY_TIP = 'The mod\'s own start, made by X4 for you as in single player (its fleets, stations and crews); '
  .. 'the other players start in the start of the Other players row'
lobby.OTHERS_TIP = 'The start the other players begin in, in the galaxy of your start'
lobby.SLOT_TIP = 'This player\'s own start: each player of a mod\'s start gets its own copy of it (ship, crew, money, stations, fleet)'
-- A start in another galaxy (entry.universe: a total conversion's galaxy): the game's galaxy follows the host's start, and
-- the other players begin in a start of that same galaxy (entry.others); starts of any other galaxy are greyed there.
lobby.UNIVERSE_TIP = 'The mod\'s own start in its own galaxy: the whole game plays in that galaxy; '
  .. 'the other players start in the start of the Other players row, in the same galaxy'
lobby.OTHER_GALAXY_WHY = 'Another galaxy than the host\'s'
function lobby.start_tip(entry)
  if type(entry) == 'table' and type(entry.universe) == 'string' then
    return lobby.UNIVERSE_TIP
  end
  if type(entry) == 'table' and entry.galaxy == true then
    return type(entry.copies) == 'string' and (lobby.GALAXY_TIP .. '. ' .. entry.copies) or lobby.GALAXY_TIP
  end
  return (type(entry) == 'table' and entry.story == true) and STORY_TIP or SHIP_TIP
end
-- The starts the other players of a galaxy start may begin in: for a start of the default galaxy every listed start that
-- is no galaxy start and of no other galaxy; for a start of another galaxy (start.universe) the listed starts of that same
-- galaxy marked others. other_galaxy: the listed starts of the base game or of another galaxy than the host's start's.
-- host, list: the game's start and the starts it can have when they are not the Host form's (a saved game's).
function lobby.others_starts(other_galaxy, host, list)
  host = host or chosen_start()
  local where = type(host) == 'table' and type(host.universe) == 'string' and host.universe or nil
  local out = {}
  for _, entry in ipairs(list or host_starts()) do
    local fits
    if where then
      fits = entry.universe == where and entry.others == true
    else   -- a game mod's start of the default galaxy fits when every player may take it (entry.players: a copy each)
      fits = (entry.galaxy ~= true or entry.players == true) and entry.universe == nil
    end
    local elsewhere = entry.universe ~= where and (entry.galaxy ~= true or entry.others == true)
    if (fits and not other_galaxy) or (other_galaxy and not fits and elsewhere) then
      out[#out + 1] = entry
    end
  end
  return out
end
-- The other players' start now: the chosen one while listed, else the first of the host start's near starts (a mod's
-- galaxy: a start in its own sector or known space, hoststarts.near_rows), else the list's default, else its first.
function lobby.chosen_others()
  local list = lobby.others_starts()
  local default
  local host = chosen_start()
  local near = type(host) == 'table' and type(host.near) == 'table' and host.near or {}
  for _, entry in ipairs(list) do
    if entry.id == form.others then
      return entry
    end
    if entry.default == true and not default then
      default = entry
    end
  end
  if type(host) == 'table' and host.galaxy ~= true then   -- a base game start: its other players play it too by default
    for _, entry in ipairs(list) do
      if entry.id == host.id then
        return entry
      end
    end
  end
  for _, id in ipairs(near) do
    for _, entry in ipairs(list) do
      if entry.id == id then
        return entry
      end
    end
  end
  return default or list[1]
end
-- The Other players row: for a game mod's start (as before), and for a start of the base game when the game's mods have
-- a start every player may take (entry.players). No mod's start: no row, as before the mods.
function lobby.others_row_shown()
  local host = chosen_start()
  if type(host) ~= 'table' or host.universe ~= nil then
    return type(host) == 'table' and host.galaxy == true and #lobby.others_starts() > 0
  end
  if host.galaxy == true then
    return #lobby.others_starts() > 0
  end
  for _, entry in ipairs(host_starts()) do
    if entry.galaxy == true and entry.players == true and entry.universe == nil then
      return true
    end
  end
  return false
end
function lobby.others_choices()
  local choices = {}
  for _, entry in ipairs(lobby.others_starts()) do
    choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
      mouseovertext = type(entry.copies) == 'string' and entry.copies or lobby.start_tip(entry)}
  end
  local host = chosen_start()
  for _, entry in ipairs(type(host) == 'table' and host.universe == nil and host_starts() or {}) do
    if entry.galaxy == true and entry.players ~= true and entry.universe == nil and type(entry.players_why) == 'string' then
      choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
        active = false, mouseovertext = entry.players_why}   -- a mod's start whose copy cannot be made: its reason
    end
  end
  for _, entry in ipairs(lobby.others_starts(true)) do   -- never chosen: greyed with the reason
    choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
      active = false, mouseovertext = lobby.OTHER_GALAXY_WHY}
  end
  local current = lobby.chosen_others()
  return choices, current and current.id or nil
end
function lobby.choose_others(choice)
  for _, entry in ipairs(lobby.others_starts()) do
    if entry.id == choice then
      form.others = choice
    end
  end
end
-- ONE START PER PLAYER SLOT (starts-mod, 18 Dec; the owner: 'only 1 even if the mod had multiple starts could be given
-- out'): a row 'Player k' for every slot 2..players under the Other players row: as the Other players row (the default),
-- the host's own start (a copy when it is a mod's), or any start of that row's list (a base game start; a game mod's start
-- whose copy can be made: each slot its own copy). HOST's slots=<k>:<id>,... names the slots set (the launcher checks them).
lobby.SLOT_SAME = 'same'
lobby.SLOT_HOST = 'host'
function lobby.slot_choices(k)
  local choices = {{id = lobby.SLOT_SAME, text = 'As the other players', icon = '', displayremoveoption = false},
    {id = lobby.SLOT_HOST, text = 'Same as the host', icon = '', displayremoveoption = false}}
  for _, entry in ipairs(lobby.others_starts()) do
    choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
      mouseovertext = type(entry.copies) == 'string' and entry.copies or lobby.start_tip(entry)}
  end
  local slots = type(form.slots) == 'table' and form.slots or {}
  local current = slots[k] or lobby.SLOT_SAME
  for _, choice in ipairs(choices) do
    if choice.id == current then
      return choices, current
    end
  end
  return choices, lobby.SLOT_SAME   -- a start no longer listed (another host start chosen): as the others
end
function lobby.choose_slot(k, choice)
  form.slots = type(form.slots) == 'table' and form.slots or {}
  local choices = lobby.slot_choices(k)
  for _, entry in ipairs(choices) do
    if entry.id == choice then
      form.slots[k] = choice ~= lobby.SLOT_SAME and choice or nil
    end
  end
end
function lobby.slots_field()
  if not lobby.others_row_shown() then
    return ''
  end
  local items = {}
  for k = 2, math.min(tonumber(form.players) or 0, MAX_PLAYERS) do
    local _, current = lobby.slot_choices(k)
    if current ~= lobby.SLOT_SAME then
      items[#items + 1] = k .. ':' .. current
    end
  end
  return #items > 0 and ('|slots=' .. table.concat(items, ',')) or ''
end

-- HOST's others field: only for a galaxy start (the other players' start, always named).
function lobby.others_field(start)
  local others = type(start) == 'table' and start.galaxy == true and lobby.chosen_others() or nil
  if type(start) == 'table' and start.galaxy ~= true and lobby.others_row_shown() then
    local chosen = lobby.chosen_others()   -- a base start: named only when the others take a mod's start
    others = chosen and chosen.galaxy == true and chosen or nil
  end
  return others and ('|others=' .. others.id) or ''
end

-- The starts of this PC's game that cannot be hosted yet (state.host_starts_greyed: {id, label, why}, the launcher's
-- hoststarts.Starts.greyed): listed greyed after the others with the reason, never chosen.
lobby.GREYED_MAX = 60
lobby.GREYED_WHY_BYTES = 200
function lobby.greyed_starts(list)
  list = list or lobby.state and lobby.state.host_starts_greyed
  local out = {}
  if type(list) ~= 'table' then
    return out
  end
  for _, entry in ipairs(list) do
    local id = type(entry) == 'table' and type(entry.id) == 'string' and entry.id or ''
    if #out < lobby.GREYED_MAX and #id <= MAX_START_BYTES and id:match('^[a-z0-9_]+$') then
      out[#out + 1] = {id = id, label = entry.label, why = field(entry.why, lobby.GREYED_WHY_BYTES)}
    end
  end
  return out
end

local function start_row(rows)
  local starts = host_starts()
  if #starts == 0 then
    return
  end
  local function start_value()
    local choices = {}
    for _, entry in ipairs(starts) do
      choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
        mouseovertext = lobby.start_tip(entry)}
    end
    for _, entry in ipairs(lobby.greyed_starts()) do   -- every other start of this PC's game: greyed, the reason as tip
      choices[#choices + 1] = {id = 'x4lan_greyed_' .. entry.id, text = start_name(entry), icon = '',
        displayremoveoption = false, active = false, mouseovertext = 'Not offered for multiplayer yet: ' .. entry.why}
    end
    local current = chosen_start()
    return choices, current and current.id or starts[1].id
  end
  local function choose_start(_, choice)
    for _, entry in ipairs(host_starts()) do
      if entry.id == choice then
        form.start = choice
        lobby.redraw_next = true   -- a galaxy start has the Other players row
      end
    end
  end
  local current = chosen_start()
  rows[#rows + 1] = {id = 'x4lan_lobby_start', name = 'Start', valuetype = 'dropdown', value = start_value,
    callback = choose_start, selectable = free, mouseOverText = lobby.start_tip(current)}
  if lobby.my_cards() and lobby.my_cards().cards ~= false
    and lobby.is_custom_editor_start(current and current.id or form.start) and lobby.card_rule() == 'off' then
    rows[#rows + 1] = info('x4lan_lobby_start_cardwarn', lobby.CARD_BLANK_START_WARNING)
  end
  if lobby.others_row_shown() then
    rows[#rows + 1] = {id = 'x4lan_lobby_others', name = 'Other players', valuetype = 'dropdown', value = lobby.others_choices,
      callback = function(_, choice) lobby.choose_others(choice) end, selectable = free, mouseOverText = lobby.OTHERS_TIP}
    for k = 2, math.min(tonumber(form.players) or 0, MAX_PLAYERS) do   -- one start per player slot
      rows[#rows + 1] = {id = 'x4lan_lobby_slot' .. k, name = 'Player ' .. k, valuetype = 'dropdown',
        value = function() return lobby.slot_choices(k) end, callback = function(_, choice) lobby.choose_slot(k, choice) end,
        selectable = free, mouseOverText = lobby.SLOT_TIP}
    end
  end
end

-- The Host form's mods (state.host_mods: {folder, label, on, workshop}, every mod installed for this PC's X4; the
-- launcher's mods.py). The form lists the mods that are On, one On/Off row each, and an "Add a mod ..." button that
-- opens the full list (form.mods_open) with a filter (form.mods_filter, applied on Enter): a PC may have dozens. A change
-- sends MOD|<folder>|on or off, which the launcher keeps for the games hosted here; every player of such a game
-- runs exactly these mods (a joiner without them is told which). (Fields of the lobby table: the main chunk is at
-- LuaJIT's 200 locals.)
lobby.MOD_CHOICES = {
  {id = 'off', text = 'Off', icon = '', displayremoveoption = false},
  {id = 'on', text = 'On: every player runs it', icon = '', displayremoveoption = false},
}
lobby.MOD_TIP = 'Every player of this game runs this mod; a player without the same version is told so when joining'
lobby.MODS_MAX = 200        -- entries of state.host_mods read at most
lobby.MODS_SHOWN = 20       -- rows of the open list at most (the filter finds the others)
lobby.MODS_ON_MAX = 32      -- mods of one game at most (the launcher's mods.LIST_MAX)
lobby.MOD_FILTER_BYTES = 40
lobby.KNOWN_BYTES = 320
lobby.MODS_ADD_TIP = 'Every mod installed for this PC\'s X4: turn on the ones every player of the game runs'
lobby.mod_pending = {}      -- folder -> {on = bool, at = now, stamp = state.stamp}
lobby.MOD_PENDING_S = 4     -- keep optimistic toggle across stale polls until launcher state catches up
function lobby.mod_row_id(folder)
  return 'x4lan_lobby_mod_' .. tostring(folder or ''):gsub('[^%w_]', '_')
end
function lobby.mods_list()
  local list = type(lobby.state.host_mods) == 'table' and lobby.state.host_mods or {}
  local out = {}
  local t = lobby.now and lobby.now() or 0
  local stamp = type(lobby.state) == 'table' and lobby.state.stamp or nil
  for _, entry in ipairs(list) do
    if #out >= lobby.MODS_MAX then
      break
    end
    if type(entry) == 'table' and type(entry.folder) == 'string' and entry.folder ~= '' then
      local on = entry.on == true
      local pending = lobby.mod_pending[entry.folder]
      if pending then
        local age = t - (pending.at or 0)
        if age < 0 or age >= lobby.MOD_PENDING_S then
          lobby.mod_pending[entry.folder] = nil
        elseif (on == pending.on or #lobby.mods_note() > 0) and (stamp == nil or stamp ~= pending.stamp) then
          -- the launcher has answered; with a note it may have left the mod as it was
          lobby.mod_pending[entry.folder] = nil
        else
          on = pending.on == true
        end
      end
      out[#out + 1] = {folder = entry.folder, label = entry.label, version = entry.version, on = on, workshop = entry.workshop,
        known = lobby.known_text(entry.known)}
    end
  end
  return out
end
function lobby.version_text()
  local st = type(lobby.state) == 'table' and lobby.state or nil
  local mv = st and type(st.mod_version) == 'string' and st.mod_version or ''
  if mv ~= '' then
    return mv
  end
  local rel = st and type(st.release) == 'string' and st.release or ''
  if rel ~= '' then
    return 'Version ' .. rel:sub(1, 12)
  end
  return nil
end
function lobby.update_info()
  local st = type(lobby.state) == 'table' and lobby.state or nil
  return st and type(st.update_check) == 'table' and st.update_check or nil
end
function lobby.version_card_title(uc)
  uc = uc or lobby.update_info()
  if type(uc) == 'table' and type(uc.current) == 'string' and uc.current ~= '' then
    local cur = uc.current:gsub('^[vV]', '')
    if uc.channel == 'experimental' then
      local clean = cur:gsub('[%-%.][Ee][Xx][Pp][Ee][Rr][Ii][Mm][Ee][Nn][Tt][Aa][Ll]$', '')
      return 'Version ' .. clean .. ' (Experimental)'
    end
    return 'Version ' .. cur
  end
  return lobby.version_text()
end
function lobby.update_rows(rows)
  local uc = lobby.update_info()
  if not uc then
    return
  end
  local title = lobby.version_card_title(uc)
  if not title or title == '' then
    return
  end
  local status = type(uc.status) == 'string' and uc.status or ''
  local latest = type(uc.latest) == 'string' and uc.latest:gsub('^[vV]', '') or ''
  local url = type(uc.url) == 'string' and uc.url or ''
  if status == 'update_available' then
    local label = latest ~= '' and (title .. ' - New version available: v' .. latest) or (title .. ' - New version available')
    local btn = latest ~= '' and ('Download v' .. latest) or 'Download update'
    local tip = url ~= '' and ('Open the GitHub release page in your browser: ' .. url) or "Open the mod's releases page on GitHub in your browser"
    rows[#rows + 1] = button('x4lan_lobby_update', label, btn, function()
      request('OPENUPDATE')
    end, true, tip)
  elseif status == 'up_to_date' then
    rows[#rows + 1] = info('x4lan_lobby_version', title .. ' - Up to date')
  elseif status == 'checking' then
    rows[#rows + 1] = info('x4lan_lobby_version', title .. ' - Checking for updates...')
  else
    rows[#rows + 1] = button('x4lan_lobby_checkupdate', title, 'Check for updates', function()
      request('CHECKUPDATE')
    end, true, 'Check GitHub for a newer release of ' .. UI.NAME)
  end
end
function lobby.saves_folder_text()
  local st = type(lobby.state) == 'table' and lobby.state or nil
  local path = st and type(st.saves_folder) == 'string' and st.saves_folder or ''
  if path == '' then
    return '', ''
  end
  local short = path
  if #short > 52 then
    short = short:sub(1, 18) .. '...' .. short:sub(-31)
  end
  return short, path
end
function lobby.mod_label(entry)
  local base = field(entry.label or entry.folder, MAX_NAME_BYTES * 2)
  local ver = type(entry.version) == 'string' and entry.version:match('^%s*(.-)%s*$') or ''
  if ver ~= '' then
    ver = ver:gsub('^[vV]', '')
    if not string.find(string.lower(base), string.lower(ver), 1, true) then
      return base .. ' (v' .. ver .. ')'
    end
  end
  return base
end
function lobby.mods_send(folder, on)
  local want = on == true
  lobby.mod_pending[folder] = {
    on = want,
    at = lobby.now and lobby.now() or 0,
    stamp = type(lobby.state) == 'table' and lobby.state.stamp or nil,
  }
  lobby.redraw_next = true   -- a mod turned off leaves the short list
  request('MOD|' .. folder .. '|' .. (want and 'on' or 'off'))   -- one mod: short whatever the number on (spelled: 200 bytes)
end
-- The mods the form shows: the full list's matches of the filter (case-insensitive, plain text) while it is open (at
-- most MODS_SHOWN; the count of the others), else the ones that are On.
function lobby.mods_shown(list, open, typed)   -- the Host form's, or those the Continue form gives (SAVES.MODS)
  local out, more = {}, 0
  if list == nil then
    list, open, typed = lobby.mods_list(), form.mods_open, form.mods_filter
  end
  local filter = string.lower(field(typed, lobby.MOD_FILTER_BYTES))
  for _, entry in ipairs(list) do
    local wanted
    if open then
      wanted = filter == '' or string.find(string.lower(lobby.mod_label(entry) .. ' ' .. entry.folder), filter, 1, true) ~= nil
    else
      wanted = entry.on == true
    end
    if wanted and #out < lobby.MODS_SHOWN then
      out[#out + 1] = entry
    elseif wanted then
      more = more + 1
    end
  end
  return out, more
end
function lobby.mods_open(open)
  form.mods_open = open == true
  if not form.mods_open then
    form.mods_filter = ''
  end
  lobby.redraw_next = true
end
-- The launcher's line about a mod with a known problem in multiplayer (knownmods.py), or nil. It only says so: the mod's
-- button beside it works as ever.
function lobby.known_text(text)
  local clean = type(text) == 'string' and field(text, lobby.KNOWN_BYTES) or ''
  return clean ~= '' and clean or nil
end
-- The lobby's lines about the mods of this game (state.known_mods), for the host and for who waits for the Start.
function lobby.known_lines()
  local out = {}
  for _, text in ipairs(type(lobby.state.known_mods) == 'table' and lobby.state.known_mods or {}) do
    out[#out + 1] = lobby.known_text(text)
  end
  return out
end
function lobby.mods_more_text(more)
  return more > 0 and (more .. ' more: type a part of a name in Find a mod, then Enter') or nil
end
-- What the launcher turned on or off with the last click besides the mod itself, or why it did not turn it on
-- (state.host_mods_note: up to 4 lines).
function lobby.mods_note()
  local out = {}
  for _, line in ipairs(type(lobby.state.host_mods_note) == 'table' and lobby.state.host_mods_note or {}) do
    if #out < 4 and type(line) == 'string' then
      out[#out + 1] = field(line, 160)
    end
  end
  return out
end
function lobby.mod_rows(rows)
  local list = lobby.mods_list()
  if #list == 0 then
    return
  end
  local shown, more = lobby.mods_shown()
  if form.mods_open then
    rows[#rows + 1] = {id = 'x4lan_lobby_modfilter', name = 'Find a mod', mouseOverText = 'A part of a mod\'s name; Enter',
      edit = {hint = 'All ' .. #list .. ' mods', max = lobby.MOD_FILTER_BYTES,
        get = function() return form.mods_filter or '' end,
        set = function(text) form.mods_filter = text end,
        confirm = function() lobby.redraw_next = true end}}
  end
  for _, entry in ipairs(shown) do
    local on = entry.on == true
    local id = lobby.mod_row_id(entry.folder)
    rows[#rows + 1] = button(id, 'Mod: ' .. lobby.mod_label(entry),
      on and 'On (click to turn off)' or 'Off (click to turn on)',
      function()
        if free() then
          lobby.mods_send(entry.folder, not on)
        end
      end, free, lobby.MOD_TIP)
    if entry.known then
      rows[#rows + 1] = info('x4lan_lobby_modknown' .. #rows, entry.known)
    end
  end
  for i, line in ipairs(lobby.mods_note()) do
    rows[#rows + 1] = info('x4lan_lobby_modnote' .. i, line)
  end
  if form.mods_open then
    if lobby.mods_more_text(more) then
      rows[#rows + 1] = info('x4lan_lobby_modmore', lobby.mods_more_text(more))
    elseif #shown == 0 then
      rows[#rows + 1] = info('x4lan_lobby_modmore', 'No mod has this in its name.')
    end
    rows[#rows + 1] = button('x4lan_lobby_modsdone', 'Mods', 'Done', function() lobby.mods_open(false) end, free,
      'Close the list of mods')
  else
    rows[#rows + 1] = button('x4lan_lobby_modsadd', 'Mods', 'Add a mod ...', function() lobby.mods_open(true) end, free,
      lobby.MODS_ADD_TIP)
  end
end

-- The DLC packs of a NEW game (state.host_dlcs: {id, label, on, why}, every pack of this PC's X4; the launcher's dlcs.py),
-- under the mods' rows and as they are: the packs that are Off, one On/Off row each, and the row 'DLC packs' whose button
-- opens them all (form.dlcs_open). A friend without a pack that is off can join. A press sends DLC|<id>|on or off, kept
-- for the next new games; a saved game keeps the packs it was made with. A pack that is needed (why: by another pack or a
-- mod that is on; or a chosen start lives in it) stays on, and its row says so.
lobby.DLC_TIP = 'Off: the new game is made without this pack, and players who do not have it can join. '
  .. 'Saved games keep the packs they were made with'
lobby.DLCS_TIP = 'Every DLC pack of this PC\'s X4: turn off the ones a friend does not have, for a new game'
lobby.DLCS_MAX = 32
lobby.dlc_pending = {}      -- DLC id -> {on, at, stamp}, as lobby.mod_pending
-- The name of a start chosen on the form that lives in this pack, or nil.
function lobby.dlc_start(id)
  local chosen = {lobby.chosen_start()}
  if lobby.others_row_shown() then
    chosen[#chosen + 1] = lobby.chosen_others()
    for k = 2, math.min(tonumber(form.players) or 0, MAX_PLAYERS) do
      local _, slot = lobby.slot_choices(k)
      for _, entry in ipairs(lobby.host_starts()) do
        if entry.id == slot then
          chosen[#chosen + 1] = entry
        end
      end
    end
  end
  for _, entry in ipairs(chosen) do
    if type(entry) == 'table' and entry.dlc == id then
      return lobby.start_name(entry)
    end
  end
  return nil
end
function lobby.dlcs_list()
  local list = type(lobby.state.host_dlcs) == 'table' and lobby.state.host_dlcs or {}
  local out = {}
  local t = lobby.now and lobby.now() or 0
  for _, entry in ipairs(list) do
    if #out < lobby.DLCS_MAX and type(entry) == 'table' and type(entry.id) == 'string'
        and entry.id:match('^ego_dlc_[a-z0-9_]+$') then
      local on = entry.on == true
      local pending = lobby.dlc_pending[entry.id]
      if pending then
        local age = t - pending.at
        local newer = lobby.state.stamp == nil or lobby.state.stamp ~= pending.stamp
        if age < 0 or age >= lobby.MOD_PENDING_S or (on == pending.on and newer) then
          lobby.dlc_pending[entry.id] = nil
        else
          on = pending.on
        end
      end
      local why = field(entry.why, 120)
      if on and why == '' then
        local start = lobby.dlc_start(entry.id)
        why = start and ('The start ' .. start .. ' needs it.') or ''
      end
      out[#out + 1] = {id = entry.id, label = field(entry.label or entry.id, MAX_NAME_BYTES), on = on,
        why = on and why ~= '' and why or nil}
    end
  end
  return out
end
-- (the packs the form shows, how many are off): all of them while the list is open, else the ones that are Off.
function lobby.dlcs_shown()
  local out, off = {}, 0
  for _, entry in ipairs(lobby.dlcs_list()) do
    off = off + (entry.on and 0 or 1)
    if form.dlcs_open or not entry.on then
      out[#out + 1] = entry
    end
  end
  return out, off
end
function lobby.dlcs_open(open)
  form.dlcs_open = open == true
  lobby.redraw_next = true
end
function lobby.dlc_send(id, on)
  lobby.dlc_pending[id] = {on = on == true, at = lobby.now and lobby.now() or 0, stamp = lobby.state.stamp}
  lobby.redraw_next = true
  request('DLC|' .. id .. '|' .. (on and 'on' or 'off'))
end
function lobby.dlc_text(entry)
  if entry.why then
    return 'On. ' .. entry.why
  end
  return entry.on and 'On (click to turn off)' or 'Off (click to turn on)'
end
function lobby.dlc_rows(rows)
  if #lobby.dlcs_list() == 0 then
    return
  end
  local shown, off = lobby.dlcs_shown()
  for _, entry in ipairs(shown) do
    if entry.why then
      rows[#rows + 1] = info('x4lan_lobby_dlc_' .. entry.id, 'DLC pack: ' .. entry.label .. ': ' .. lobby.dlc_text(entry))
    else
      rows[#rows + 1] = button('x4lan_lobby_dlc_' .. entry.id, 'DLC pack: ' .. entry.label, lobby.dlc_text(entry), function()
        if free() then
          lobby.dlc_send(entry.id, not entry.on)
        end
      end, free, lobby.DLC_TIP)
    end
  end
  if form.dlcs_open then
    rows[#rows + 1] = button('x4lan_lobby_dlcsdone', 'DLC packs', 'Done', function() lobby.dlcs_open(false) end, free,
      'Close the list of DLC packs')
  else
    rows[#rows + 1] = button('x4lan_lobby_dlcschange', off == 0 and 'DLC packs: all on' or 'DLC packs', 'Change ...',
      function() lobby.dlcs_open(true) end, free, lobby.DLCS_TIP)
  end
end

-- Continue a game: the saved games of this PC (state.saved_games, the launcher's savedgames.page_rows: one row per game,
-- newest game first, with the time of its newest save beside its name). Each game's saves are a dropdown (its row's
-- list, newest first: autosaves, named saves, milestones, each with its players, the game time played and when it was
-- saved); the newest is chosen until the player picks another (form.saves, by the game's id). Continue sends
-- CONTINUE|<public>|<save id>|<name> for the chosen save (the Host form's Visibility, and its Game name or the saved
-- game's); the players and the start are the save's, every player comes back to the slot of its chat name.
-- (One table for the save choice's parts: the main chunk is at LuaJIT's 200 locals.)
local MAX_SAVED_SHOWN = 8
local MODE_NAMES = {coop = 'Shared company', factions = 'Own companies'}
local SAVES = {
  MAX_SHOWN = 16,                         -- a game's saves in its dropdown (savedgames.SAVES_MAX)
  -- a save's option in one line of the Host form's width (about 60 characters at 1080p): its kind, name and players on
  -- the left, at most LINE bytes less its right text (played, when; drawn smaller); the plain one: PLAIN bytes in all
  LINE = 62,
  PLAIN = 100,
  KINDS = {periodic = 'Autosave', player = 'Saved', milestone = 'Milestone'},
  TIP = 'The save the game continues from: its newest, an earlier autosave, a named save or a milestone',
  WHEN_TIP = 'When this game was last saved',
}
lobby.saves = SAVES
function SAVES.id_ok(id)
  return type(id) == 'string' and #id == 16 and id:match('^%x+$') ~= nil
end
local function saved_games()
  local list = type(lobby.state.saved_games) == 'table' and lobby.state.saved_games or {}
  local out = {}
  for _, game in ipairs(list) do
    if type(game) == 'table' and SAVES.id_ok(game.id) and #out < MAX_SAVED_SHOWN then
      out[#out + 1] = game
    end
  end
  return out
end
lobby.saved_games = saved_games
-- A game's saves to choose from (its row's list); a row without one (a launcher before 3 Dec): its own save alone.
function SAVES.of(game)
  local out = {}
  if type(game.list) == 'table' then
    for _, save in ipairs(game.list) do
      if type(save) == 'table' and SAVES.id_ok(save.id) and #out < SAVES.MAX_SHOWN then
        out[#out + 1] = save
      end
    end
  end
  if #out == 0 then
    out[1] = game
  end
  return out
end
function SAVES.key(game)
  return (type(game.game) == 'string' and game.game ~= '') and game.game or game.id
end
-- The game currently highlighted in the compact saved-games list (defaults to the newest game).
function SAVES.selected(list)
  if type(list) ~= 'table' or #list == 0 then
    return nil, nil
  end
  local want = form.selected_save_game
  if type(want) == 'string' and want ~= '' then
    for index, game in ipairs(list) do
      if SAVES.key(game) == want then
        return game, index
      end
    end
  end
  return list[1], 1
end
function SAVES.select(game)
  local key = SAVES.key(game)
  if form.selected_save_game ~= key then
    form.selected_save_game = key
    lobby.redraw_next = true
    return true
  end
  return false
end
function SAVES.has_options(save)   -- what few hosts need; Players and the new players' rows stand open under the save
  return (tonumber(save and save.players) or 0) > 1
end
SAVES.OPTIONS_TIP = 'Show or hide the option few hosts need for the selected save: which of its players you play'
-- The save chosen in the game's dropdown, else (none chosen, or the list no longer has it) the game's newest.
function SAVES.chosen(game)
  local saves = SAVES.of(game)
  local picked = form.saves[SAVES.key(game)]
  for _, save in ipairs(saves) do
    if save.id == picked then
      return save
    end
  end
  return saves[1]
end
function SAVES.choose(game, id)
  for _, save in ipairs(SAVES.of(game)) do
    if save.id == id then
      form.saves[SAVES.key(game)] = id
      return true
    end
  end
  return false
end
-- When a save was made: the launcher's "Today 12:08 PM" (savedgames.when_text), else its date.
function SAVES.when(save)
  local when = field(save.when, 24)
  return when ~= '' and when or field(save.date, 20)
end
function SAVES.players(save)
  local names = field(save.names, 160)
  if names == '' then
    return tostring(tonumber(save.players) or '?') .. ' players'
  end
  local out = {}
  for part in (names .. ','):gmatch('%s*([^,]*),') do
    out[#out + 1] = SAVES.readable(part) and part or (part .. ' (player ' .. (#out + 1) .. ')')
  end
  return table.concat(out, ', ')
end
-- Is there a letter in a name that X4 draws in an English game (U+0021 to U+0491: Latin, Greek, Cyrillic; '?' for the
-- rest)? The names in a row stand in slot order, so one without gets its player's number (native_gate_chat_core.lua K.look).
function SAVES.readable(name)
  return name:find('[\33-\126]') ~= nil or name:find('\194[\161-\191]') ~= nil
    or name:find('[\195-\209][\128-\191]') ~= nil or name:find('\210[\128-\145]') ~= nil
end
-- 9 Dec (slot select): the host's "Play as" of a save: {slot, text} for each of its players ("Player 2 (Ben)"), from the
-- save's names in slot order ("Ana, Ben"; "Player K" for a slot without one); the save's own player (save.slot) first
-- in meaning: SAVES.play_as(game) is nil until the host picks another one.
function SAVES.slot_choices(save)
  local out, index = {}, 0
  local count = tonumber(save.players) or 0
  for part in (field(save.names, 160) .. ','):gmatch('%s*([^,]*),') do
    index = index + 1
    if index > count then
      break
    end
    local label = 'Player ' .. index
    if part ~= '' and part ~= label then
      label = label .. ' (' .. part .. ')'
    end
    out[#out + 1] = {id = tostring(index), text = label, icon = '', displayremoveoption = false}
  end
  for slot = index + 1, count do
    out[#out + 1] = {id = tostring(slot), text = 'Player ' .. slot, icon = '', displayremoveoption = false}
  end
  return out
end
SAVES.picked = {}   -- game id -> the slot the host plays (its "Play as"), when it is not the save's own
function SAVES.play_as(game)
  return SAVES.picked[tostring(game.id)]
end
-- "Autosave", "Saved: Before the gate", "Milestone: cadet part 1".
-- A save's kind and name ("Saved: Our_base"); a save a player asked for says who ("Saved by Ana: Our_base": saves-1,
-- 11 Dec: every player's save is in every player's list, so each says whose it is; save.by from savedgames.save_row).
function SAVES.kind_name(save)
  local kind = SAVES.KINDS[save.kind] or SAVES.KINDS.periodic
  local by = field(save.by, 40)
  if save.kind == 'player' and by ~= '' then
    kind = kind .. ' by ' .. by
  end
  local name = field(save.save, 80)
  if save.kind == 'player' and string.lower(name) == 'desync' then
    local desc = field(save.description, 80)
    if desc ~= '' then
      return desc
    end
  end
  if name == '' or name == kind then
    return kind
  end
  return kind .. ': ' .. name
end
function SAVES.shortened(text, max_bytes)
  if #text <= max_bytes then
    return text
  end
  return field(text, max_bytes - 3) .. '...'
end
local function saved_title(game)
  local name = field(game.name, MAX_NAME_BYTES)
  return name ~= '' and name or DEFAULT_GAME_NAME
end
-- The chosen save (or the one given) of a game in one line: its start, company, players, game time and when it was saved.
local function saved_line(game, save)
  save = save or SAVES.chosen(game)
  local parts = {}
  local start = game_start_name(game.start)
  if start then
    parts[#parts + 1] = start
  end
  parts[#parts + 1] = MODE_NAMES[game.mode] or MODE_NAMES.coop
  parts[#parts + 1] = SAVES.players(save)
  if type(save.played) == 'string' and save.played ~= '' then
    parts[#parts + 1] = 'played ' .. field(save.played, 12)
  end
  local saved = field(save.save, 80)
  local by = field(save.by, 40)
  parts[#parts + 1] = 'saved ' .. SAVES.when(save):gsub('^%u%l%l%l', string.lower) .. (saved ~= '' and (' (' .. saved .. ')') or '')
    .. (by ~= '' and (' by ' .. by) or '')
  return table.concat(parts, ' · ')
end
lobby.saved_line = saved_line
-- The dropdown's options, one per save: kind and name with the players on the left, the game time played and when it was
-- saved on the right (text2); plain: all of it in one text (the options menu's rows draw no text2).
-- The players of a save in an option: their names, or "2 players" when no slot has one (X4's "Player 1, Player 2"
-- says no more than the count).
function SAVES.players_short(save)
  local names = SAVES.players(save)
  local count = tostring(tonumber(save.players) or '?') .. ' players'
  for part in (names .. ','):gmatch('%s*([^,]*),') do
    if not part:match('^Player %d+$') then
      return names, count
    end
  end
  return count, count
end
-- An option's left text in max_bytes: kind and name, then the players; names that do not fit become their count, and
-- then the save's name is cut.
function SAVES.option_left(save, max_bytes)
  local kind, sep = SAVES.kind_name(save), ' · '
  local names, count = SAVES.players_short(save)
  if #kind + #sep + #names <= max_bytes then
    return kind .. sep .. names
  end
  if #kind + #sep + #count <= max_bytes or #names > #count then
    names = count
  end
  return SAVES.shortened(kind, math.max(12, max_bytes - #sep - #names)) .. sep .. names
end
-- The dropdown's options, one per save: kind and name with the players on the left, the game time played and when it was
-- saved on the right (text2); plain: all of it in one text (the options menu's rows draw no text2). Each option's
-- mouse-over has the whole save (saved_line).
function SAVES.choices(game, plain)
  local choices = {}
  for _, save in ipairs(SAVES.of(game)) do
    local played = field(save.played, 12)
    local right = (played ~= '' and ('played ' .. played .. ' · ') or '') .. SAVES.when(save)
    local choice = {id = save.id, icon = '', displayremoveoption = false,
      mouseovertext = SAVES.kind_name(save) .. ': ' .. saved_line(game, save)}
    if plain then
      choice.text = SAVES.option_left(save, SAVES.PLAIN - #right - 4) .. ' · ' .. right
    else
      choice.text2 = SAVES.when(save)   -- its players and the time played stand in the line under the dropdown
      choice.text = SAVES.shortened(SAVES.kind_name(save), SAVES.LINE - 14 - #choice.text2)
    end
    choices[#choices + 1] = choice
  end
  return choices
end
-- The note of the chosen save (the host's own name is another slot's there), else the game's.
function SAVES.note(game, save)
  local text = (type(save.note) == 'string' and save.note ~= '') and save.note or game.note
  return type(text) == 'string' and field(text, 200) or ''
end
-- New players for a saved game (add-player, 9 Dec): a game continues with its saved players or more, up to MAX_PLAYERS;
-- the players past the save's are new and start with the start chosen here (default the game's own: id OWN_START, while
-- new players can take it: ADD.starts).
-- CONTINUE gets |players=N and |start=<id> (netplay.parse_continue). form.add_players / form.add_start by the game's id.
SAVES.ADD = {OWN_START = 'own',
  TIP = 'More players than the save has: the new players join this game as new players of its company, each in the ship '
    .. 'of the start chosen below',
  START_TIP = 'Where the new players start: the ship, place, money and inventory of that start (the company keeps its '
    .. 'standings, research and blueprints)',
  NOTE = 'New players start in their own ship at the chosen start. Anyone new joins with the same code.',
  -- add-player 3 (9 Dec): when the new players join (CONTINUE's open=K,..): with everyone at the start (the default: it
  -- works on every network, a missing returning player can stay parked, and the host's Resync works), or while the game
  -- runs (on the X4 Online server's relay; such a game is not restarted after a desync)
  JOIN_CHOICES = {{id = 'start', text = 'At the start, with everyone'}, {id = 'running', text = 'While the game runs'}},
  OPEN_DEFAULT = 'start',
  RELOAD_TIP = 'At the start: the new players load the game with everyone. While the game runs: they come later with the '
    .. 'code; the game is then saved and loaded again for everybody, with them in it',
  JOIN_TIP = 'At the start: the new players load the game with everyone. While the game runs: they join later with the '
    .. 'code; the game plays on the lobby server, the host must be player 1 of this save and every returning player '
    .. 'must be there at the start',
  SAME = 'same',
  SLOT_TIP = "This new player's own start; 'Same as above' takes the start chosen for every new player",
  -- a mod's start (entry.galaxy): what the capture alone makes, its stations and further ships, a later player has not
  MOD_TIP = 'The ship of the mod\'s start with its crew, place, money and inventory. A player who joins a saved game '
    .. 'does not get the start\'s stations and further ships',
  READING = 'Reading the starts of this saved game\'s mods...',
  HOST_ONLY = 'Only the host of a new game can have this start',
  OTHER_GALAXY = 'Another galaxy than this game\'s'}
lobby.add = SAVES.ADD
do
local ADD = SAVES.ADD
function ADD.saved(game)
  local save = SAVES.chosen(game)
  local n = tonumber(type(save) == 'table' and save.players) or tonumber(game.players) or 0
  return (n >= MIN_PLAYERS and n <= MAX_PLAYERS and n % 1 == 0) and n or 0
end
function ADD.players(game)
  local saved = ADD.saved(game)
  local n = type(form.add_players) == 'table' and tonumber(form.add_players[game.id]) or nil
  return (n and n >= saved and n <= MAX_PLAYERS) and n or saved
end
function ADD.choices(game)
  local saved, out = ADD.saved(game), {}
  for n = saved, saved > 0 and MAX_PLAYERS or -1 do
    out[#out + 1] = {id = tostring(n), icon = '', displayremoveoption = false,
      text = n == saved and (n .. ' players (as saved)') or (n .. ' players (' .. (n - saved) .. ' new)')}
  end
  return out, tostring(ADD.players(game))
end
function ADD.choose_players(game, choice)
  local n = tonumber(choice)
  if n and n >= ADD.saved(game) and n <= MAX_PLAYERS then
    form.add_players = type(form.add_players) == 'table' and form.add_players or {}
    form.add_players[game.id] = n
    return true
  end
  return false
end
-- The starts offered to a saved game's new players, the first one the choice until the host makes another: those the
-- continue takes, never one it would refuse (entry.new_why: the launcher asked milestone.py's own check, hoststarts.table);
-- the lists show the others greyed behind them (ADD.greyed).
-- The game's own start leads while it is one of them; else a start near it (a mod's galaxy), else the list's default. A save
-- whose start is not in the list (no list yet; its mod or DLC is off) keeps the game's own start in front.
-- The starts of the mods and DLC packs the chosen save was made with (state.save_starts, the launcher's answer to
-- SAVESTARTS|<save id>: they are not always those ticked on the Host form, whose list host_starts is): (starts, greyed),
-- the Host form's when the two are the same or nothing better is known. ADD.starts_note: what is still to be said of it.
function ADD.given(game)
  local id, given = SAVES.chosen(game).id, lobby.state.save_starts
  given = type(given) == 'table' and given.save == id and given or nil
  local now = lobby.now and lobby.now() or 0   -- asked again while no launcher has heard it: another round of a kept X4
  if type(id) == 'string' and not given and (lobby.asked_starts ~= id or now - (lobby.asked_starts_at or 0) >= 5) then
    lobby.asked_starts, lobby.asked_starts_at = id, now
    request('SAVESTARTS|' .. id)
  end
  return given
end
function ADD.table(game)
  local given = ADD.given(game)
  if given and type(given.starts) == 'table' then
    return host_starts(given.starts), lobby.greyed_starts(type(given.greyed) == 'table' and given.greyed or {})
  end
  return host_starts(), lobby.greyed_starts()
end
function ADD.starts_note(game)
  local given = ADD.given(game)
  return (not given or given.reading) and ADD.READING or type(given.why) == 'string' and field(given.why, lobby.GREYED_WHY_BYTES) or nil
end
function ADD.base(game)
  for _, entry in ipairs((ADD.table(game))) do
    if entry.id == game.start then
      return entry
    end
  end
end
function ADD.starts(game)
  local base = ADD.base(game)
  local out, first = {}, nil
  local near = type(base) == 'table' and type(base.near) == 'table' and base.near or {}
  local function rank(entry)   -- 1..#near: a near start, then the default, then the others
    for index, id in ipairs(near) do
      if id == entry.id then
        return index
      end
    end
    return #near + (entry.default == true and 1 or 2)
  end
  for _, entry in ipairs(lobby.others_starts(false, base or {}, (ADD.table(game)))) do
    if entry.new_why == nil then
      out[#out + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
        mouseovertext = entry.galaxy == true and ADD.MOD_TIP or nil}
      if first == nil or rank(entry) < first.rank then
        first = {rank = rank(entry), index = #out}
      end
    end
  end
  if base == nil or base.new_why == nil or #out == 0 then
    table.insert(out, 1, {id = ADD.OWN_START, text = "The game's own start", icon = '', displayremoveoption = false})
  elseif first.index > 1 then
    table.insert(out, 1, table.remove(out, first.index))
  end
  return out
end
-- Every other start of this PC's game, greyed with the reason a new player of this saved game cannot have it: none is
-- left out without a word (the owner, 28 Dec: 'players can't select modded starts when adding ppl to a modded save').
function ADD.greyed(game)
  local taken, out = {}, {}
  for _, choice in ipairs(ADD.starts(game)) do
    taken[choice.id] = true
  end
  local function add(entry, why)
    out[#out + 1] = {id = 'x4lan_greyed_' .. entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
      active = false, mouseovertext = why}
  end
  local base, starts, refused = ADD.base(game) or {}, ADD.table(game)
  for _, entry in ipairs(starts) do
    if not taken[entry.id] then
      local why = type(entry.new_why) == 'string' and entry.new_why
        or type(entry.players_why) == 'string' and entry.players_why
        or entry.universe ~= base.universe and ADD.OTHER_GALAXY or ADD.HOST_ONLY
      add(entry, field(why, lobby.GREYED_WHY_BYTES))
    end
  end
  for _, entry in ipairs(refused) do
    add(entry, 'Not offered for multiplayer yet: ' .. entry.why)
  end
  return out
end
function ADD.start(game, offered)
  local id = type(form.add_start) == 'table' and form.add_start[game.id] or nil
  offered = offered or ADD.starts(game)
  for _, choice in ipairs(offered) do
    if choice.id == id then
      return id
    end
  end
  return offered[1].id
end
function ADD.start_choices(game)
  local out = ADD.starts(game)
  local chosen = ADD.start(game, out)
  for _, choice in ipairs(ADD.greyed(game)) do
    out[#out + 1] = choice
  end
  return out, chosen
end
function ADD.choose_start(game, choice)
  if type(choice) ~= 'string' then
    return false
  end
  form.add_start = type(form.add_start) == 'table' and form.add_start or {}
  form.add_start[game.id] = choice
  return true
end
-- When the new players join: 'start' or 'running' (form.add_join by the game's id).
-- While drop-in joins are off (lobby.drop_in, as the Host form's drop-in slots) every new player joins at the start.
function ADD.join(game)
  if not drop_in_on() then
    return 'start'
  end
  local id = type(form.add_join) == 'table' and form.add_join[game.id] or nil
  return (id == 'start' or id == 'running') and id or ADD.OPEN_DEFAULT
end
function ADD.join_tip()
  return drop_in_on() and (lobby.friend_alone() and ADD.JOIN_TIP or ADD.RELOAD_TIP) or DROP_IN_OFF
end
function ADD.join_free()
  return drop_in_on() and free()
end
function ADD.join_choices(game)
  local out = {}
  for _, choice in ipairs(ADD.JOIN_CHOICES) do
    out[#out + 1] = {id = choice.id, text = choice.text, icon = '', displayremoveoption = false}
  end
  return out, ADD.join(game)
end
function ADD.choose_join(game, choice)
  if choice ~= 'start' and choice ~= 'running' then
    return false
  end
  form.add_join = type(form.add_join) == 'table' and form.add_join or {}
  form.add_join[game.id] = choice
  return true
end
-- One new player's own start (2 or more new players): SAME (the start above) or a start id (form.add_slot_start).
function ADD.slot_start(game, k)
  local chosen = type(form.add_slot_start) == 'table' and form.add_slot_start[game.id .. ':' .. k] or nil
  for _, choice in ipairs(chosen and ADD.starts(game) or {}) do
    if choice.id == chosen then
      return chosen
    end
  end
  return ADD.SAME
end
function ADD.slot_start_choices(game, k)
  local out = {{id = ADD.SAME, text = 'Same as above', icon = '', displayremoveoption = false}}
  local starts = ADD.start_choices(game)
  for _, choice in ipairs(starts) do
    out[#out + 1] = choice
  end
  return out, ADD.slot_start(game, k)
end
function ADD.choose_slot_start(game, k, choice)
  if type(choice) ~= 'string' then
    return false
  end
  form.add_slot_start = type(form.add_slot_start) == 'table' and form.add_slot_start or {}
  form.add_slot_start[game.id .. ':' .. k] = choice
  return true
end
-- The new players' slots: saved + 1 .. players.
function ADD.new_slots(game)
  local out = {}
  for k = ADD.saved(game) + 1, ADD.players(game) do
    out[#out + 1] = k
  end
  return out
end
-- The save's players by slot with the name of who last played each, then the new ones: "Player 1: Ana (you) ·
-- Player 2: Ben · Player 3: new, joins while the game runs".
function ADD.who(game, save)
  local parts, index = {}, 0
  local own = tonumber(SAVES.play_as(game)) or tonumber(save.slot) or 1
  local count = ADD.saved(game)
  -- names-1: the game's slot table (savedgames.slot_table: each slot's name in the newest save naming it, and when)
  local known = {}
  for _, entry in ipairs(type(game.slots) == 'table' and game.slots or {}) do
    if type(entry) == 'table' and tonumber(entry.slot) then
      known[tonumber(entry.slot)] = entry
    end
  end
  local function last(k)
    local entry = known[k]
    local when = entry and type(entry.when) == 'string' and field(entry.when, 40) or ''
    return when ~= '' and (', last played ' .. when:sub(1, 1):lower() .. when:sub(2)) or ''
  end
  local function older_name(k)
    local entry = known[k]
    local name = entry and type(entry.name) == 'string' and field(entry.name, MAX_NAME_BYTES) or ''
    return name ~= '' and name or 'unknown (an older save)'
  end
  for part in (field(save.names, 160) .. ','):gmatch('%s*([^,]*),') do
    index = index + 1
    if index > count then
      break
    end
    local name = (part ~= '' and part ~= ('Player ' .. index)) and part or older_name(index)
    parts[#parts + 1] = 'Player ' .. index .. ': ' .. name .. (index == own and ' (you)' or '') .. last(index)
  end
  for k = index + 1, count do
    parts[#parts + 1] = 'Player ' .. k .. ': ' .. older_name(k) .. (k == own and ' (you)' or '') .. last(k)
  end
  local later = ADD.join(game) == 'running'
  for _, k in ipairs(ADD.new_slots(game)) do
    parts[#parts + 1] = 'Player ' .. k .. ': new' .. (later and ', joins while the game runs' or '')
  end
  return table.concat(parts, ' · ')
end
-- The request's tail: '' for the saved players.
function ADD.fields(game)
  local n, saved = ADD.players(game), ADD.saved(game)
  if saved == 0 or n <= saved then
    return ''
  end
  local start = ADD.start(game)
  local own, slots = {}, ADD.new_slots(game)
  if #slots > 1 then
    for _, k in ipairs(slots) do
      local mine = ADD.slot_start(game, k)
      if mine ~= ADD.SAME and mine ~= ADD.OWN_START then
        own[#own + 1] = k .. ':' .. mine
      end
    end
  end
  local tail = '|players=' .. n .. (start ~= ADD.OWN_START and ('|start=' .. start) or '')
  if #own > 0 then
    tail = tail .. '|starts=' .. table.concat(own, ',')
  end
  if ADD.join(game) == 'running' then
    local list = {}
    for _, k in ipairs(slots) do
      list[#list + 1] = tostring(k)
    end
    tail = tail .. '|open=' .. table.concat(list, ',')
  end
  return tail
end
end
-- The mods of a game that goes on from a save (state.save_mods, the launcher's answer to SAVEMODS|<save id>: {save, own, added:
-- folders, own_line, new_line, note}; savemods.py): the save's own are named and stay on, the others of this PC
-- (state.host_mods) can be added as on the Host form. A press sends SAVEMOD|<save id>|<folder>|on or off, kept for that save;
-- CONTINUE then says mods=1. With nothing added the form asks for the same game as ever.
SAVES.MODS = {pending = {}}
do
local M = SAVES.MODS
M.TIP = 'Every player of the game that goes on from this save runs this mod; a player without the same version is told so when joining'
M.ADD_TIP = 'Every other mod installed for this PC\'s X4: turn on the ones this game gets from now on. The save itself is not changed'
function M.given(game)
  local id, given = SAVES.chosen(game).id, lobby.state.save_mods
  given = type(given) == 'table' and given.save == id and given or nil
  local now = lobby.now and lobby.now() or 0   -- asked again while no launcher has heard it (ADD.given)
  if SAVES.id_ok(id) and not given and #lobby.mods_list() > 0 and (M.asked ~= id or now - (M.asked_at or 0) >= 5) then
    M.asked, M.asked_at = id, now
    request('SAVEMODS|' .. id)
  end
  return given
end
local function named(list)
  local out = {}
  for _, folder in ipairs(type(list) == 'table' and list or {}) do
    out[folder] = true
  end
  return out
end
-- The mods that can be added, as rows of the Host form's list (on: added), nil when this save can have none: the launcher has
-- not said it, or the save's own mods are not on this PC (its Continue says which).
function M.list(game)
  local given = M.given(game)
  if not given or type(given.own) ~= 'table' then
    return nil
  end
  local own, added, out = named(given.own), named(given.added), {}
  local now, stamp = lobby.now and lobby.now() or 0, lobby.state.stamp
  for _, entry in ipairs(lobby.mods_list()) do
    if not own[entry.folder] then
      local on, pending = added[entry.folder] == true, M.pending[given.save .. entry.folder]
      local told = on == (pending or {}).on or type(given.note) == 'table' and #given.note > 0   -- a note: it may have stayed as it was
      if pending and (now < pending.at or now - pending.at >= lobby.MOD_PENDING_S or told and stamp ~= pending.stamp) then
        M.pending[given.save .. entry.folder], pending = nil, nil
      end
      if pending then
        on = pending.on
      end
      out[#out + 1] = {folder = entry.folder, label = entry.label, version = entry.version, on = on, known = entry.known}
    end
  end
  return out, given
end
function M.send(save_id, folder, on)
  M.pending[save_id .. folder] = {on = on, at = lobby.now and lobby.now() or 0, stamp = lobby.state.stamp}
  lobby.redraw_next = true
  request('SAVEMOD|' .. save_id .. '|' .. folder .. '|' .. (on and 'on' or 'off'))
end
function M.open(open)
  form.save_mods_open, form.save_mods_filter = open, ''
  lobby.redraw_next = true
end
function M.fields(game)
  for _, entry in ipairs(M.list(game) or {}) do
    if entry.on then
      return '|mods=1'
    end
  end
  return ''
end
function M.rows(rows, game)
  local list, given = M.list(game)
  if not list then
    return
  end
  local function line(id, text)
    local clean = type(text) == 'string' and field(text, lobby.KNOWN_BYTES) or ''
    if clean ~= '' then
      rows[#rows + 1] = info('x4lan_lobby_savemod_' .. id, clean)
    end
  end
  line('own', given.own_line)
  if #list == 0 then
    return
  end
  local open = form.save_mods_open == true
  local shown, more = lobby.mods_shown(list, open, form.save_mods_filter)
  if open then
    rows[#rows + 1] = {id = 'x4lan_lobby_savemod_filter', name = 'Find a mod', mouseOverText = 'A part of a mod\'s name; Enter',
      edit = {hint = 'All ' .. #list .. ' other mods', max = lobby.MOD_FILTER_BYTES,
        get = function() return form.save_mods_filter or '' end,
        set = function(text) form.save_mods_filter = text end,
        confirm = function() lobby.redraw_next = true end}}
  end
  for _, entry in ipairs(shown) do
    rows[#rows + 1] = button('x4lan_lobby_savemod_at_' .. entry.folder:gsub('[^%w_]', '_'), 'Mod: ' .. lobby.mod_label(entry),
      entry.on and 'On (click to turn off)' or 'Off (click to turn on)',
      function()
        if free() then
          M.send(given.save, entry.folder, not entry.on)
        end
      end, free, M.TIP)
    line('known' .. #rows, entry.known)
  end
  for i, text in ipairs(type(given.note) == 'table' and given.note or {}) do
    if i <= 4 then
      line('note' .. i, text)
    end
  end
  line('new', given.new_line)
  if open then
    line('more', lobby.mods_more_text(more) or #shown == 0 and 'No mod has this in its name.' or '')
  end
  rows[#rows + 1] = button('x4lan_lobby_savemod_open', 'Mods', open and 'Done' or 'Add a mod to this save ...',
    function() M.open(not open) end, free, open and 'Close the list of mods' or M.ADD_TIP)
end
end
local function continue_game(game, save)
  if not free() then
    return
  end
  save = save or SAVES.chosen(game)
  local id = SAVES.id_ok(save.id) and save.id or game.id
  local name = field(form.name, MAX_NAME_BYTES)
  if name == '' then
    name = field(game.name, MAX_NAME_BYTES)
  end
  local slot = SAVES.play_as(game)   -- the host's "Play as" (9 Dec): CONTINUE's slot=K
  local text = 'CONTINUE|' .. (form.public and '1' or '0') .. '|' .. id .. '|' .. name .. SAVES.ADD.fields(game)
    .. (slot and ('|slot=' .. slot) or '') .. (save == SAVES.chosen(game) and SAVES.MODS.fields(game) or '')
    .. lobby.autosave_field(game)
  if request(text) ~= false and lobby.taken and lobby.taken.text == text then
    lobby.taken.game = game   -- its row's button says 'Preparing...' (lobby.taken_label)
  end
end
lobby.continue_game = continue_game
local CONTINUE_TIP = 'Host this game again from the save chosen below: every player comes back to the ship and company '
  .. 'of their chat name; a player who does not come stays parked'

local function continue_rows(rows)
  local ADD = SAVES.ADD
  local list = saved_games()
  if #list == 0 then
    return
  end
  rows[#rows + 1] = header('Continue a game')
  local sel_game, sel_index = SAVES.selected(list)
  for index, game in ipairs(list) do
    local is_sel = (index == sel_index)
    local label = saved_title(game) .. ' (' .. SAVES.when(SAVES.of(game)[1]) .. ')'
    rows[#rows + 1] = button('x4lan_lobby_continue_pick' .. index, label, is_sel and 'Selected' or 'Select',
      function() SAVES.select(game) end, function() return free() and not is_sel end,
      'Select this saved game to continue or inspect its checkpoints')
  end
  if sel_game then
    local save = SAVES.chosen(sel_game)
    rows[#rows + 1] = button('x4lan_lobby_continue', saved_title(sel_game) .. ' (' .. SAVES.when(SAVES.of(sel_game)[1])
      .. '): ' .. SAVES.kind_name(save) .. ', ' .. saved_line(sel_game, save), 'Continue',
      function() continue_game(sel_game) end, free, CONTINUE_TIP)
    if #SAVES.of(sel_game) > 1 then
      rows[#rows + 1] = {id = 'x4lan_lobby_continue_save', name = 'Save', valuetype = 'dropdown',
        value = function()
          return SAVES.choices(sel_game, true), SAVES.chosen(sel_game).id
        end,
        callback = function(_, choice)
          if SAVES.choose(sel_game, choice) then
            lobby.redraw_next = true
          end
        end,
        selectable = free, mouseOverText = SAVES.TIP}
    end
    if ADD.saved(sel_game) > 0 and ADD.saved(sel_game) < MAX_PLAYERS then
      rows[#rows + 1] = {id = 'x4lan_lobby_continue_players', name = 'Players', valuetype = 'dropdown',
        value = function() return ADD.choices(sel_game) end,
        callback = function(_, choice)
          if ADD.choose_players(sel_game, choice) then
            lobby.redraw_next = true
          end
        end,
        selectable = free, mouseOverText = ADD.TIP}
      if ADD.players(sel_game) > ADD.saved(sel_game) then
        rows[#rows + 1] = {id = 'x4lan_lobby_continue_start', name = 'New players start', valuetype = 'dropdown',
          value = function() return ADD.start_choices(sel_game) end,
          callback = function(_, choice) ADD.choose_start(sel_game, choice) end,
          selectable = free, mouseOverText = ADD.START_TIP}
        local slots = ADD.new_slots(sel_game)
        if #slots > 1 then
          for _, k in ipairs(slots) do
            rows[#rows + 1] = {id = 'x4lan_lobby_continue_start_' .. k, name = 'Player ' .. k .. ' starts',
              valuetype = 'dropdown', value = function() return ADD.slot_start_choices(sel_game, k) end,
              callback = function(_, choice) ADD.choose_slot_start(sel_game, k, choice) end,
              selectable = free, mouseOverText = ADD.SLOT_TIP}
          end
        end
        rows[#rows + 1] = {id = 'x4lan_lobby_continue_join', name = 'New players join', valuetype = 'dropdown',
          value = function() return ADD.join_choices(sel_game) end,
          callback = function(_, choice)
            if ADD.choose_join(sel_game, choice) then
              lobby.redraw_next = true
            end
          end,
          selectable = ADD.join_free, mouseOverText = ADD.join_tip()}
        rows[#rows + 1] = info('x4lan_lobby_continue_new', ADD.NOTE)
        rows[#rows + 1] = ADD.starts_note(sel_game) and info('x4lan_lobby_continue_starts', ADD.starts_note(sel_game)) or nil
      end
    end
    SAVES.MODS.rows(rows, sel_game)
    if ADD.saved(sel_game) > 0 then
      rows[#rows + 1] = info('x4lan_lobby_continue_who', ADD.who(sel_game, save))
    end
    local note_text = SAVES.note(sel_game, save)
    if note_text ~= '' then
      rows[#rows + 1] = info('x4lan_lobby_continue_note', note_text)
    end
    if SAVES.has_options(save) then
      local open = form.save_options_open == true
      rows[#rows + 1] = button('x4lan_lobby_continue_options', 'Save options', open and 'Hide' or 'Show', function()
        form.save_options_open = not (form.save_options_open == true)
        lobby.redraw_next = true
      end, free, SAVES.OPTIONS_TIP)
      if open then
        if (tonumber(save.players) or 0) > 1 then
          rows[#rows + 1] = {id = 'x4lan_lobby_continue_slot', name = 'Play as', valuetype = 'dropdown',
            value = function()
              local chosen = SAVES.chosen(sel_game)
              return SAVES.slot_choices(chosen), SAVES.play_as(sel_game) or tostring(tonumber(chosen.slot) or 1)
            end,
            callback = function(_, choice)
              local slot = tonumber(choice)
              if slot and slot >= 1 and slot <= MAX_PLAYERS then
                local own = tonumber(SAVES.chosen(sel_game).slot)
                SAVES.picked[tostring(sel_game.id)] = (slot ~= own) and tostring(math.floor(slot)) or nil
                lobby.redraw_next = true
              end
            end,
            selectable = free, mouseOverText = 'Which player of this save you play: your own by default; another one plays '
              .. "that player's ship, missions and story (the others see whose it was)"}
        end
      end
    end
  end
  rows[#rows + 1] = button('x4lan_lobby_opensaves', 'Saved games', 'Open saves folder', function()
    request('OPENSAVES')
  end, true, 'Open the folder where ' .. UI.NAME .. ' keeps your multiplayer saves')
  rows[#rows + 1] = button('x4lan_lobby_changesaves', 'Save location', 'Change saves folder ...', function()
    request('CHANGESAVESDIR')
  end, free, 'Choose a folder on another drive for your multiplayer saves (moves existing saves automatically)')
  if type(lobby.state) == 'table' and lobby.state.saves_folder_custom == true then
    rows[#rows + 1] = button('x4lan_lobby_resetsaves', 'Save location', 'Reset to default folder', function()
      request('RESETSAVESDIR')
    end, free, 'Switch back to the default saves folder')
  end
end

local function host_rows(rows)
  local ver = lobby.version_text()
  rows[#rows + 1] = header(ver and ('Host a game  (' .. ver .. ')') or 'Host a game')
  local function visibility()
    return form.public and 'Public' or 'Private'
  end
  local function toggle()
    form.public = not form.public
  end
  rows[#rows + 1] = button('x4lan_lobby_public', 'Visibility', visibility, toggle, free,
    'Public: listed on the server for everyone. Private: joined with the code only')
  local function players_value()
    return player_choices(), tostring(form.players)
  end
  -- X4 calls this with the dropdown's choice; selecting the row itself calls it without one.
  local function choose_players(_, choice)
    local count = tonumber(choice)
    if count and count >= 1 and count <= MAX_PLAYERS then
      form.players = math.floor(count)
      fit_counts('players')
    end
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_players', name = 'Players', valuetype = 'dropdown', value = players_value,
    callback = choose_players, selectable = free, mouseOverText = 'How many players load the game together, you included'}
  local function drop_in_value()
    return DROP_IN_CHOICES, tostring(drop_in_on() and form.open or 0)
  end
  local function choose_drop_in(_, choice)
    local count = tonumber(choice)
    if count and count >= 0 and count <= MAX_DROP_IN then
      form.open = math.floor(count)
      fit_counts('open')
    end
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_dropin', name = 'Drop-in slots', valuetype = 'dropdown', value = drop_in_value,
    callback = choose_drop_in, selectable = function() return drop_in_on() and free() end,   -- greyed at 0 while off
    mouseOverText = drop_in_on() and lobby.later_tip() or DROP_IN_OFF}
  start_row(rows)
  lobby.mod_rows(rows)
  lobby.dlc_rows(rows)
  local function company_value()
    return COMPANY_CHOICES, form.company
  end
  local function choose_company(_, choice)
    if choice == 'shared' or choice == 'own' then
      form.company = choice
      redraw()   -- the Relations row is open with own companies only
    end
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_company', name = 'Company', valuetype = 'dropdown', value = company_value,
    callback = choose_company, selectable = free, mouseOverText = COMPANY_TIP}
  rows[#rows + 1] = {id = 'x4lan_lobby_relations', name = 'Relations', valuetype = 'dropdown',
    value = function() return lobby.RELATION_CHOICES, form.relations end,
    callback = function(_, choice) if lobby.RELATION_IDS[choice] then form.relations = choice end end,
    selectable = function() return free() and form.company == 'own' end, mouseOverText = lobby.RELATION_TIP}
  if lobby.autosave_of() then
    rows[#rows + 1] = {id = 'x4lan_lobby_autosave', name = 'Autosave', valuetype = 'dropdown',
      value = function() return UI.AUTOSAVE_CHOICES, lobby.autosave_of() end,
      callback = function(_, choice) lobby.choose_autosave(nil, choice) end,
      mouseOverText = lobby.AUTOSAVE_TIP, selectable = free}
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_seta', name = 'SETA', valuetype = 'dropdown',
    value = function() return lobby.SETA_CHOICES, form.seta end,
    callback = function(_, choice) if lobby.SETA_RULE_IDS[choice] then form.seta = choice end end,
    selectable = free, mouseOverText = lobby.SETA_TIP}
  if lobby.my_cards() and lobby.my_cards().cards ~= false then   -- the players' own custom starts: this PC's rules
    local rule = lobby.card_rule()
    rows[#rows + 1] = {id = 'x4lan_lobby_cardrules', name = 'Own starts', valuetype = 'dropdown',
      value = function() return lobby.CARD_RULE_CHOICES, (lobby.card_rule()) end,
      callback = function(_, choice)
        if lobby.CARD_RULE_IDS[choice] then request(lobby.card_rules_request(choice, select(2, lobby.card_rule()))) end
      end, selectable = free, mouseOverText = lobby.CARD_RULE_TIP}
    if rule ~= 'off' then
      rows[#rows + 1] = {id = 'x4lan_lobby_hostcard', name = "Host's custom start", valuetype = 'dropdown',
        value = function() return lobby.my_card_choices(true) end,
        callback = function(_, choice)
          local text = lobby.choose_card((lobby.my_card_choices(true)), choice)
          if text then request(text) end
        end, selectable = free, mouseOverText = lobby.MY_CARD_TIP}
      if not lobby.has_saved_custom_starts() then
        rows[#rows + 1] = info('x4lan_lobby_hostcard_hint', lobby.NO_CARDS_HINT)
      end
      rows[#rows + 1] = {id = 'x4lan_lobby_cardbudget', name = 'Own start budget', valuetype = 'dropdown',
        value = lobby.card_budget_choices,
        callback = function(_, choice) request(lobby.card_rules_request((lobby.card_rule()), choice)) end,
        selectable = free,
        mouseOverText = 'What an own start may be worth at most: its money and X4\'s average prices of its ship, equipment and wares'}
      rows[#rows + 1] = {id = 'x4lan_lobby_cardrelations', name = 'Own start relations', valuetype = 'dropdown',
        value = function() return lobby.CARD_RELATION_CHOICES, select(3, lobby.card_rule()) end,
        callback = function(_, choice) local r = lobby.card_relations_request(choice); if r then request(r) end end,
        selectable = function() return free() and form.company == 'own' end,
        mouseOverText = lobby.CARD_RELATION_TIP}
    end
    local warn = lobby.card_mismatch_warning()
    local cur_start = chosen_start()
    local shown_at_start = rule == 'off' and lobby.is_custom_editor_start(cur_start and cur_start.id or form.start)
    if warn and not (shown_at_start and warn == lobby.CARD_BLANK_START_WARNING) then
      rows[#rows + 1] = info('x4lan_lobby_cardwarn', warn)
    end
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_p2p', name = 'Direct connections', valuetype = 'dropdown',
    value = function() return lobby.P2P_CHOICES, form.p2p end,
    callback = function(_, choice) if lobby.P2P_IDS[choice] then form.p2p = choice end end,
    selectable = free, mouseOverText = lobby.P2P_TIP}
  if lobby.loading_view() then
    rows[#rows + 1] = {id = 'x4lan_lobby_loading', name = 'Dynamic Sector Loading', valuetype = 'dropdown',
      value = function() return lobby.LOADING_CHOICES, (lobby.loading_view()) end,
      callback = function(_, choice)
        local text = lobby.loading_request(choice)
        if text then request(text) end
      end,
      selectable = function() return free() and select(3, lobby.loading_view()) == true end,
      mouseOverText = lobby.LOADING_TIP}
    rows[#rows + 1] = info('x4lan_lobby_loading_line', (select(2, lobby.loading_view())))
  end
  if lobby.joining_view() then
    rows[#rows + 1] = {id = 'x4lan_lobby_joining', name = 'Joining', valuetype = 'dropdown',
      value = function() return lobby.JOINING_CHOICES, (lobby.joining_view()) end,
      callback = function(_, choice)
        local text = lobby.joining_request(choice)
        if text then request(text) end
      end,
      selectable = function() return free() and select(3, lobby.joining_view()) == true end,
      mouseOverText = lobby.JOINING_TIP}
    rows[#rows + 1] = info('x4lan_lobby_joining_line', (select(2, lobby.joining_view())))
  end
  rows[#rows + 1] = {
    id = 'x4lan_lobby_name',
    name = 'Game name',
    mouseOverText = 'Shown in the list of games; empty: "' .. DEFAULT_GAME_NAME .. '"',
    edit = {
      hint = DEFAULT_GAME_NAME,
      max = MAX_NAME_BYTES,
      get = function()
        return form.name
      end,
      set = function(text)
        form.name = text
      end,
    },
    fallback = info('x4lan_lobby_name', 'Game name: ' .. DEFAULT_GAME_NAME),
  }
  rows[#rows + 1] = button('x4lan_lobby_host', 'Host the game', 'Host', host, free,
    'Make the session on this PC and get a join code for the other players')
  continue_rows(rows)
end

local function join_rows(rows)
  rows[#rows + 1] = header('Join a game')
  rows[#rows + 1] = {
    id = 'x4lan_lobby_code',
    name = 'Code or address',
    mouseOverText = 'A join code (K7QX-3FNA), an invite code (X4MP-...) or an address (10.0.0.5:47001); Enter joins',
    edit = {
      hint = 'Join code, invite code or address',
      max = MAX_CODE_BYTES,
      get = function()
        return form.code
      end,
      set = function(text)
        form.code = text
      end,
      confirm = join_typed,
    },
    fallback = info('x4lan_lobby_code', 'Typing is not available here: copy the code, then use the clipboard row'),
  }
  rows[#rows + 1] = button('x4lan_lobby_joincode', 'Join with this code or address', 'Join', join_typed, free,
    'Join the game of the code typed above')
  local function join_clipboard()
    if free() then
      request('JOIN' .. join_suffix())
    end
  end
  rows[#rows + 1] = button('x4lan_lobby_join', 'Join with the code on the clipboard', 'Join', join_clipboard, free,
    'Copy the code the host sent you, then press this')
end

local function list_rows(rows)
  local state = lobby.state
  local waiting_text = phase() == 'browsing' and 'Looking for games...' or 'Press Refresh to list the games.'
  rows[#rows + 1] = header('Public games')
  local function browse()
    if free() then
      request('BROWSE')
    end
  end
  rows[#rows + 1] = button('x4lan_lobby_browse', 'Look for games again', 'Refresh', browse, free,
    'Ask the server for its public games and look for games on this network')
  local public = add_games(rows, state.games, 'game')
  local lan_count = type(state.lan) == 'table' and #state.lan or -1
  local drawn_lists = tostring(public or -1) .. '/' .. lan_count .. '/' .. tostring(state.stamp)
  if drawn_lists ~= lobby.lists_noted then   -- the next report says what the page showed (the launcher logs what it gave)
    lobby.lists_noted = drawn_lists
    note('GAMES public=' .. tostring(public or 'none') .. ' lan=' .. (lan_count >= 0 and lan_count or 'none')
      .. ' phase=' .. tostring(phase()) .. ' stamp=' .. tostring(state.stamp))
  end
  if public == nil then
    rows[#rows + 1] = info('x4lan_lobby_game_none', waiting_text)
  elseif #state.games == 0 then
    rows[#rows + 1] = info('x4lan_lobby_game_none', 'No public games right now.')
  end
  rows[#rows + 1] = header('LAN games')
  local lan = add_games(rows, state.lan, 'lan')
  if lan == nil then
    rows[#rows + 1] = info('x4lan_lobby_lan_none', waiting_text)
  elseif #state.lan == 0 then
    rows[#rows + 1] = info('x4lan_lobby_lan_none', 'No games found on this network.')
  end
  -- Windows Firewall has no rule for the launcher's Python (state.firewall, from the launcher): a LAN scan hears
  -- nothing and other players cannot reach a game hosted here; one click asks Windows for the rule.
  if state.firewall == 'blocked' then
    local function allow()
      request('FIREWALL')
    end
    rows[#rows + 1] = button('x4lan_lobby_lan_firewall', 'Windows Firewall may hide LAN games', 'Allow', allow, free,
      'Ask Windows to let ' .. UI.NAME .. ' hear LAN games and take direct connections (Windows asks for permission)')
  end
end

function lobby.code_note()
  return UI.code_note(lobby.state)
end
-- What the host has to know of this lobby (state.notice = {level, text}, nethost.host_notice): a line that changes its address
-- all the time, a Move that did not happen, a save that could not be continued. Until 1 Jan 2027 no page drew it.
function lobby.host_warning()
  local said = lobby.state.notice
  return type(said) == 'table' and type(said.text) == 'string' and said.text ~= '' and said.text or nil
end

-- The game being made or joined: its code, the connection, the players, Start (the host).
local function game_rows(rows)
  local state = lobby.state
  if lobby.code_note() then
    rows[#rows + 1] = info('x4lan_lobby_codenote', lobby.code_note().text)
    if type(lobby.code_note().hint) == 'string' then
      rows[#rows + 1] = info('x4lan_lobby_codehint', lobby.code_note().hint)
    end
  end
  if lobby.host_warning() then
    rows[#rows + 1] = info('x4lan_lobby_hostwarning', lobby.host_warning())
  end
  local code = type(state.code) == 'string' and state.code ~= '' and state.code or nil
  if code or state.invite then
    local name = code and ('Join code: ' .. field(code, MAX_NAME_BYTES)) or 'Copy the invite code again'
    local function copy()
      request('COPY')
    end
    local function has_code()
      return lobby.state.code ~= nil or lobby.state.invite ~= nil
    end
    rows[#rows + 1] = button('x4lan_lobby_copy', name, 'Copy', copy, has_code,
      'Put the code on the clipboard to send it to the other players')
  end
  local network = network_line(state.network)
  if network then
    rows[#rows + 1] = info('x4lan_lobby_network', network)
  end
  -- The router opened the ports but a firewall on this PC blocked them (state.network.firewall == 'blocked'): one
  -- click asks Windows for a firewall rule for the launcher's own Python (Windows shows its permission prompt).
  if type(state.network) == 'table' and state.network.firewall == 'blocked' then
    local function allow()
      request('FIREWALL')
    end
    rows[#rows + 1] = button('x4lan_lobby_firewall', 'Allow direct connections (Windows asks first)', 'Allow', allow,
      nil, 'Let other players connect to this PC directly instead of through the server\'s relay')
  end
  if type(state.players) == 'table' and #state.players > 0 then
    rows[#rows + 1] = header('Players')
    for index, player in ipairs(state.players) do
      if type(player) == 'table' then
        local slot = tonumber(player.slot) or index
        local name = 'Player ' .. slot .. (player.host and ' (host)' or '')
        local ready = player.ready and 'ready' or 'not ready yet'
        rows[#rows + 1] = info('x4lan_lobby_player' .. slot, name .. ': ' .. ready)
      end
    end
  end
  if lobby.my_cards() and ((not state.host and (state.phase == 'waiting' or state.phase == 'joined'))
      or (state.host and state.phase == 'hosting' and lobby.my_cards().cards ~= false and lobby.card_rule() ~= 'off')) then
    local is_saved = false
    if state.host then
      is_saved = type(state.game) == 'table' and state.game.continued == true
      if not is_saved then
        for _, entry in ipairs(type(state.slot_info) == 'table' and state.slot_info or {}) do
          if type(entry) == 'table' and entry.new ~= true and ((type(entry.last) == 'string' and entry.last ~= '') or entry.yours == true) then
            is_saved = true
            break
          end
        end
      end
    else
      for _, entry in ipairs(type(state.slot_info) == 'table' and state.slot_info or {}) do
        if type(entry) == 'table' and tonumber(entry.slot) == tonumber(state.slot) and entry.new ~= true
          and ((type(entry.last) == 'string' and entry.last ~= '') or entry.yours == true) then
          is_saved = true
          break
        end
      end
    end
    if not is_saved then
      local host_only = state.host == true
      local choices = lobby.my_card_choices(host_only)
      if #choices > 1 then
        rows[#rows + 1] = {id = 'x4lan_lobby_joinstart', name = 'Your start', valuetype = 'dropdown',
          value = function() return lobby.my_card_choices(host_only) end,
          callback = function(_, choice)
            local text = lobby.choose_card((lobby.my_card_choices(host_only)), choice)
            if text then request(text) end
          end, selectable = function() return true end,
          mouseOverText = 'Pick your own start for this game before the host presses Start'}
        if lobby.shared_start_line() then
          rows[#rows + 1] = info('x4lan_lobby_joinstart_company', lobby.shared_start_line())
        end
      end
    end
  end
  for i, text in ipairs(lobby.known_lines()) do
    rows[#rows + 1] = info('x4lan_lobby_known' .. i, text)
  end
  if state.host then
    local function can_start()
      return lobby.state.can_start == true
    end
    local function start()
      lobby.start_press()
    end
    local asked = lobby.start_question()
    if asked then
      rows[#rows + 1] = info('x4lan_lobby_question', lobby.START_QUESTION)
    end
    rows[#rows + 1] = button('x4lan_lobby_startgame', 'Start the game', asked and 'Start anyway' or 'Start', start, can_start,
      'Load the game now with the players who are ready')
    if asked then
      rows[#rows + 1] = button('x4lan_lobby_wait', 'Wait for the other players', 'Wait', lobby.start_wait, nil,
        'The game starts only when you press Start')
    end
  end
end

-- With a server whose game runs (state.game=='running', from the helper) there is one row per open start, and
-- choosing one joins the running game in that slot.
local function start_picker_rows(rows, starts)
  for _, start in ipairs(starts) do
    local slot = tonumber(start.slot)
    local label = tostring(start.label or start.start or '')
    if slot then
      local function can_join()
        return phase() == 'idle' and not start.taken and lobby.state.joinable ~= false
      end
      rows[#rows + 1] = {
        id = 'x4lan_lobby_start' .. slot,
        name = 'Join as ' .. label,
        value = start.taken and 'Taken' or 'Join',
        valuetype = 'button',
        mouseOverText = 'Join the running game with this start: X4 loads the game as it is now',
        callback = function()
          request('JOIN' .. slot)
        end,
        selectable = can_join,
      }
    end
  end
end

-- The kit names a server (x4ls serve): nobody hosts, there is no code, Join is the one choice.
local function server_join_row(rows)
  rows[#rows + 1] = {
    id = 'x4lan_lobby_join',
    name = lobby.state.join_label or 'Join the game',
    value = 'Join',
    valuetype = 'button',
    mouseOverText = 'Join the server; the game loads when every player is here',
    callback = function()
      request('JOIN')
    end,
    selectable = function()
      return phase() == 'idle'
    end,
  }
end

-- The LAN lobby of before netplay (neither lobby.netplay nor lobby.server): the invite code goes through the clipboard.
local function lan_rows(rows)
  local function idle()
    return phase() == 'idle'
  end
  rows[#rows + 1] = {
    id = 'x4lan_lobby_host',
    name = 'Host a game',
    value = 'Host',
    valuetype = 'button',
    mouseOverText = 'Start a session on this PC and get an invite code for the other players',
    callback = function()
      request('HOST')
    end,
    selectable = idle,
  }
  rows[#rows + 1] = {
    id = 'x4lan_lobby_join',
    name = 'Join a game (invite code from the clipboard)',
    value = 'Join',
    valuetype = 'button',
    mouseOverText = 'Copy the invite code the host sent you, then press this',
    callback = function()
      request('JOIN')
    end,
    selectable = idle,
  }
  rows[#rows + 1] = {
    id = 'x4lan_lobby_copy',
    name = 'Copy the invite code again',
    value = 'Copy',
    valuetype = 'button',
    callback = function()
      request('COPY')
    end,
    selectable = function()
      return phase() == 'hosting' and lobby.state.invite ~= nil
    end,
  }
end

-- The phases the server and LAN pages could cancel before netplay.
local OLD_CANCELS = {hosting = true, joined = true, joining = true}

local function cancel_row(can_cancel)
  return {
    id = 'x4lan_lobby_cancel',
    name = 'Cancel',
    value = 'Cancel',
    valuetype = 'button',
    callback = function()
      request('CANCEL')
    end,
    selectable = can_cancel,
  }
end

local function old_cancellable()
  return OLD_CANCELS[phase()] == true
end

local function line_rows()
  local rows = {}
  for index = 1, STATE_LINES do
    rows[#rows + 1] = {id = 'header', name = function()
      return line(index)
    end}
  end
  return rows
end

-- How this PC's Steam starts X4 (state.steam_play from the launcher: on, pending, steam_running; steamlib.py) and, in an
-- X4 that Steam's Play started through X4 Online (lobby.single), Single-player: X4 starts again as Steam starts it, in
-- the player's own profile.
-- X4 from GOG (state.shop 'gog', shop.py): no switch, for Steam's Play has nothing to do with it (steam.on is not there).
-- A PC with both shops' X4 (state.x4_copy: now, next): which of them X4 Online plays, from its next start on.
UI.SHOP_NAMES = {steam = 'Steam', gog = 'GOG'}
UI.COPY_TIP = 'This PC has X4 from Steam and from GOG: both play with everybody. ' .. UI.NAME .. ' starts the one you choose here'
function UI.copy_view()
  local copy = type(lobby.state.x4_copy) == 'table' and lobby.state.x4_copy or nil
  local now, next_one = copy and UI.SHOP_NAMES[copy.now], copy and UI.SHOP_NAMES[copy.next]
  if not now or not next_one then
    return nil
  end
  local other = copy.next == 'gog' and 'steam' or 'gog'
  return {text = (now == next_one and 'Plays your X4 from ' or 'Next start: your X4 from ') .. next_one,
    button = 'Use X4 from ' .. UI.SHOP_NAMES[other], request = 'X4COPY|' .. other}
end

local function steam_rows(rows)
  local steam = type(lobby.state.steam_play) == 'table' and lobby.state.steam_play or nil
  local copy = UI.copy_view()
  if not steam and not copy and not lobby_config.single then
    return
  end
  rows[#rows + 1] = header(lobby.state.shop == 'gog' and 'X4 from GOG' or 'Steam')
  if copy then
    rows[#rows + 1] = button('x4lan_lobby_x4copy', copy.text, copy.button, function()
      if free() then
        request(copy.request)
      end
    end, free, UI.COPY_TIP)
  end
  if lobby_config.single then
    local function single()
      if free() then
        request('SINGLEPLAYER')
      end
    end
    rows[#rows + 1] = button('x4lan_lobby_single', 'Play single-player (X4 starts again in your own profile)',
      'Single-player', single, free, 'X4 starts again as Steam starts it, with your own profile, saves and settings')
  end
  if steam and steam.on ~= nil then
    local on = steam.on == true
    local function toggle()
      if free() then
        request('STEAMPLAY|' .. (on and '0' or '1'))
      end
    end
    rows[#rows + 1] = button('x4lan_lobby_steamplay', "Steam's Play starts " .. UI.NAME, on and 'On' or 'Off', toggle, free,
      'On: Play in Steam opens X4 here, in its multiplayer profile (Single-player is one click away). Off: Steam starts X4 as before')
    if steam.pending == true then
      rows[#rows + 1] = info('x4lan_lobby_steampending', 'This takes effect once Steam is closed.')
      if PIPE and steam.steam_running == true then
        local function restart()
          if free() then
            request('STEAMRESTART')
          end
        end
        rows[#rows + 1] = button('x4lan_lobby_steamrestart', 'Restart Steam now (X4 closes)', 'Restart', restart, free,
          'Steam closes and starts again with this setting')
      end
    end
  end
  if steam then
    if steam.mp_profile == true then   -- a Steam-started X4 in the player's own profile (the helper's steam_view)
      local function mp_profile()
        if free() then
          request('MPPROFILE')
        end
      end
      rows[#rows + 1] = button('x4lan_lobby_mpprofile', 'Restart in the multiplayer profile (once: Host and Join then need no restart)',
        'Restart', mp_profile, free, 'X4 closes and opens again on this page in its multiplayer profile; your own profile, saves and settings stay as they are')
    end
  end
end
lobby.steam_rows = steam_rows

-- A drop-in game whose session offers starts chosen at join (phase 'choosing', state.choices = {{index, label,
-- gamestart}, ...}, state.slot): one row per start, JOINSTART|<index> (0: the slot's own start, beside the host). The
-- launcher makes the ship when the player joins. (The rows of the join-starts branch, kept for its tests and launcher.)
local CHOICES_SHOWN_MAX = 40
local function choosing()
  return phase() == 'choosing'
end

-- The state's choices that can be sent: an index 0..255 that is a whole number, at most CHOICES_SHOWN_MAX of them.
local function choices()
  local list = type(lobby.state.choices) == 'table' and lobby.state.choices or {}
  local out = {}
  for _, choice in ipairs(list) do
    local index = type(choice) == 'table' and tonumber(choice.index) or nil
    if index and index >= 0 and index <= 255 and index == math.floor(index) and #out < CHOICES_SHOWN_MAX then
      out[#out + 1] = {index = math.floor(index), label = field(tostring(choice.label or ''), MAX_NAME_BYTES),
        gamestart = type(choice.gamestart) == 'string' and choice.gamestart:match('^[a-z0-9_]+$') and choice.gamestart or nil}
    end
  end
  return out, #list
end
lobby.choices = choices

local function pick_start(index)
  if choosing() then
    request('JOINSTART|' .. string.format('%d', index))
  end
end
lobby.pick_start = pick_start

local CHOICE_TIP_HOST = "Start beside the host, in the session start's own ship"
local CHOICE_TIP = "Start with this start's ship, place and money; it is made in the running game when you join"

local function choice_rows(rows)
  local list, total = choices()
  for _, choice in ipairs(list) do
    local index = choice.index
    rows[#rows + 1] = button('x4lan_lobby_choice' .. string.format('%d', index), choice.label, 'Start here',
      function() pick_start(index) end, choosing, index == 0 and CHOICE_TIP_HOST or CHOICE_TIP)
  end
  if total > #list then
    rows[#rows + 1] = info('x4lan_lobby_choice_more', 'and ' .. (total - #list) .. ' more')
  end
end

-- The netplay page (lobby.netplay): by phase the start rows (host, join, the lists) or the game being made.
-- Send report as rows (the options menu the views cannot draw into): the notices, the note, the button, the code.
local function report_rows(rows, why)
  rows[#rows + 1] = header('Problem report')
  local auto = type(lobby.state.report_auto) == 'table' and lobby.state.report_auto or nil
  if auto and auto.notice then
    rows[#rows + 1] = button('x4lan_report_notice', tostring(auto.text or UI.NAME .. ' sends its game logs after each game and after autosaves.'),
      'OK', function()
        request('REPORTNOTICE')
      end, true, UI.SEND_TIP)
  end
  local value, _, tip, _, press = UI.send_switch(lobby.state)
  if value then
    rows[#rows + 1] = button('x4lan_report_all', UI.SEND_LABEL, value, function() request(press) end, true, tip)
  end
  for _, item in ipairs(UI.host_report_rows(lobby.state)) do
    if item.kind == 'text' then
      rows[#rows + 1] = info(item.id, item.label)
    else
      local request_text = item.request
      rows[#rows + 1] = button(item.id, item.label, item.value, function()
        request(request_text)
      end, true, item.tip)
    end
  end
  for index, notice in ipairs(UI.report_notices(lobby.state)) do
    rows[#rows + 1] = info('x4lan_report_notice' .. index, notice[1])
  end
  rows[#rows + 1] = {id = 'x4lan_report_note', name = 'What happened (optional)', edit = {hint = 'What happened?',
    max = UI.REPORT_NOTE_BYTES, get = function() return form.report_note end,
    set = function(text) form.report_note = tostring(text or '') end},
    fallback = info('x4lan_report_note', 'Send report without a note here (typing is not available)')}
  local report = UI.report_now(lobby.state)
  local busy = report and report.state == 'sending'
  rows[#rows + 1] = button('x4lan_report_send', 'Send a problem report', busy and 'Sending...' or 'Send', function()
    local now_shown = UI.report_now(lobby.state)
    if not (now_shown and now_shown.state == 'sending') then
      request(UI.report_request(false, why, form.report_note))
    end
  end, not busy, UI.REPORT_TIP)
  local title, text, _, code = UI.report_words(report)
  if not title then
    title, text, code = UI.report_last_words(lobby.state)
  end
  if code then
    rows[#rows + 1] = button('x4lan_report_copy', title, 'Copy', function()
      request('COPYREPORT')
    end, true, text)
  elseif title then
    rows[#rows + 1] = info('x4lan_report_state', title .. ' ' .. text)
  end
end

-- The player's name (names-1, 10 Dec): state.player_name = {name, source, from}: the name the others see (the page's own,
-- a /name, the Steam name) and where it comes from. Enter keeps a typed one (NAME|<text>); empty and Enter: Steam's again.
local PLAYER_NAME_CHARS = 24   -- the chat's limit (native_gate_chat_core.lua K.NAME_CHARS)
local function player_name_text(text)
  text = tostring(text or ''):gsub('%s+', ' '):gsub('[%c|{}\\"]', ''):gsub('^ ', ''):gsub(' $', '')
  return field(text, MAX_NAME_BYTES)
end
local function name_rows(rows)
  local view = type(lobby.state.player_name) == 'table' and lobby.state.player_name or nil
  if not view then
    return
  end
  local shown = type(view.name) == 'string' and field(view.name, MAX_NAME_BYTES) or ''
  local from = type(view.from) == 'string' and field(view.from, 80) or ''
  rows[#rows + 1] = header('You')
  rows[#rows + 1] = {
    id = 'x4lan_lobby_playername',
    name = 'Your name' .. (from ~= '' and (' (' .. from .. ')') or ''),
    mouseOverText = 'What the other players see: in the lobby, the chat and the saved games. Enter keeps a new one; '
      .. 'empty and Enter: ' .. (lobby.state.shop == 'gog' and 'no name of your own any more' or 'your Steam name again'),
    edit = {
      hint = 'Your name',
      max = PLAYER_NAME_CHARS,
      get = function()
        if form.player_name == nil then
          return shown
        end
        return form.player_name
      end,
      set = function(text)
        form.player_name = text
      end,
      confirm = function()
        local text = player_name_text(form.player_name or shown)
        form.player_name = nil
        request('NAME|' .. text)
      end,
    },
    fallback = info('x4lan_lobby_playername', 'Your name: ' .. (shown ~= '' and shown or 'none: the others see Player and your number')),
  }
end

-- The keys that open the chat (chatkeys.py): state.chat_keys = {keys (X4's key names), source, from}. Enter keeps typed
-- keys (CHATKEY|<text>: one character such as / or a backslash, a letter, F1..F12 or a key name such as backslash); empty
-- and Enter: the default again. The row shows US labels; in a game '/' and '\\' are the characters typed on any
-- keyboard (native_gate_chat.lua M.KEY_CHARS), other keys go by this keyboard's labels.
local CHAT_KEY_LABELS = {slash = '/', backslash = '\\', rbracket = ']', lbracket = '[', semicolon = ';', apostrophe = "'",
  equals = '=', minus = '-', grave = '`', comma = ',', period = '.'}
local CHAT_KEY_TIP = 'The keys that open the chat in a game: one character such as / or \\, a letter, F1 to F12, or a key '
  .. 'name such as backslash; several with spaces. Enter keeps them; empty and Enter: / , \\ and F11 again (/ and \\ as typed on your keyboard). A key your own X4 '
  .. 'controls use is swapped for a free one at the start'
local function chat_keys_shown(keys)
  local out = {}
  for name in tostring(keys or ''):gmatch('%S+') do
    local label = CHAT_KEY_LABELS[name] or (name:match('^f%d+$') and name:upper()) or name
    out[#out + 1] = label
  end
  return field(table.concat(out, ' '), 60)
end
local function chat_key_text(text)
  return field(tostring(text or ''):gsub('[%c|{}"]', ''):gsub('%s+', ' '), 60)
end
local function chat_key_rows(rows)
  local view = type(lobby.state.chat_keys) == 'table' and lobby.state.chat_keys or nil
  if not view then
    return
  end
  local shown = chat_keys_shown(view.keys)
  local from = type(view.from) == 'string' and field(view.from, 80) or ''
  rows[#rows + 1] = {
    id = 'x4lan_lobby_chatkey',
    name = 'Chat key' .. (from ~= '' and (' (' .. from .. ')') or ''),
    mouseOverText = CHAT_KEY_TIP,
    edit = {
      hint = 'Chat key',
      max = 60,
      get = function()
        if form.chat_keys == nil then
          return shown
        end
        return form.chat_keys
      end,
      set = function(text)
        form.chat_keys = text
      end,
      confirm = function()
        local text = chat_key_text(form.chat_keys or shown)
        form.chat_keys = nil
        request('CHATKEY|' .. text)
      end,
    },
    fallback = info('x4lan_lobby_chatkey', 'Chat key: ' .. shown),
  }
end
local function my_card_rows(rows)
  if not lobby.my_cards() then
    return
  end
  rows[#rows + 1] = {id = 'x4lan_lobby_mycard', name = 'Your custom start', valuetype = 'dropdown',
    value = lobby.my_card_choices,
    callback = function(_, choice)
      local text = lobby.choose_card((lobby.my_card_choices()), choice)
      if text then request(text) end
    end, selectable = free, mouseOverText = lobby.MY_CARD_TIP}
  if lobby.my_cards().cards ~= false and not lobby.has_saved_custom_starts() then
    rows[#rows + 1] = info('x4lan_lobby_mycard_hint', lobby.NO_CARDS_HINT)
  end
end

local function netplay_rows(rows)
  local current = phase()
  local progress = progress_line(lobby.state.progress)
  if progress then
    rows[#rows + 1] = info('x4lan_lobby_progress', progress)
  end
  if free() or current == 'starting' or current == 'nohelper' then
    lobby.update_rows(rows)
    name_rows(rows)
    chat_key_rows(rows)
    lobby.map_rows(rows)
    my_card_rows(rows)
    host_rows(rows)
    join_rows(rows)
    list_rows(rows)
    steam_rows(rows)
  elseif current == 'choosing' then
    choice_rows(rows)
  elseif current == 'restart' and lobby.state.restart_cancel == true then
    rows[#rows + 1] = info('x4lan_lobby_restarttime', lobby.countdown_text())
    rows[#rows + 1] = button('x4lan_lobby_restartnow', 'Restart now', 'Restart', function() lobby.restart_now() end, true,
      'X4 closes at once and comes back in its multiplayer profile')
    rows[#rows + 1] = button('x4lan_lobby_cancel', 'Cancel', 'Cancel', function() lobby.restart_cancel() end, true,
      'No restart: back to the Multiplayer page')
  elseif lobby.mods_ask() and current ~= 'error' then   -- the host's mods: the same list and the same one press (native.mods_view)
    local ask = lobby.mods_ask()
    lobby.ask_note_shown(ask)
    local mods, marked, fetched = lobby.ask_list(ask)
    rows[#rows + 1] = info('x4lan_lobby_modstitle', lobby.MODS_TITLE)
    for index, mod in ipairs(mods) do
      rows[#rows + 1] = info('x4lan_lobby_mod' .. index, (lobby.ask_marked(mod) and '! ' or '') .. field(mod.name, 60) .. ' ' .. field(mod.version, 24)
        .. ', ' .. lobby.ask_from(mod))
    end
    if lobby.ask_cannot(ask) then
      rows[#rows + 1] = info('x4lan_lobby_modscannot', lobby.ask_cannot(ask))
    end
    if ask.busy ~= true then
      if fetched then
        rows[#rows + 1] = info('x4lan_lobby_modskept', lobby.MODS_KEPT)
      end
      if marked then
        rows[#rows + 1] = info('x4lan_lobby_modswarning', lobby.MODS_WARNING)
      end
      rows[#rows + 1] = button('x4lan_lobby_modsno', 'No', 'No', function() request('CANCEL') end, true, 'Back to the list of games')
      if ask.accept == true then
        rows[#rows + 1] = button('x4lan_lobby_modsaccept', 'Yes, install and join', 'Yes', lobby.ask_press, lobby.ask_ready, lobby.ask_tip(ask))
      end
    end
  elseif current ~= 'session' and current ~= 'restart' then
    game_rows(rows)
  end
  if current == 'error' and PIPE then
    rows[#rows + 1] = {id = 'x4lan_lobby_openlog', name = 'Open log folder', value = 'Open', valuetype = 'button',
      callback = function()
        request('OPENLOG')
      end,
      mouseOverText = "Show the mod's log in Explorer: " .. log_place()}
  end
  if free() then   -- the start and error phases (in the game, the in-session page has its own)
    report_rows(rows, current == 'error' and 'error' or 'manual')
  end
  if cancellable() and not (lobby.mods_ask() and lobby.mods_ask().busy ~= true) then   -- (the mods' own No)
    rows[#rows + 1] = cancel_row(cancellable)
  end
end

-- The page's rows, made again for every draw: the netplay page (lobby.netplay: a release, or x4ls lobby running
-- netplay), a kit's server page (lobby.server: Join the game, the start picker) or the LAN lobby of before.
local function page_rows()
  local rows = line_rows()
  rows[#rows + 1] = {id = 'line'}
  local state = lobby.state
  if lobby_config.netplay then
    netplay_rows(rows)
    return rows
  end
  if not lobby_config.server then
    lan_rows(rows)
  elseif state.game == 'running' and type(state.starts) == 'table' then
    start_picker_rows(rows, state.starts)
  else
    server_join_row(rows)
  end
  rows[#rows + 1] = cancel_row(old_cancellable)
  return rows
end
lobby.page_rows = page_rows

-- Drawing ----------------------------------------------------------------------------------------------------------------

local EDIT_TEXT_PROPERTIES, draw_rows   -- set in the block below, read after it
do   -- drawing: their locals end with the block (the chunk is at LuaJIT's 200 locals)
local TEXT_PROPERTIES = {font = 'Zekton outlined', fontsize = 10, x = 5, y = 2}   -- the options menu's standard text
EDIT_TEXT_PROPERTIES = {fontsize = UI.TEXT, x = 5}
local EDIT_BOX_HEIGHT = 19                                                         -- the menu's standard text height
local DEFAULT_COLUMNS = 5                                                          -- the options page's table

-- An edit box row (X4's options menu has no row type for one): the label in column 2 and the box from column 3 on, as
-- the menu's own value rows. row.edit: hint (shown while empty), max (characters), get/set (the form), confirm (Enter).
local function edit_row(ftable, row, columns)
  columns = columns or DEFAULT_COLUMNS
  local edit = row.edit
  local drawn = ftable:addRow({id = row.id}, {})
  drawn[2]:setColSpan(columns - 4):createText(row.name, TEXT_PROPERTIES)
  if row.mouseOverText then
    drawn[2].properties.mouseOverText = row.mouseOverText
  end
  local cell = drawn[columns - 2]
  local box = cell:createEditBox({height = EDIT_BOX_HEIGHT, description = row.name, defaultText = edit.hint,
    maxChars = edit.max, active = free()})
  box:setText(tostring(edit.get() or ''), EDIT_TEXT_PROPERTIES)
  cell.handlers.onEditBoxActivated = function()
    lobby.editing = true
    lobby.typed_at = now()
  end
  cell.handlers.onTextChanged = function(_, text)
    lobby.typed_at = now()
    if type(text) == 'string' then
      edit.set(text)
    end
  end
  -- X4 confirms a box on Enter and also when the player clicks elsewhere in a table (by_click): only Enter acts.
  cell.handlers.onEditBoxDeactivated = function(_, text, _, confirmed, by_click)
    lobby.editing = false
    if type(text) == 'string' then
      edit.set(text)
    end
    if confirmed and not by_click and edit.confirm then
      local ok, why = pcall(edit.confirm)
      if not ok then
        note('ACTION_ERROR ' .. row.id .. ' ' .. tostring(why))
      end
    end
  end
  local options = lobby.options
  if options and options.preselectOption == row.id then   -- the selection X4 keeps over a refresh
    pcall(ftable.setSelectedRow, ftable, drawn.index)
  end
end

-- One row through the menu's own row function, an edit box row by edit_row (its fallback row if that fails).
local function draw_row(stock_row, ftable, row, ...)
  if not row.edit then
    return pcall(stock_row, ftable, row, ...)
  end
  local ok, why = pcall(edit_row, ftable, row, ...)
  if ok then
    return true
  end
  if not lobby.edit_refused then
    lobby.edit_refused = true
    note('EDIT_UNAVAILABLE ' .. tostring(why))
  end
  return pcall(stock_row, ftable, row.fallback, ...)
end

-- The page's rows in place of the stock page's; a row that fails is left out (one row in the log).
function draw_rows(stock_row, ftable, ...)
  local ok, rows = pcall(page_rows)
  if not ok then
    note('DRAW_ERROR rows ' .. tostring(rows))
    rows = line_rows()
  end
  for _, row in ipairs(rows) do
    local drawn, why = draw_row(stock_row, ftable, row, ...)
    if not drawn then
      note('DRAW_ERROR ' .. tostring(row.id) .. ' ' .. tostring(why))
    end
  end
end
end

-- The page as X4 draws its own menus (docs/MULTIPLAYER-PAGE.md, "The views, phase by phase") --------------------------
-- X4 draws the frame, the title row with its back arrow and the 5-column table (the head, X4's menu.optionTable) through
-- the stock "multiplayer" page; the views add the status line and their rows to the head, and the start and choosing
-- views add tables of their own to X4's frame beside and below it (the games, the forms, the chosen start). Every action
-- is one of the requests the rows above send (NETPLAY.md). Without what they need (another options menu), or once a view
-- failed, the page draws the rows above through the menu's row function instead (draw_rows).
local native = {}
lobby.native = native

native.start_module = start_module

local function action_error(id)
  return function(why)
    note('ACTION_ERROR ' .. id .. ' ' .. tostring(why))
  end
end

-- The state's lines as the mouse-over of the status line (they are not drawn: NETPLAY.md's lines stay for older pages).
local function lines_tip()
  local lines = type(lobby.state.lines) == 'table' and lobby.state.lines or {}
  local out = {}
  for _, text in ipairs(lines) do
    if tostring(text) ~= '' then
      out[#out + 1] = tostring(text)
    end
  end
  return table.concat(out, '\n')
end

-- The answer beside Allow, in the place of the line that offers it (a host's report, 28 Dec 2026: the button gave none; the
-- launcher's lines are drawn by no page of today): asked at the press, then what the launcher's line says.
lobby.FIREWALL_SAYS = {asked = 'Windows asks for your permission now.', done = 'Allowed, from the next game you host on.',
  refused = 'Refused by Windows: nothing was changed.'}

function lobby.firewall_ask()
  lobby.firewall_said, lobby.firewall_stamp = 'asked', lobby.state.stamp
  request('FIREWALL')
end

function lobby.firewall_text(offer)
  return function()
    return lobby.FIREWALL_SAYS[lobby.firewall_said] or offer
  end
end

function lobby.firewall_hears(state)
  if state.phase == 'idle' then
    lobby.firewall_said = nil
  end
  if not lobby.firewall_said or state.stamp == lobby.firewall_stamp or type(state.lines) ~= 'table' then
    return
  end
  for _, line in ipairs(state.lines) do
    if tostring(line):find('^Windows Firewall was not changed') then
      lobby.firewall_said = 'refused'
    elseif tostring(line):find('^Windows Firewall: once allowed') then
      lobby.firewall_said = 'done'
    end
  end
end

-- Text that ends in dots that move (something is under way).
local function moving(text)
  return function()
    return text .. string.rep('.', 1 + math.floor(now() * 2) % 3)
  end
end

local function count(n, one, many)
  return n .. ' ' .. (n == 1 and one or many)
end

-- A row of X4's head table with row data {id = ...}: selected again when X4's refresh kept it (menu.preselectOption),
-- as X4's own option rows are, so the keyboard's place survives a new state.
local function head_row(head, rowdata, properties)
  local row = head:addRow(rowdata, properties or {})
  local options = lobby.options
  if type(rowdata) == 'table' and options and options.preselectOption ~= nil and options.preselectOption == rowdata.id then
    pcall(head.setSelectedRow, head, row.index)
  end
  return row
end

-- The status line under X4's title: a short plain text (a function too), the launcher's lines as its mouse-over, and
-- Single-player at its right in an X4 that Steam's Play started through X4 Online (lobby.single).
local SINGLE_TIP = 'X4 starts again as Steam starts it, with your own profile, saves and settings'
local function status_row(head, text, color_name)
  local single = lobby_config.single and (free() or phase() == 'starting' or phase() == 'nohelper')
  local row = head_row(head, single and {id = 'x4lan_lobby_status'} or false, {fixed = true})
  UI.text(row, 2, single and 2 or 4, text, 'status', color_name and {color = color_name} or nil, lines_tip())
  if single then
    UI.button(row, 4, 2, 'Single-player', function()
      if free() then
        request('SINGLEPLAYER')
      end
    end, free(), SINGLE_TIP, action_error('x4lan_lobby_single'))
  end
  return row
end

local body_y, body_table, widen = UI.body_y, UI.body_table, UI.widen

-- An edit box in a cell, as edit_row's: typing holds a redraw back, Enter confirms (a click elsewhere does not).
function native.edit(cell, id, spec)
  local box = cell:createEditBox({height = spec.big and native.BIG or UI.ROW, description = spec.name, defaultText = spec.hint,
    maxChars = spec.max, active = free()})
  box:setText(tostring(spec.get() or ''), spec.big and {fontsize = 18, x = 10, font = UI.FONT_CODE} or EDIT_TEXT_PROPERTIES)
  if spec.tip then
    cell.properties.mouseOverText = spec.tip
  end
  cell.handlers.onEditBoxActivated = function()
    lobby.editing = true
    lobby.typed_at = now()
  end
  cell.handlers.onTextChanged = function(_, text)
    lobby.typed_at = now()
    if type(text) == 'string' then
      spec.set(text)
    end
  end
  cell.handlers.onEditBoxDeactivated = function(_, text, _, confirmed, by_click)
    lobby.editing = false
    if type(text) == 'string' then
      spec.set(text)
    end
    if confirmed and not by_click and spec.confirm then
      local ok, why = pcall(spec.confirm)
      if not ok then
        note('ACTION_ERROR ' .. id .. ' ' .. tostring(why))
      end
    end
  end
end


-- A server's reason code (a bare word such as not_found) as a sentence, where one is known.
local REASONS = {
  not_found = 'No game has this code. Check it with the host, or ask for a new one.',
  full = 'The game is full.',
  started = 'The game has started and takes no more players.',
  closed = 'The host closed the game.',
}

local function plain(text)
  text = tostring(text or '')
  text = text:gsub('[Tt]he master server', function(match)
    return match:sub(1, 1) .. 'he lobby server'
  end)
  return REASONS[text] or text
end
native.plain = plain

-- The start view ------------------------------------------------------------------------------------------------------
-- idle, browsing, starting: the games on the left (X4's list style: columns, groups, Join per row), joining by code,
-- hosting and Steam on the right.

local OTHER_RELEASE_TIP = 'Made with another release of ' .. UI.NAME .. ': both players need the same release.'

-- What a listed game shows: its key and request, its columns, and why it cannot be joined (the rows' rules above).
local function game_facts(game, kind, index)
  local facts = {}
  local name = field(game.name, MAX_NAME_BYTES)
  facts.name = name ~= '' and name or DEFAULT_GAME_NAME
  local players, max = tonumber(game.players), tonumber(game.max)
  local running = game.state == 'started' or game.state == 'running'
  local free_slots = tonumber(game.open)
  -- who is here and the slots left, not a fixed count (11 Dec, flexible player count): before the start every slot
  -- nobody holds, once it runs the free drop-in slots (game.open); the host's cap (max) is in the tip
  local left = (players and max) and math.max(0, max - players) or nil
  if running then   -- lobby joins only (0.27.0): a running game has no slots left to join
    left = drop_in_on() and free_slots or nil
  end
  facts.players = players and (whole(players) .. ' here') or ''
  if running then
    facts.players = facts.players .. ' · running'
  end
  if players and left then
    facts.players = facts.players .. ' · ' .. whole(left) .. ' left'
  end
  -- a running game and its waiting room are one line of the list: Join leads into the room
  local runs = type(game.runs) == 'table' and game.runs or nil
  local playing, waits = runs and tonumber(runs.playing), runs and tonumber(runs.waiting)
  if playing and waits then
    facts.players = whole(playing) .. ' playing' .. (waits > 0 and ' · ' .. whole(waits) .. ' waiting' or '')
      .. (left and ' · ' .. whole(left) .. ' left' or '')
  end
  facts.cap = max and ('Up to ' .. count(whole(max), 'player', 'players') .. (players and (': ' .. whole(players) .. ' here'
    .. (left and (', ' .. count(whole(left), 'slot', 'slots') .. ' left') or '')) or '') .. '.') or nil
  facts.start = game_start_name(game.start) or ''
  facts.ping = tonumber(game.ping_ms)
  if kind == 'lan' then
    facts.key = tonumber(game.index) or index
    facts.request = 'JOINLAN|' .. facts.key
  else
    facts.key = field(game.id, 64)
    facts.request = facts.key ~= '' and ('JOINGAME|' .. facts.key) or nil
  end
  if game.compatible == false then
    facts.why, facts.tip, facts.warn = 'Other version', OTHER_RELEASE_TIP, true
  elseif running and not drop_in_on() then   -- lobby joins only (0.27.0): the launcher's STARTED_LINE
    facts.why, facts.tip = 'Started', lobby.STARTED_LINE
  elseif running and free_slots ~= nil and free_slots < 1 then
    facts.why, facts.tip = 'No free slot', 'This game runs. A friend who comes now waits in its waiting room, which has the game\'s code; '
      .. 'a public game\'s room stands in this list, too.'
  elseif not running and players and max and players >= max then
    facts.why, facts.tip = 'Full', 'Every player of this game is here.'
  elseif not facts.request then
    facts.why, facts.tip = '-', 'This game cannot be joined from here.'
  elseif playing and waits then
    facts.tip = 'This game runs. You wait in its waiting room first, and come in when the game is saved and loaded again for everybody. '
      .. (facts.cap or '')
  elseif running and free_slots and free_slots > 0 then
    facts.tip = 'A running game: you join it in one of its ' .. count(whole(free_slots), 'free drop-in slot', 'free drop-in slots') .. '.'
  end
  if not facts.tip then
    facts.tip = facts.cap
  end
  return facts
end
native.game_facts = game_facts

local VISIBILITY_CHOICES = {
  {id = 'private', text = 'Private', icon = '', displayremoveoption = false},
  {id = 'public', text = 'Public', icon = '', displayremoveoption = false},
}
local VISIBILITY_TIP = 'Private: only players with the code can join. Public: listed here for everyone.'

-- The form's player counts in plain words.
local function counts_text()
  local open = form.open
  local total = form.players + open
  if not drop_in_on() then
    return count(form.players, 'player', 'players') .. ' load the game together. ' .. DROP_IN_OFF .. '.'
  end
  local alone = lobby.friend_alone()
  if open == 0 then
    return 'Up to ' .. form.players .. ' players: start anytime' .. (alone and ', unfilled slots stay open for hot-joining.'
      or '. For a friend who comes later the game is saved and loaded again for everybody.')
  end
  return 'Up to ' .. total .. ' players: ' .. (form.players == 1 and 'you start alone' or (form.players .. ' load together'))
    .. ', ' .. (alone and count(open, 'more joins', 'more join') .. ' while the game runs.'
      or open .. ' more can come later. The game is then saved and loaded again for everybody.')
end
native.counts_text = counts_text

local function start_choices()
  local choices_list = {}
  for _, entry in ipairs(host_starts()) do
    choices_list[#choices_list + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false,
      mouseovertext = lobby.start_tip(entry)}
  end
  local current = chosen_start()
  return choices_list, current and current.id or nil
end

local function join_start_choices()
  local choices = {{id = '', text = "Default (host's start)", icon = '', displayremoveoption = false}}
  for _, entry in ipairs(host_starts()) do
    if not entry.refused then
      choices[#choices + 1] = {id = entry.id, text = start_name(entry), icon = '', displayremoveoption = false}
    end
  end
  return choices
end
lobby.join_start_choices = join_start_choices

-- The Host form's mods in the page's own table (lobby.mod_rows' rows, as X4 draws its menus): a row per mod On (or per
-- match of the open list, with Find a mod above it), then Add a mod ... or Done.
function lobby.native_mod_rows(form_table)
  local list = lobby.mods_list()
  if #list == 0 then
    return
  end
  local shown, more = lobby.mods_shown()
  local row
  if form.mods_open then
    row = form_table:addRow({id = 'x4lan_lobby_modfilter'}, {})
    UI.text(row, 1, 1, 'Find a mod', free() and 'label' or 'inactive')
    native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_modfilter', {name = 'Find a mod', hint = 'All ' .. #list .. ' mods',
      max = lobby.MOD_FILTER_BYTES, get = function() return form.mods_filter or '' end,
      set = function(text) form.mods_filter = text end, confirm = function() lobby.redraw_next = true end,
      tip = 'A part of a mod\'s name; Enter'})
  end
  for _, entry in ipairs(shown) do
    local on = entry.on == true
    local id = lobby.mod_row_id(entry.folder)
    row = form_table:addRow({id = id}, {})
    UI.text(row, 1, 2, 'Mod: ' .. lobby.mod_label(entry), free() and 'label' or 'inactive', nil, lobby.MOD_TIP)
    UI.button(row, 3, 2, on and 'On (click to turn off)' or 'Off (click to turn on)', function()
      if free() then
        lobby.mods_send(entry.folder, not on)
      end
    end, free(), lobby.MOD_TIP, action_error(id), on and 'text_positive' or nil)
    if entry.known then
      row = form_table:addRow(false, {})
      UI.text(row, 1, 4, entry.known, 'info')
    end
  end
  for _, line in ipairs(lobby.mods_note()) do
    row = form_table:addRow(false, {})
    UI.text(row, 1, 4, line, 'info')
  end
  if form.mods_open and (lobby.mods_more_text(more) or #shown == 0) then
    row = form_table:addRow(false, {})
    UI.text(row, 1, 4, lobby.mods_more_text(more) or 'No mod has this in its name.', 'info')
  end
  row = form_table:addRow({id = form.mods_open and 'x4lan_lobby_modsdone' or 'x4lan_lobby_modsadd'}, {})
  if form.mods_open then
    UI.button(row, 4, 1, 'Done', function() lobby.mods_open(false) end, free(), 'Close the list of mods',
      action_error('x4lan_lobby_modsdone'))
  else
    UI.text(row, 1, 2, #shown == 0 and 'No mods' or '', 'inactive')
    UI.button(row, 4, 1, 'Add a mod ...', function() lobby.mods_open(true) end, free(), lobby.MODS_ADD_TIP,
      action_error('x4lan_lobby_modsadd'))
  end
end

-- The same for the save chosen under Continue a game (SAVES.MODS.rows' rows).
function lobby.saves.MODS.native_rows(form_table, game)
  local M = lobby.saves.MODS
  local list, given = M.list(game)
  if not list then
    return
  end
  local row
  local function line(text)
    local clean = type(text) == 'string' and field(text, lobby.KNOWN_BYTES) or ''
    if clean ~= '' then
      row = form_table:addRow(false, {})
      UI.text(row, 1, 4, clean, 'info')
    end
  end
  line(given.own_line)
  if #list == 0 then
    return
  end
  local open = form.save_mods_open == true
  local shown, more = lobby.mods_shown(list, open, form.save_mods_filter)
  if open then
    row = form_table:addRow({id = 'x4lan_lobby_savemod_filter'}, {})
    UI.text(row, 1, 1, 'Find a mod', free() and 'label' or 'inactive')
    native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_savemod_filter', {name = 'Find a mod', hint = 'All ' .. #list .. ' other mods',
      max = lobby.MOD_FILTER_BYTES, get = function() return form.save_mods_filter or '' end,
      set = function(text) form.save_mods_filter = text end, confirm = function() lobby.redraw_next = true end,
      tip = 'A part of a mod\'s name; Enter'})
  end
  for _, entry in ipairs(shown) do
    local id = 'x4lan_lobby_savemod_at_' .. entry.folder:gsub('[^%w_]', '_')
    row = form_table:addRow({id = id}, {})
    UI.text(row, 1, 2, 'Mod: ' .. lobby.mod_label(entry), free() and 'label' or 'inactive', nil, M.TIP)
    UI.press_pick(UI.button(row, 3, 2, entry.on and 'On (click to turn off)' or 'Off (click to turn on)', function()
      if free() then
        M.send(given.save, entry.folder, not entry.on)
      end
    end, free(), M.TIP, action_error(id), entry.on and 'text_positive' or nil), 'savemod', entry.folder)
    line(entry.known)
  end
  for i, text in ipairs(type(given.note) == 'table' and given.note or {}) do
    if i <= 4 then
      line(text)
    end
  end
  line(given.new_line)
  if open then
    line(lobby.mods_more_text(more) or #shown == 0 and 'No mod has this in its name.' or '')
  end
  row = form_table:addRow({id = 'x4lan_lobby_savemod_open'}, {})
  UI.press_pick(UI.button(row, 3, 2, open and 'Done' or 'Add a mod to this save ...', function() M.open(not open) end, free(),
    open and 'Close the list of mods' or M.ADD_TIP, action_error('x4lan_lobby_savemod_open')), 'savemods', open and 'done' or 'open')
end

-- The DLC packs' rows (lobby.dlcs_list), directly under the mods'.
function lobby.native_dlc_rows(form_table)
  if #lobby.dlcs_list() == 0 then
    return
  end
  local shown, off = lobby.dlcs_shown()
  local row
  for _, entry in ipairs(shown) do
    local id = 'x4lan_lobby_dlc_' .. entry.id
    row = form_table:addRow({id = id}, {})
    UI.text(row, 1, 2, 'DLC pack: ' .. entry.label, free() and 'label' or 'inactive', nil, lobby.DLC_TIP)
    if entry.why then
      UI.text(row, 3, 2, lobby.dlc_text(entry), 'info')
    else
      local cell = UI.button(row, 3, 2, lobby.dlc_text(entry), function()
        if free() then
          lobby.dlc_send(entry.id, not entry.on)
        end
      end, free(), lobby.DLC_TIP, action_error(id), entry.on and 'text_positive' or nil)
      UI.press_pick(cell, 'dlc', entry.id)
    end
  end
  row = form_table:addRow({id = form.dlcs_open and 'x4lan_lobby_dlcsdone' or 'x4lan_lobby_dlcschange'}, {})
  if form.dlcs_open then
    UI.button(row, 4, 1, 'Done', function() lobby.dlcs_open(false) end, free(), 'Close the list of DLC packs',
      action_error('x4lan_lobby_dlcsdone'))
  else
    UI.text(row, 1, 2, off == 0 and 'DLC packs: all on' or 'DLC packs', free() and 'label' or 'inactive', nil, lobby.DLCS_TIP)
    UI.press_pick(UI.button(row, 4, 1, 'Change ...', function() lobby.dlcs_open(true) end, free(), lobby.DLCS_TIP,
      action_error('x4lan_lobby_dlcschange')), 'dlcs', 'open')
  end
end

-- Map in the browser (mapchoice.py): state.webmap = {on, fixed, window}; fixed: set on this PC, which decides instead;
-- window: this PC has the loading window. This player's alone, off until turned on. No state: an older launcher, no row.
lobby.MAP_TIP = {'On: from the next start or load of a game on you can open a map of it in this PC\'s browser: ',
  ' It also shows stations and ships you have not found yet. It is for you alone: no other PC can open it, and the other '
  .. 'players need not turn it on. Off (the default): no map.'}
lobby.MAP_WHERE = {window = 'press \'Open map\' in the loading window.', log = 'its address stands in the launcher\'s log.'}
function lobby.map_view()   -- nil, or whether it is on, its tip, the request of a click (nil: the page may not change it)
  local view = type(lobby.state.webmap) == 'table' and lobby.state.webmap or nil
  if not view then
    return nil
  end
  local fixed = type(view.fixed) == 'string' and view.fixed or ''
  local where = lobby.MAP_WHERE[view.window == true and 'window' or 'log']
  return view.on == true, lobby.MAP_TIP[1] .. where .. lobby.MAP_TIP[2] .. (fixed ~= '' and (' Set on this PC by ' .. fixed .. '.') or ''),
    fixed == '' and ('WEBMAP|' .. (view.on == true and '0' or '1')) or nil
end
function lobby.map_rows(rows)
  local on, tip, asked = lobby.map_view()
  if on ~= nil then
    rows[#rows + 1] = button('x4lan_lobby_webmap', 'Map in the browser', on and 'On' or 'Off', function() request(asked) end,
      asked ~= nil, tip)
  end
end

-- The screens' groups of rows: tables of four columns (the name, then what is chosen), each with its title and a line under it.
function native.group(form_table, title, right, right_span)
  if form_table.titled then
    form_table:addEmptyRow(UI.SECTION / 2)
  end
  form_table.titled = true
  UI.section(form_table, 4, title, right, 1, right_span)
  UI.line(form_table, 4, 1)
end

native.COLOR_TIP = 'Your ship, your marks on the map and your lines in the chat, for every player, from the next game on. Automatic: by your place in '
  .. 'the game. Somebody has it already: the chat says which one you have instead. /color in the chat changes it in a running game'
native.NAMETAGS_TIP = 'The other players\' names over their ships and beside them on foot, on this PC, from the next game on. /nametags in the chat '
  .. 'changes it in a running game'
native.COLOR_CHOICES = {{id = 'automatic', text = 'Automatic', icon = '', displayremoveoption = false}}
for name in ('lime violet rose mint lavender teal blue raspberry bronze steel sand orchid'):gmatch('%a+') do   -- K.PLAYER_PALETTE's
  table.insert(native.COLOR_CHOICES, {id = name, text = name:sub(1, 1):upper() .. name:sub(2), icon = '', displayremoveoption = false})
end

-- Settings of this PC: the name the others see (NAME|<text>), the chat's keys (CHATKEY|<text>), the map in the browser.
function native.you_rows(form_table)
  local state, row = lobby.state, nil
  local view = type(state.player_name) == 'table' and state.player_name or nil
  if view then   -- names-1: the name the others see, from Steam or the player's own (NAME|<text>)
    local shown = type(view.name) == 'string' and field(view.name, MAX_NAME_BYTES) or ''
    local from = type(view.from) == 'string' and field(view.from, 80) or ''
    native.group(form_table, 'You')
    row = form_table:addRow({id = 'x4lan_lobby_playername'}, {})
    UI.text(row, 1, 1, 'Your name', free() and 'label' or 'inactive', nil, from ~= '' and ('Your name: ' .. from) or nil)
    native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_playername', {name = 'Your name', hint = 'Your name', max = PLAYER_NAME_CHARS,
      get = function() if form.player_name == nil then return shown end return form.player_name end,
      set = function(text) form.player_name = text end,
      confirm = function()
        local text = player_name_text(form.player_name or shown)
        form.player_name = nil
        request('NAME|' .. text)
      end,
      tip = 'What the other players see: in the lobby, the chat and the saved games (' .. (from ~= '' and from or 'no name')
        .. '). Enter keeps a new one; empty and Enter: '
        .. (lobby.state.shop == 'gog' and 'no name of your own any more' or 'your Steam name again')})
    local keys = type(state.chat_keys) == 'table' and state.chat_keys or nil
    if keys then   -- the keys that open the chat (CHATKEY|<text>, chatkeys.py)
      local kshown = chat_keys_shown(keys.keys)
      local kfrom = type(keys.from) == 'string' and field(keys.from, 80) or ''
      row = form_table:addRow({id = 'x4lan_lobby_chatkey'}, {})
      UI.text(row, 1, 1, 'Chat key', free() and 'label' or 'inactive', nil, kfrom ~= '' and ('Chat key: ' .. kfrom) or nil)
      native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_chatkey', {name = 'Chat key', hint = 'Chat key', max = 60,
        get = function() if form.chat_keys == nil then return kshown end return form.chat_keys end,
        set = function(text) form.chat_keys = text end,
        confirm = function()
          local text = chat_key_text(form.chat_keys or kshown)
          form.chat_keys = nil
          request('CHATKEY|' .. text)
        end,
        tip = CHAT_KEY_TIP .. (kfrom ~= '' and (' (' .. kfrom .. ')') or '')})
    end
    local look = type(state.look) == 'table' and state.look or nil
    if look then   -- how this player shows to the others and sees them (chatlook.py: COLOR|<name or empty>, NAMETAGS|<0/1>)
      row = form_table:addRow({id = 'x4lan_lobby_color'}, {})
      UI.text(row, 1, 1, 'Your colour', free() and 'label' or 'inactive', nil, native.COLOR_TIP)
      UI.dropdown(row, 2, 3, native.COLOR_CHOICES, type(look.color) == 'string' and look.color ~= '' and look.color or 'automatic', function(id)
        request('COLOR|' .. (id == 'automatic' and '' or id))
      end, free(), native.COLOR_TIP)
      row = form_table:addRow({id = 'x4lan_lobby_nametags'}, {})
      UI.text(row, 1, 1, 'Names over ships', free() and 'label' or 'inactive', nil, native.NAMETAGS_TIP)
      UI.button(row, 2, 3, look.nametags and 'On' or 'Off', function() request('NAMETAGS|' .. (look.nametags and '0' or '1')) end, free(),
        native.NAMETAGS_TIP, nil, look.nametags and 'text_positive' or nil)
    end
    local map_on, map_tip, map_asked = lobby.map_view()
    if map_on ~= nil then   -- this player's map of the running game (WEBMAP|0/1, mapchoice.py)
      row = form_table:addRow({id = 'x4lan_lobby_webmap'}, {})
      UI.text(row, 1, 1, 'Map in the browser', free() and 'label' or 'inactive', nil, map_tip)
      UI.button(row, 2, 3, map_on and 'On' or 'Off', function() request(map_asked) end, free() and map_asked ~= nil, map_tip,
        nil, map_on and 'text_positive' or nil)
    end
  end
end

-- The Host menu, a new game: its name and its start, with X4's picture of it and what it means for the players.
function native.autosave_row(form_table, game)
  local id = lobby.autosave_of(game)
  if not id then
    return
  end
  local row = form_table:addRow({id = 'x4lan_lobby_autosave'}, {})
  UI.text(row, 1, 1, 'Autosave', free() and 'label' or 'inactive', nil, lobby.AUTOSAVE_TIP)
  UI.dropdown(row, 2, 3, UI.AUTOSAVE_CHOICES, id, function(choice) lobby.choose_autosave(game, choice) end, free(),
    lobby.AUTOSAVE_TIP, 'autosave')
end

function native.start_rows(form_table, width)
  local cols, row = 4, nil
  native.group(form_table, 'The game')
  row = form_table:addRow({id = 'x4lan_lobby_name'}, {})
  UI.text(row, 1, 1, 'Game name', free() and 'label' or 'inactive')
  native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_name', {name = 'Game name', hint = DEFAULT_GAME_NAME, max = MAX_NAME_BYTES,
    get = function() return form.name end, set = function(text) form.name = text end,
    tip = 'Shown in the list of games; empty: "' .. DEFAULT_GAME_NAME .. '"'})
  local starts_list, current = start_choices()
  if #starts_list > 0 then
    row = form_table:addRow({id = 'x4lan_lobby_start'}, {})
    UI.text(row, 1, 1, 'Start', free() and 'label' or 'inactive')
    UI.dropdown(row, 2, 3, starts_list, current, function(id)
      for _, entry in ipairs(host_starts()) do
        if entry.id == id then
          local was = chosen_start() or {}
          if (entry.galaxy == true) ~= (was.galaxy == true) or entry.universe ~= was.universe
            or lobby.is_custom_editor_start(id) ~= lobby.is_custom_editor_start(was.id) then
            lobby.redraw_next = true   -- the Other players row or custom-start warning comes or goes
          end
          form.start = id
        end
      end
    end, free(), 'The start every player of the game starts in')
    native.autosave_row(form_table)
    if lobby.others_row_shown() then
      local others_list, others_current = lobby.others_choices()
      row = form_table:addRow({id = 'x4lan_lobby_others'}, {})
      UI.text(row, 1, 1, 'Other players', free() and 'label' or 'inactive', nil, lobby.OTHERS_TIP)
      UI.dropdown(row, 2, 3, others_list, others_current, lobby.choose_others, free(), lobby.OTHERS_TIP)
      for k = 2, math.min(tonumber(form.players) or 0, MAX_PLAYERS) do   -- one start per player slot
        local slot_list, slot_current = lobby.slot_choices(k)
        row = form_table:addRow({id = 'x4lan_lobby_slot' .. k}, {})
        UI.text(row, 1, 1, 'Player ' .. k, free() and 'label' or 'inactive', nil, lobby.SLOT_TIP)
        UI.dropdown(row, 2, 3, slot_list, slot_current, function(choice) lobby.choose_slot(k, choice) end, free(), lobby.SLOT_TIP)
      end
    end
    local chosen = function()
      local entry = chosen_start()
      return entry, entry and start_module(entry.id)
    end
    local _, module = chosen()
    if module then   -- X4's picture of the start and what it means for the players, following the dropdown
      row = form_table:addRow(false, {})
      local image_width = math.floor(width * 0.5) - Helper.borderSize
      UI.cell(row, 1, 2):createIcon(function()
        local _, shown = chosen()
        return shown and shown.image or 'gamestart_default'
      end, {width = image_width, height = math.floor(image_width * 9 / 16), scaling = false})
      UI.text(row, 3, 2, function()
        local entry = chosen()
        return entry and (lobby.start_tip(entry) .. '.') or ''
      end, 'info')
    end
    local sel_start = chosen_start()
    if lobby.my_cards() and lobby.my_cards().cards ~= false
      and lobby.is_custom_editor_start(sel_start and sel_start.id or form.start) and lobby.card_rule() == 'off' then
      row = form_table:addRow({id = 'x4lan_lobby_start_cardwarn'}, {interactive = false})
      UI.text(row, 1, cols, lobby.CARD_BLANK_START_WARNING, 'warning')
    end
  else
    native.autosave_row(form_table)
  end
end

function native.rule_rows(form_table)
  local row
  native.group(form_table, 'Companies and rules')
  row = form_table:addRow({id = 'x4lan_lobby_company'}, {})
  UI.text(row, 1, 1, 'Company', free() and 'label' or 'inactive', nil, COMPANY_TIP)
  UI.dropdown(row, 2, 3, COMPANY_CHOICES, form.company, function(id)
    if id == 'shared' or id == 'own' then
      form.company = id
      redraw()   -- the Relations row is open with own companies only
    end
  end, free(), COMPANY_TIP)
  row = form_table:addRow({id = 'x4lan_lobby_relations'}, {})
  UI.text(row, 1, 1, 'Relations', (free() and form.company == 'own') and 'label' or 'inactive', nil, lobby.RELATION_TIP)
  UI.dropdown(row, 2, 3, lobby.RELATION_CHOICES, form.relations, function(id)
    if lobby.RELATION_IDS[id] then
      form.relations = id
    end
  end, free() and form.company == 'own', lobby.RELATION_TIP)
  row = form_table:addRow({id = 'x4lan_lobby_seta'}, {})
  UI.text(row, 1, 1, 'SETA', free() and 'label' or 'inactive', nil, lobby.SETA_TIP)
  UI.dropdown(row, 2, 3, lobby.SETA_CHOICES, form.seta, function(id)
    if lobby.SETA_RULE_IDS[id] then
      form.seta = id
    end
  end, free(), lobby.SETA_TIP)
end

-- Who may join: for a new game with its number of players, for a saved one without (its save has them).
function native.who_rows(form_table, saved)
  local row
  native.group(form_table, 'Who may join')
  row = form_table:addRow({id = 'x4lan_lobby_public'}, {})
  UI.text(row, 1, 1, 'Visibility', free() and 'label' or 'inactive', nil, VISIBILITY_TIP)
  UI.dropdown(row, 2, 3, VISIBILITY_CHOICES, form.public and 'public' or 'private', function(id)
    form.public = id == 'public'
  end, free(), VISIBILITY_TIP)
  if saved then
    return
  end
  row = form_table:addRow({id = 'x4lan_lobby_players'}, {})
  local players_tip = drop_in_on() and 'Maximum players (up to 8). Start anytime' .. (lobby.friend_alone()
      and ', unfilled slots stay open for mid-game hot-joining.' or '; a friend can come later, too.')
    or 'How many players load the game together, you included'
  UI.text(row, 1, 1, 'Players', free() and 'label' or 'inactive', nil, players_tip)
  UI.dropdown(row, 2, 3, player_choices(), tostring(form.players), function(id)
    local value = tonumber(id)
    if value and value >= 1 and value <= MAX_PLAYERS then
      form.players = math.floor(value)
      fit_counts('players')
      lobby.redraw_next = true   -- the drop-in slots may have changed with it
    end
  end, free(), players_tip)
  if not drop_in_on() then   -- no drop-in joins in this version: nothing of them is shown
    return
  end
  row = form_table:addRow({id = 'x4lan_lobby_dropin'}, {})
  UI.text(row, 1, 1, 'Drop-in slots', free() and 'label' or 'inactive', nil, lobby.later_tip())
  UI.dropdown(row, 2, 3, DROP_IN_CHOICES, tostring(form.open or 0), function(id)
    local value = tonumber(id)
    if value and value >= 0 and value <= MAX_DROP_IN then
      form.open = math.floor(value)
      fit_counts('open')
      lobby.redraw_next = true
    end
  end, free(), lobby.later_tip())
  row = form_table:addRow(false, {})
  UI.text(row, 1, 4, counts_text, 'info')
end

-- What few hosts need, folded: own starts, direct connections (they go with HOST only), dynamic sectors, how a friend comes
-- in later; for a saved game also its new name and who the host plays (both in CONTINUE).
function native.more_rows(form_table, sel_game)
  local cols, row = 4, nil
  local open = form.more_open == true
  if form_table.titled then
    form_table:addEmptyRow(UI.SECTION / 2)
  end
  row = form_table:addRow({id = 'x4lan_lobby_more'}, {})
  UI.text(row, 1, 3, 'More settings', free() and 'strong' or 'inactive', nil, native.MORE_TIP)
  UI.button(row, 4, 1, open and 'Hide' or 'Show', function()
    form.more_open = not open
    lobby.redraw_next = true
  end, free(), native.MORE_TIP)
  UI.line(form_table, cols, 1)
  if not open then
    local cards = not sel_game and lobby.my_cards()
    local warn = cards and cards.cards ~= false and lobby.card_mismatch_warning()
    if warn and warn ~= lobby.CARD_BLANK_START_WARNING then   -- that one stands at the start itself
      row = form_table:addRow(false, {})
      UI.text(row, 1, cols, warn, 'warning')
    end
    return
  end
  if sel_game then
    local SAVES = lobby.saves
    local save = SAVES.chosen(sel_game)
    if (tonumber(save.players) or 0) > 1 then
      row = form_table:addRow({id = 'x4lan_lobby_continue_slot'}, {})
      UI.text(row, 1, 1, 'Play as', free() and 'label' or 'inactive', nil,
        'Which player of this save you play: your own by default; another one plays that player\'s ship, missions and story')
      UI.dropdown(row, 2, cols - 1, SAVES.slot_choices(save),
        SAVES.play_as(sel_game) or tostring(tonumber(save.slot) or 1), function(id)
          local slot = tonumber(id)
          if slot and slot >= 1 and slot <= MAX_PLAYERS then
            local own = tonumber(SAVES.chosen(sel_game).slot)
            SAVES.picked[tostring(sel_game.id)] = (slot ~= own) and tostring(math.floor(slot)) or nil
            lobby.redraw_next = true
          end
        end, free())
    end
    row = form_table:addRow({id = 'x4lan_lobby_name'}, {})
    UI.text(row, 1, 1, 'Game name', free() and 'label' or 'inactive')
    native.edit(UI.cell(row, 2, 3), 'x4lan_lobby_name', {name = 'Game name', hint = DEFAULT_GAME_NAME, max = MAX_NAME_BYTES,
      get = function() return form.name end, set = function(text) form.name = text end,
      tip = 'Shown in the list of games; empty: "' .. DEFAULT_GAME_NAME .. '"'})
  else
    if lobby.my_cards() and lobby.my_cards().cards ~= false then   -- the players' own custom starts: this PC's rules
      local rule = lobby.card_rule()
      row = form_table:addRow({id = 'x4lan_lobby_cardrules'}, {})
      UI.text(row, 1, 1, 'Own starts', free() and 'label' or 'inactive', nil, lobby.CARD_RULE_TIP)
      UI.dropdown(row, 2, rule == 'off' and 3 or 1, lobby.CARD_RULE_CHOICES, rule, function(id)
        if lobby.CARD_RULE_IDS[id] then
          request(lobby.card_rules_request(id, select(2, lobby.card_rule())))
        end
      end, free(), lobby.CARD_RULE_TIP, 'rule')
      if rule ~= 'off' then
        local budgets, budget = lobby.card_budget_choices()
        UI.dropdown(row, 3, 2, budgets, budget, function(id)
          request(lobby.card_rules_request((lobby.card_rule()), id))
        end, free(), 'What an own start may be worth at most', 'budget')
        local hchoices, hcurrent = lobby.my_card_choices(true)
        row = form_table:addRow({id = 'x4lan_lobby_hostcard'}, {})
        UI.text(row, 1, 1, "Host's custom start", free() and 'label' or 'inactive', nil, lobby.MY_CARD_TIP)
        UI.dropdown(row, 2, 3, hchoices, hcurrent, function(id)
          local text = lobby.choose_card(hchoices, id)
          if text then request(text) end
        end, free(), lobby.MY_CARD_TIP, 'card')
        if not lobby.has_saved_custom_starts() then
          row = form_table:addRow({id = 'x4lan_lobby_hostcard_hint'}, {interactive = false})
          UI.text(row, 1, cols, lobby.NO_CARDS_HINT, 'info')
        end
        row = form_table:addRow({id = 'x4lan_lobby_cardrelations'}, {})
        UI.text(row, 1, 1, 'Own start relations', (free() and form.company == 'own') and 'label' or 'inactive',
          nil, lobby.CARD_RELATION_TIP)
        UI.dropdown(row, 2, 3, lobby.CARD_RELATION_CHOICES, select(3, lobby.card_rule()), function(id)
          local r = lobby.card_relations_request(id)
          if r then request(r) end
        end, free() and form.company == 'own', lobby.CARD_RELATION_TIP, 'relations')
      end
      local warn = lobby.card_mismatch_warning()
      local sel_start = chosen_start()
      local shown_at_start = #start_choices() > 0 and rule == 'off' and lobby.is_custom_editor_start(sel_start and sel_start.id or form.start)
      if warn and not (shown_at_start and warn == lobby.CARD_BLANK_START_WARNING) then
        row = form_table:addRow({id = 'x4lan_lobby_cardwarn'}, {interactive = false})
        UI.text(row, 1, cols, warn, 'warning')
      end
    end
    row = form_table:addRow({id = 'x4lan_lobby_p2p'}, {})
    UI.text(row, 1, 1, 'Direct connections', free() and 'label' or 'inactive', nil, lobby.P2P_TIP)
    UI.dropdown(row, 2, 3, lobby.P2P_CHOICES, form.p2p, function(id)
      if lobby.P2P_IDS[id] then
        form.p2p = id
      end
    end, free(), lobby.P2P_TIP)
  end
  local loading, loading_line, loading_open = lobby.loading_view()
  if loading then
    row = form_table:addRow({id = 'x4lan_lobby_loading'}, {})
    UI.text(row, 1, 1, 'Dynamic sectors', (free() and loading_open) and 'label' or 'inactive', nil, lobby.LOADING_TIP)
    UI.dropdown(row, 2, 3, lobby.LOADING_CHOICES, loading, function(id)
      local text = lobby.loading_request(id)
      if text then request(text) end
    end, free() and loading_open, lobby.LOADING_TIP, 'loading')
    row = form_table:addRow({id = 'x4lan_lobby_loading_line'}, {interactive = false})
    UI.text(row, 1, cols, loading_line, 'info')
  end
  local joining, joining_line, joining_open = lobby.joining_view()
  if joining then
    row = form_table:addRow({id = 'x4lan_lobby_joining'}, {})
    UI.text(row, 1, 1, 'Joining', (free() and joining_open) and 'label' or 'inactive', nil, lobby.JOINING_TIP)
    UI.dropdown(row, 2, 3, lobby.JOINING_CHOICES, joining, function(id)
      local text = lobby.joining_request(id)
      if text then request(text) end
    end, free() and joining_open, lobby.JOINING_TIP, 'joining')
    row = form_table:addRow({id = 'x4lan_lobby_joining_line'}, {interactive = false})
    UI.text(row, 1, cols, joining_line, 'info')
  end
end

-- The Host menu, a saved game: the list, one row a game, and beside it the one chosen.
function native.saved_list(form_table, saved)
  local row
  native.group(form_table, 'Your saved games')
  local SAVES = lobby.saves
  local _, sel_index = SAVES.selected(saved)
  for index, game in ipairs(saved) do
    local is_sel = (index == sel_index)
    row = form_table:addRow({id = 'x4lan_lobby_continue_pick' .. index},
      is_sel and {bgColor = UI.color('optionsmenu_cell_background')} or {})
    local title = field(game.name, MAX_NAME_BYTES)
    UI.text(row, 1, 2, title ~= '' and title or DEFAULT_GAME_NAME,
      free() and (is_sel and 'strong' or 'label') or 'inactive')
    UI.text(row, 3, 1, SAVES.when(SAVES.of(game)[1]),
      free() and (is_sel and 'strong' or 'info') or 'inactive', {halign = 'right'}, SAVES.WHEN_TIP)
    UI.button(row, 4, 1, is_sel and 'Selected' or 'Select', function()
      SAVES.select(game)
    end, free() and not is_sel, 'Select this saved game to continue or choose a checkpoint')
  end
end

function native.saved_rows(form_table, sel_game)
  local cols, row = 4, nil
  local SAVES = lobby.saves
  local saves, save = SAVES.of(sel_game), SAVES.chosen(sel_game)
  local title = field(sel_game.name, MAX_NAME_BYTES)
  native.group(form_table, title ~= '' and title or DEFAULT_GAME_NAME)
  if #saves > 1 then
    row = form_table:addRow({id = 'x4lan_lobby_continue_save'}, {})
    UI.text(row, 1, 1, 'Checkpoint', free() and 'label' or 'inactive', nil, SAVES.TIP)
    UI.dropdown(row, 2, cols - 1, SAVES.choices(sel_game), save.id, function(id)
      if SAVES.choose(sel_game, id) then
        lobby.redraw_next = true
      end
    end, free(), SAVES.TIP)
  end
  local ADD = lobby.add
  if ADD.saved(sel_game) > 0 and ADD.saved(sel_game) < MAX_PLAYERS then
    row = form_table:addRow({id = 'x4lan_lobby_continue_players'}, {})
    UI.text(row, 1, 1, 'Players', free() and 'label' or 'inactive', nil, ADD.TIP)
    local choices, current = ADD.choices(sel_game)
    UI.dropdown(row, 2, cols - 1, choices, current, function(id)
      if ADD.choose_players(sel_game, id) then
        lobby.redraw_next = true
      end
    end, free(), ADD.TIP, 'addplayers')
    if ADD.players(sel_game) > ADD.saved(sel_game) then
      row = form_table:addRow({id = 'x4lan_lobby_continue_start'}, {})
      UI.text(row, 1, 1, 'New players start', free() and 'label' or 'inactive', nil, ADD.START_TIP)
      local starts, start = ADD.start_choices(sel_game)
      UI.dropdown(row, 2, cols - 1, starts, start, function(id)
        lobby.redraw_next = ADD.choose_start(sel_game, id)
      end, free(), ADD.START_TIP, 'addstart')
      local slots = ADD.new_slots(sel_game)
      if #slots > 1 then
        for _, k in ipairs(slots) do
          row = form_table:addRow({id = 'x4lan_lobby_continue_start_' .. k}, {})
          UI.text(row, 1, 1, 'Player ' .. k .. ' starts', free() and 'label' or 'inactive', nil, ADD.SLOT_TIP)
          local mine, chosen = ADD.slot_start_choices(sel_game, k)
          UI.dropdown(row, 2, cols - 1, mine, chosen, function(id)
            lobby.redraw_next = ADD.choose_slot_start(sel_game, k, id)
          end, free(), ADD.SLOT_TIP, 'addstart' .. k)
        end
      end
      row = form_table:addRow({id = 'x4lan_lobby_continue_join'}, {})
      UI.text(row, 1, 1, 'New players join', ADD.join_free() and 'label' or 'inactive', nil, ADD.join_tip())
      local joins, join = ADD.join_choices(sel_game)
      UI.dropdown(row, 2, cols - 1, joins, join, function(id)
        if ADD.choose_join(sel_game, id) then
          lobby.redraw_next = true
        end
      end, ADD.join_free(), ADD.join_tip())
      row = form_table:addRow(false, {})
      UI.text(row, 1, cols, ADD.NOTE, 'info')
      local starts_note = ADD.starts_note(sel_game)
      if starts_note then
        row = form_table:addRow(false, {})
        UI.text(row, 1, cols, starts_note, 'info')
      end
    end
  end
  native.autosave_row(form_table, sel_game)
  row = form_table:addRow(false, {})
  UI.text(row, 1, cols, lobby.saved_line(sel_game, save), 'info')
  if ADD.saved(sel_game) > 0 then
    row = form_table:addRow(false, {})
    UI.text(row, 1, cols, ADD.who(sel_game, save), 'info')
  end
  local note_text = SAVES.note(sel_game, save)
  if note_text ~= '' then
    row = form_table:addRow(false, {})
    UI.text(row, 1, cols, note_text, 'warning')
  end
  native.who_rows(form_table, true)
  if SAVES.MODS.list(sel_game) then
    native.group(form_table, 'DLCs and mods')
    SAVES.MODS.native_rows(form_table, sel_game)
  end
  native.more_rows(form_table, sel_game)
end

-- Settings of this PC: where the multiplayer saves are.
function native.folder_rows(form_table)
  local state = lobby.state
  local short_dir, full_dir = lobby.saves_folder_text()
  if short_dir == '' and #lobby.saved_games() == 0 then
    return
  end
  native.group(form_table, 'Saves folder')
  local row
  if short_dir ~= '' then
    row = form_table:addRow(false, {})
    UI.text(row, 1, 4, short_dir, 'info', nil, full_dir)
  end
  row = form_table:addRow({id = 'x4lan_lobby_opensaves'}, {})
  UI.button(row, 1, 2, 'Change saves folder', function()
    request('CHANGESAVESDIR')
  end, free(), 'Choose a folder on another drive for your multiplayer saves (moves existing saves automatically)',
    action_error('x4lan_lobby_changesaves'))
  UI.button(row, 3, state.saves_folder_custom == true and 1 or 2, 'Open folder', function()
    request('OPENSAVES')
  end, true, 'Open the folder where ' .. UI.NAME .. ' keeps your multiplayer saves', action_error('x4lan_lobby_opensaves'))
  if state.saves_folder_custom == true then
    UI.button(row, 4, 1, 'Reset', function()
      request('RESETSAVESDIR')
    end, free(), 'Switch back to the default saves folder', action_error('x4lan_lobby_resetsaves'))
  end
end

-- Settings of this PC: which X4 plays and how it starts. Single-player: in an X4 that Steam's Play started through X4 Online.
function native.steam_rows(form_table)
  local cols, state, row = 4, lobby.state, nil
  local steam = type(state.steam_play) == 'table' and state.steam_play or nil
  local copy = UI.copy_view()
  if not steam and not copy and not lobby_config.single then
    return
  end
  native.group(form_table, state.shop == 'gog' and 'X4 from GOG' or 'How X4 starts')
  if lobby_config.single then
    row = form_table:addRow({id = 'x4lan_lobby_single'}, {})
    UI.text(row, 1, 2, 'Play alone, in your own profile', free() and 'label' or 'inactive', nil, native.SINGLE_TIP)
    UI.button(row, 3, 2, 'Single-player', function()
      if free() then
        request('SINGLEPLAYER')
      end
    end, free(), native.SINGLE_TIP, action_error('x4lan_lobby_single'))
  end
  if copy then
    row = form_table:addRow({id = 'x4lan_lobby_x4copy'}, {})
    UI.text(row, 1, 2, copy.text, free() and 'label' or 'inactive', nil, UI.COPY_TIP)
    UI.button(row, 3, 2, copy.button, function()
      if free() then
        request(copy.request)
      end
    end, free(), UI.COPY_TIP, action_error('x4lan_lobby_x4copy'))
  end
  if steam and steam.on ~= nil then
    local on = steam.on == true
    row = form_table:addRow({id = 'x4lan_lobby_steamplay'}, {})
    UI.text(row, 1, 3, "Steam's Play starts " .. UI.NAME, free() and 'label' or 'inactive', nil,
      'On: Play in Steam opens X4 here, in its multiplayer profile (Single-player is one click away). Off: Steam starts X4 as before')
    UI.button(row, 4, 1, on and 'On' or 'Off', function()
      if free() then
        request('STEAMPLAY|' .. (on and '0' or '1'))
      end
    end, free(), nil, action_error('x4lan_lobby_steamplay'), on and 'text_positive' or nil)
    if steam.pending == true then
      row = form_table:addRow(false, {})
      UI.text(row, 1, cols, 'This takes effect once Steam is closed.', 'info')
      if PIPE and steam.steam_running == true then
        row = form_table:addRow({id = 'x4lan_lobby_steamrestart'}, {})
        UI.button(row, 3, 2, 'Restart Steam', function()
          if free() then
            request('STEAMRESTART')
          end
        end, free(), 'Steam closes and starts again with this setting (X4 closes)', action_error('x4lan_lobby_steamrestart'))
      end
    end
  end
  if steam then
    if steam.mp_profile == true then   -- a Steam-started X4 in the player's own profile (the helper's steam_view)
      row = form_table:addRow({id = 'x4lan_lobby_mpprofile'}, {})
      UI.text(row, 1, 2, 'Host and Join without a restart', free() and 'label' or 'inactive')
      UI.button(row, 3, 2, 'Restart in the multiplayer profile', function()
        if free() then
          request('MPPROFILE')
        end
      end, free(), 'X4 closes once and opens again on this page in its multiplayer profile; your own profile, saves and settings stay as they are', action_error('x4lan_lobby_mpprofile'))
    end
  end
end

-- Settings of this PC: Windows Firewall, only while it stands in the way (state.firewall, from the last look for games).
function native.firewall_rows(form_table)
  if lobby.state.firewall ~= 'blocked' then
    return
  end
  native.group(form_table, 'Connection')
  local row = form_table:addRow({id = 'x4lan_lobby_lan_firewall'}, {})
  UI.text(row, 1, 3, lobby.firewall_text('Windows Firewall may hide games on your network.'), 'warning')
  UI.button(row, 4, 1, 'Allow', lobby.firewall_ask, free(), 'Ask Windows to let ' .. UI.NAME .. ' hear games on your network and take direct connections (Windows asks first)',
    action_error('x4lan_lobby_lan_firewall'))
end

-- Settings of this PC: this version, and whether there is a newer one (OPENUPDATE, CHECKUPDATE).
function native.version_rows(form_table)
  local uc = lobby.update_info()
  local title = lobby.version_card_title(uc)
  if not title or title == '' then
    return
  end
  native.group(form_table, UI.NAME)   -- the name here, the number below: both in one cell would be cut
  local status = uc and uc.status or ''
  local row = form_table:addRow({id = 'x4lan_lobby_checkupdate'}, {})
  UI.text(row, 1, uc and 2 or 4, title, 'label')
  if status == 'update_available' then
    local label, tip = native.update_words(uc)
    UI.button(row, 3, 2, label, function() request('OPENUPDATE') end, true, tip, action_error('x4lan_lobby_update'), 'text_warning')
  elseif status == 'checking' then
    UI.text(row, 3, 2, moving('Checking for updates'), 'label', {color = 'text_lowlight'})
  elseif uc then
    if status == 'up_to_date' then
      UI.text(row, 3, 1, 'Up to date', 'label', {color = 'text_positive'})
    end
    UI.button(row, status == 'up_to_date' and 4 or 3, status == 'up_to_date' and 1 or 2,
      status == 'up_to_date' and 'Check again' or 'Check for updates', function()
      request('CHECKUPDATE')
    end, true, 'Check GitHub for a newer release of ' .. UI.NAME, action_error('x4lan_lobby_checkupdate'))
  end
end
function native.update_words(uc)   -- the button's label and its tip
  local latest = type(uc.latest) == 'string' and uc.latest:gsub('^[vV]', '') or ''
  local url = type(uc.url) == 'string' and uc.url or ''
  return latest ~= '' and ('Download v' .. latest) or 'Download update',
    url ~= '' and ('Open the GitHub release page in your browser: ' .. url)
      or "Open the mod's releases page on GitHub in your browser", latest
end

-- state.restarted (sticky, x4ls lobby --restarted): 'Restarted into the multiplayer profile for <game>', one line under
-- the status in the views of an X4 the Steam helper started again for a game.
local function restarted_row(head)
  local text = lobby.state.restarted
  if type(text) == 'string' and text ~= '' then
    local row = head:addRow(false, {})
    UI.text(row, 2, 4, plain(text), 'info', {color = 'text_positive'})
  end
end
native.restarted_row = restarted_row

-- The page's screens (docs/MULTIPLAYER-PAGE.md, "The page and its screens") -------------------------------------------
-- The page: two buttons and the public games. Host a game and the settings of this PC are pages of their own in X4's menu
-- (lobby.PAGES), so that X4's Back leads from them; Join with code is one of X4's small windows over the page.
native.BIG = UI.BIG             -- the page's two buttons, the buttons at a menu's foot
native.JOIN_WIDTH = 480     -- the small window
native.JOIN_WINDOW = 'x4lan_join'
native.MORE_TIP = 'What few games need: the players\' own starts, direct connections, dynamic sectors'
native.SINGLE_TIP = 'X4 starts again as Steam starts it, with your own profile, saves and settings'

-- X4's page opened from this one as X4 opens its own (Back returns here); from: the row Back selects again.
function native.open(screen, from)
  lobby.options.openSubmenu(PAGE .. '_' .. screen, from)
end
function native.back()
  lobby.options.onCloseElement('back')
end

native.big = UI.big_button

-- The head (X4's title row) as wide as X4's list pages; returns where the body starts and its width.
function native.wide(options, frame, head, screen)
  return UI.wide(options, frame, head, lobby.TITLES[screen])
end

-- The one line above the games, only while there is something to say: its text, a colour, and up to two buttons
-- ({id, label, action, tip}). The first that applies, in this order; each has its place in the settings too.
function native.notice()
  local state = lobby.state
  local auto = type(state.report_auto) == 'table' and state.report_auto or nil
  if auto and auto.notice then
    return tostring(auto.text or UI.NAME .. ' sends logs, names, the save and the inputs of your games to the developers by itself, to fix bugs.'),
      nil, {{'x4lan_report_notice', 'OK', function() request('REPORTNOTICE') end,
        'Keep it on. You can turn it off any time: X4\'s Settings, Multiplayer'},
      {'x4lan_report_off', 'Turn off', function() request('SENDALL|0') end,
        'Logs go to the developers only when you press Send report'}}, UI.SEND_TIP
  end
  local steam = type(state.steam_play) == 'table' and state.steam_play or {}
  if steam.pending == true and steam.steam_running == true and PIPE then
    return "Steam must start again before its Play button follows your choice.", 'text_warning',
      {{'x4lan_lobby_steamrestart', 'Restart Steam', function() if free() then request('STEAMRESTART') end end,
        'Steam closes and starts again with this setting (X4 closes)'}}
  end
  local back = type(state.last_game) == 'table' and state.last_game or nil
  if back and type(back.name) == 'string' and back.name ~= '' and type(back.code) == 'string' and back.code ~= '' then
    return 'You were in "' .. field(back.name, MAX_NAME_BYTES) .. '", and it still runs.', nil,
      {{'x4lan_lobby_back', lobby.taken_label('Back into the game', 'JOINCODE'), function()
        if free() then request('JOINCODE|' .. field(back.code, MAX_CODE_BYTES)) end
      end, 'You come back to your own ship and company'}}
  end
  local lines = type(state.background) == 'table' and state.background or {}
  if #lines > 0 then
    local progress = type(state.progress) == 'table' and state.progress or {}
    local text = {}
    for _, line in ipairs(lines) do
      text[#text + 1] = plain(line)
    end
    return table.concat(text, ' '), progress.ready == true and 'text_positive' or nil, {}
  end
  if steam.mp_profile == true then   -- a Steam-started X4 in the player's own profile (the helper's steam_view)
    return 'Host and join without a restart each time.', nil, {{'x4lan_lobby_mpprofile', 'Restart in the multiplayer profile',
      function() if free() then request('MPPROFILE') end end,
      'X4 closes once and opens again on this page in its multiplayer profile; your own profile, saves and settings stay as they are'}}
  end
  local uc = lobby.update_info()
  if uc and uc.status == 'update_available' then
    local label, tip, latest = native.update_words(uc)
    return latest ~= '' and ('Version ' .. latest .. ' is out.') or 'A new version is out.', 'text_warning',
      {{'x4lan_lobby_update', label, function() request('OPENUPDATE') end, tip}}
  end
  if type(state.restarted) == 'string' and state.restarted ~= '' then
    return plain(state.restarted), 'text_positive', {}
  end
  return nil
end

function native.notice_rows(top)
  local text, color, buttons, tip = native.notice()
  if not text then
    return
  end
  top:addEmptyRow(Helper.borderSize * 2)
  local row = top:addRow(#buttons > 0 and {id = buttons[1][1]} or false, {bgColor = UI.color('optionsmenu_cell_background')})
  UI.text(row, 1, 4 - #buttons, text, 'body', color and {color = color} or nil, tip)
  for index, entry in ipairs(buttons) do
    UI.button(row, 4 - #buttons + index, 1, entry[2], entry[3], true, entry[4], action_error(entry[1]))
  end
end

-- The games of one's own network and the public ones in one list: those that can be joined first, one's own network first
-- among them. Each keeps its place in its own list, which JOINLAN names.
function native.listed_games()
  local out = {}
  for _, source in ipairs({{'lan', lobby.state.lan}, {'game', lobby.state.games}}) do
    for index, game in ipairs(type(source[2]) == 'table' and source[2] or {}) do
      if type(game) == 'table' then
        local facts = game_facts(game, source[1], index)
        out[#out + 1] = {game = game, kind = source[1], facts = facts, order = #out
          + (facts.why and 10000 or 0) + (source[1] == 'game' and 1000 or 0)}
      end
    end
  end
  table.sort(out, function(a, b) return a.order < b.order end)
  return out
end

function native.players_text(game)
  local players, max = tonumber(game.players), tonumber(game.max)
  if not players then
    return ''
  end
  local running = game.state == 'started' or game.state == 'running'
  local runs = type(game.runs) == 'table' and game.runs or nil   -- a running game and its waiting room are one line
  local playing, waits = runs and tonumber(runs.playing), runs and tonumber(runs.waiting)
  if playing and waits then
    return whole(playing) .. (max and max > 0 and ' of ' .. whole(max) or '') .. ', running'
      .. (waits > 0 and (waits == 1 and ', 1 waits' or ', ' .. whole(waits) .. ' wait') or '')
  end
  return (max and max > 0 and (whole(players) .. ' of ' .. whole(max)) or tostring(whole(players))) .. (running and ', running' or '')
end

function native.game_tip(facts)   -- what the line itself does not say: the cap or why not, the start, the ping
  local parts = {facts.tip}
  if facts.start ~= '' then
    parts[#parts + 1] = 'Start: ' .. facts.start
  end
  if facts.ping then
    parts[#parts + 1] = 'Ping: ' .. whole(facts.ping) .. ' ms'
  end
  return table.concat(parts, '\n')
end

function native.listed_row(list_table, entry)
  local facts, kind = entry.facts, entry.kind
  local id = 'x4lan_lobby_' .. kind .. '_' .. facts.key
  local joinable, tip = facts.why == nil, native.game_tip(facts)
  local style = joinable and 'label' or 'inactive'
  local row = list_table:addRow({id = id}, {})
  UI.text(row, 2, 1, facts.name, joinable and 'strong' or 'inactive', nil, tip)
  UI.text(row, 3, 1, kind == 'lan' and 'your network' or '', 'label', {color = joinable and 'text_lowlight' or 'text_inactive'}, tip)
  UI.text(row, 4, 1, native.players_text(entry.game), style, nil, tip)
  if facts.warn then
    UI.text(row, 5, 1, 'Other version', 'label', {color = 'text_warning'}, tip)
    UI.text(row, 6, 1, '', 'inactive')
    return
  end
  UI.text(row, 5, 1, 'Fits', style, joinable and {color = 'text_positive'} or nil, tip)
  if joinable then
    UI.button(row, 6, 1, lobby.taken_label('Join', facts.request), function()
      if free() then
        request(facts.request .. join_suffix())
      end
    end, free(), 'Join this game', action_error(id))
  else
    UI.text(row, 6, 1, facts.why, 'inactive', {halign = 'center'}, tip)
  end
end

function native.games_list(list_table)
  local state = lobby.state
  UI.section(list_table, 6, 'Public games', function(row, col)
    UI.button(row, col, 1, 'Refresh', function()
      if free() then
        request('BROWSE')
      end
    end, free(), 'Look for games again: the public games of the lobby server and the games on your network',
      action_error('x4lan_lobby_browse'))
  end, 1)
  UI.line(list_table, 6, 1)
  -- what the page showed (as list_rows: the launcher logs what it gave)
  local public, lan = type(state.games) == 'table' and #state.games or nil, type(state.lan) == 'table' and #state.lan or nil
  local drawn_lists = tostring(public or -1) .. '/' .. (lan or -1) .. '/' .. tostring(state.stamp)
  if drawn_lists ~= lobby.lists_noted then
    lobby.lists_noted = drawn_lists
    note('GAMES public=' .. tostring(public or 'none') .. ' lan=' .. tostring(lan or 'none')
      .. ' phase=' .. tostring(phase()) .. ' stamp=' .. tostring(state.stamp))
  end
  local row
  local listed = native.listed_games()
  local first = tostring(type(state.lines) == 'table' and state.lines[1] or '')
  local silent = first:find('^The lobby server cannot be reached') ~= nil   -- never 'no games' when nobody could be asked
  if silent and (public or lan) then
    row = list_table:addRow(false, {})
    UI.text(row, 2, 5, plain(first), 'warning', nil, lines_tip())
  end
  if #listed == 0 then
    row = list_table:addRow(false, {})
    if phase() == 'starting' then
      UI.text(row, 2, 5, moving('Connecting to the multiplayer helper'), 'inactive')
    elseif not public and not lan then
      UI.text(row, 2, 5, phase() == 'browsing' and moving('Looking for games') or 'Press Refresh to look for games.', 'inactive')
    elseif not silent then
      UI.text(row, 2, 5, 'No public games right now.', 'inactive')
    end
    return
  end
  row = list_table:addRow(false, {})
  UI.text(row, 2, 2, 'Game', 'column')
  UI.text(row, 4, 1, 'Players', 'column')
  UI.text(row, 5, 1, 'Version', 'column')
  for index, entry in ipairs(listed) do
    if index > MAX_LISTED_GAMES then
      row = list_table:addRow(false, {})
      UI.text(row, 2, 5, 'and ' .. (#listed - MAX_LISTED_GAMES) .. ' more', 'inactive')
      break
    end
    native.listed_row(list_table, entry)
  end
end

function native.start_view(options, frame, head)
  local geometry = options.table
  local y, width = native.wide(options, frame, head, 'page')
  local bottom = geometry.y + geometry.height
  local top = body_table(frame, 4, geometry.x, y, width, bottom - y, 2)
  local row = top:addRow({id = 'x4lan_lobby_open'}, {})
  native.big(row, 1, 2, 'JOIN WITH CODE', native.open_join, free(), 'You have a code from the host', action_error('x4lan_lobby_open_join'))
  native.big(row, 3, 2, 'HOST A GAME', function() native.open('host', 'x4lan_lobby_open') end, free(),
    'Make a new game or continue a saved one', action_error('x4lan_lobby_open_host'))
  native.notice_rows(top)
  y = y + top:getVisibleHeight() + Helper.scaleY(UI.SECTION / 2)
  local list_table = body_table(frame, 6, geometry.x, y, width, bottom - y, 3)
  list_table:setColWidth(1, Helper.borderSize, false)
  list_table:setColWidthPercent(3, 14)
  list_table:setColWidthPercent(4, 17)
  list_table:setColWidthPercent(5, 15)
  list_table:setColWidthPercent(6, 13)
  native.games_list(list_table)
  head.properties.nextTable = top.index
  top.properties.prevTable = head.index
  top.properties.nextTable = list_table.index
  list_table.properties.prevTable = top.index
  lobby.body = {list = list_table}
  lobby.give_places()
  UI.give_focus(frame, 'page', {{'top', top}, {'list', list_table}}, options)
end

-- The Host menu: New game or a saved one, its groups in two columns, and what begins it at the foot. A short screen scrolls
-- the two columns, never the foot.
function native.columns(frame, options, y, width)
  local geometry, gap = options.table, Helper.scaleX(20)
  local half = math.floor((width - gap) / 2)
  local height = geometry.y + geometry.height - y   -- (native.foot takes its own from it)
  local left = body_table(frame, 4, geometry.x, y, half, height, 3)
  local right = body_table(frame, 4, geometry.x + half + gap, y, half, height, 4)
  for _, each in ipairs({left, right}) do
    each:setColWidthPercent(1, 31)
    each:setColWidthPercent(2, 19)
    each:setColWidthPercent(3, 25)
  end
  return left, right, half
end

-- The foot under these columns. It is as high as X4 makes its rows, never as a formula says: X4 scales each row by the screen and
-- the player's UI scale, and a foot higher than its room scrolls, with its button out of sight (2 Jan 2027: no button to host on
-- every screen above 1080p).
function native.foot(frame, options, width, columns, label, action, active, tip, on_error, pick)
  local geometry = options.table
  local foot = body_table(frame, 4, geometry.x, geometry.y, width, geometry.height, 5)
  foot:setColWidthPercent(1, 20)
  foot:setColWidthPercent(4, 30)
  UI.line(foot, 4, 1)
  foot:addEmptyRow(Helper.borderSize)
  local row = foot:addRow({id = 'x4lan_lobby_foot'}, {})
  UI.to_x4(native.big(row, 1, 1, 'Back', native.back, true, nil, action_error('x4lan_lobby_back_button')), lobby.options)
  if label then
    local cell = native.big(row, 4, 1, label, action, active, tip, on_error)
    if pick then
      UI.press_pick(cell, pick, 'press')
    end
  end
  foot.properties.y = geometry.y + geometry.height - foot:getVisibleHeight()
  for _, each in ipairs(columns) do
    each.properties.maxVisibleHeight = math.max(1, foot.properties.y - each.properties.y - 2 * Helper.borderSize)
  end
  return foot
end

native.chain = UI.chain

function native.host_view(options, frame, head)
  local geometry = options.table
  local y, width = native.wide(options, frame, head, 'host')
  local saved = lobby.saved_games()
  local goes_on = form.host_saved == true and #saved > 0
  local tabs = body_table(frame, 2, geometry.x, y, width, Helper.scaleY(UI.SECTION * 2), 2)
  local row = tabs:addRow({id = 'x4lan_lobby_tabs'}, {})
  for index, entry in ipairs({{'New game', false, true, 'A new game: its start, its rules, its mods'},
      {'Continue a saved game', true, #saved > 0, #saved > 0 and 'Every player comes back to their own ship and company'
        or 'There is no saved multiplayer game on this PC yet'}}) do
    local chosen = entry[2] == goes_on
    local cell = UI.cell(row, index, 1)
    cell:createButton({active = entry[3] and free(), height = UI.SECTION + 6, mouseOverText = entry[4],
      bgColor = chosen and UI.color('row_background_selected') or nil}):setText(entry[1], {halign = 'center',
      font = chosen and UI.FONT_BOLD or UI.FONT, fontsize = chosen and 12 or 11,
      color = not chosen and UI.color('text_lowlight') or nil})
    cell.handlers.onClick = function()
      form.host_saved = entry[2]
      lobby.redraw_next = true
    end
  end
  y = y + tabs:getVisibleHeight() + 2 * Helper.borderSize
  local left, right, half = native.columns(frame, options, y, width)
  local foot
  if goes_on then
    local game = lobby.saves.selected(saved)
    native.saved_list(left, saved)
    native.saved_rows(right, game)
    foot = native.foot(frame, options, width, {left, right}, lobby.taken_label('CONTINUE', function(taken) return taken.game == game end),
      function() lobby.continue_game(game) end, free(), 'Host this game from the chosen checkpoint: every player comes back to '
      .. 'their own ship and company', action_error('x4lan_lobby_continue'), 'continue')
  else
    native.start_rows(left, half)
    native.who_rows(left)
    native.rule_rows(right)
    native.group(right, 'DLCs and mods')
    lobby.native_dlc_rows(right)
    lobby.native_mod_rows(right)
    native.more_rows(right)
    foot = native.foot(frame, options, width, {left, right}, lobby.taken_label('OPEN THE LOBBY', 'HOST'), host, free(),
      'Make the game and get a join code for the other players. You start it from the lobby', action_error('x4lan_lobby_host'), 'host')
  end
  native.chain(head, tabs, left, foot)
  left.properties.nextHorizontalTable = right.index
  right.properties.prevHorizontalTable = left.index
  right.properties.prevTable, right.properties.nextTable = tabs.index, foot.index
  lobby.body = goes_on and {saved_left = left, saved_right = right} or {new_left = left, new_right = right}
  lobby.give_places()
  UI.give_focus(frame, 'host', {{'tabs', tabs}, {'left', left}, {'right', right}, {'foot', foot}}, options)
end

-- The settings of this PC: 'Multiplayer' in X4's own Settings.
function native.settings_view(options, frame, head)
  local y, width = native.wide(options, frame, head, 'settings')
  local left, right = native.columns(frame, options, y, width)
  native.you_rows(left)
  local info = report_info('manual')
  native.group(left, 'What this PC sends')
  UI.report_switches(left, 4, 1, info)
  native.group(left, 'Report a problem')
  UI.report_ask(left, 4, 1, info)
  local row = left:addRow({id = 'x4lan_lobby_openlog'}, {})
  UI.button(row, 1, 4, 'Open log folder', function() request('OPENLOG') end, true, "Show the mod's log in its folder: " .. log_place(),
    action_error('x4lan_lobby_openlog'))
  UI.report_sent(left, 4, 1, info)
  native.version_rows(right)
  native.steam_rows(right)
  native.firewall_rows(right)
  native.folder_rows(right)
  local foot = native.foot(frame, options, width, {left, right})
  native.chain(head, left, foot)
  left.properties.nextHorizontalTable = right.index
  right.properties.prevHorizontalTable = left.index
  right.properties.prevTable, right.properties.nextTable = head.index, foot.index
  lobby.body = {settings_left = left, settings_right = right}
  lobby.give_places()
  UI.give_focus(frame, 'settings', {{'left', left}, {'right', right}, {'foot', foot}}, options)
end

-- Join with code: one of X4's small windows (its "user question") over the page, closed by X4's own Back and Escape. The
-- launcher reads the clipboard when it opens (CLIP; state.clip = {n, kind, code}): a join code stands in the field at once.
-- An invite code or an address is named, never shown. Nothing typed: JOIN takes what is on the clipboard, as it always did.
function native.window_open()
  local options = lobby.options
  return options ~= nil and options.contextMenuMode == 'userquestion' and type(options.contextMenuData) == 'table'
    and options.contextMenuData.id == native.JOIN_WINDOW
end
function native.close_window()
  if native.window_open() then
    pcall(lobby.options.closeContextMenu)
  end
end
function native.draw_join()
  local options = lobby.options
  options.contextMenuMode = 'userquestion'
  options.contextMenuData = {id = native.JOIN_WINDOW, width = Helper.scaleX(native.JOIN_WIDTH), y = Helper.viewHeight / 2}
  options.createContextMenu()
end
function native.open_join()
  local clip = type(lobby.state.clip) == 'table' and lobby.state.clip or {}
  lobby.clip_before, lobby.clip_text, form.code_typed = tonumber(clip.n) or 0, nil, false
  request('CLIP')
  native.draw_join()
end
-- The launcher's answer to CLIP: into the field, unless the player has typed since.
function native.take_clip()
  local clip = type(lobby.state.clip) == 'table' and lobby.state.clip or nil
  if not clip or not lobby.clip_before or (tonumber(clip.n) or 0) <= lobby.clip_before then
    return
  end
  lobby.clip_before, lobby.clip_kind = nil, clip.kind
  if not form.code_typed then
    lobby.clip_text = clip.kind == 'code' and field(clip.code, MAX_CODE_BYTES) or nil
    form.code = lobby.clip_text or form.code
  end
end
function native.clip_line()
  if lobby.clip_text and form.code == lobby.clip_text then
    return 'This code was on your clipboard. Type another one if you like.'
  elseif lobby.clip_kind == 'invite' or lobby.clip_kind == 'address' then
    return 'Your clipboard holds ' .. (lobby.clip_kind == 'invite' and 'an invite code' or 'an address') .. '. Leave the field empty and press Join.'
  elseif lobby.clip_kind == 'none' then
    return 'Type the code the host sent you, or paste it with Ctrl+V.'
  end
  return 'Type the code the host sent you. An empty field takes the one on your clipboard.'
end
function native.join_pressed()
  if field(form.code, MAX_CODE_BYTES) ~= '' then
    join_typed()
  elseif free() then
    request('JOIN' .. join_suffix())
  end
end
function native.join_window(frame)
  frame:setBackground2('gradient_alpha_04', {color = UI.color('frame_background_semitransparent'), width = Helper.viewWidth,
    height = Helper.viewHeight})   -- the page behind it darkens, as behind X4's own windows
  local edge = 3 * Helper.borderSize
  local ftable = frame:addTable(4, {tabOrder = 1, x = edge, y = edge, width = lobby.options.contextMenuData.width, defaultInteractiveObject = true})
  UI.sizes(ftable)
  local row = ftable:addRow(false, {})
  UI.text(row, 1, 4, 'Join with code', 'title')
  UI.line(ftable, 4, 1)
  ftable:addEmptyRow(UI.SECTION / 2)
  row = ftable:addRow({id = 'x4lan_lobby_code'}, {})
  native.edit(UI.cell(row, 1, 4), 'x4lan_lobby_code', {name = 'Code or address', hint = 'Code', max = MAX_CODE_BYTES, big = true,
    get = function() return form.code end,
    set = function(text)
      form.code_typed = form.code_typed or text ~= form.code
      form.code = text
    end, confirm = native.join_pressed,
    tip = 'A join code (K7QX-3FNA), an invite code (X4MP-...) or an address (10.0.0.5:47001); Enter joins'})
  row = ftable:addRow(false, {})
  UI.text(row, 1, 4, native.clip_line, 'info')
  ftable:addEmptyRow(UI.SECTION / 2)
  row = ftable:addRow({id = 'x4lan_lobby_join'}, {})
  native.big(row, 1, 3, lobby.taken_label('JOIN', function(taken) return taken.kind == 'JOIN' or taken.kind == 'JOINCODE' end),
    native.join_pressed, free(), 'Join the game of this code', action_error('x4lan_lobby_joincode'))
  UI.to_x4(native.big(row, 4, 1, 'Back', native.back, true), lobby.options)
  ftable:addEmptyRow(UI.SECTION / 2)
  local open = form.fresh_open == true or form.join_fresh or form.join_start ~= ''
  row = ftable:addRow({id = 'x4lan_lobby_join_more'}, {})
  UI.text(row, 1, 3, 'Come back with a new ship', free() and 'label' or 'inactive', nil, native.FRESH_TIP)
  UI.button(row, 4, 1, open and 'Hide' or 'Show', function()
    form.fresh_open = not open
    if open then   -- folded away again: nothing of it counts unseen
      form.join_fresh, form.join_start = false, ''
    end
    lobby.redraw_next = true
  end, free(), native.FRESH_TIP)
  if open then
    row = ftable:addRow({id = 'x4lan_lobby_join_fresh'}, {})
    UI.text(row, 1, 2, 'If you played in this game', free() and 'label' or 'inactive')
    UI.button(row, 3, 2, form.join_fresh and 'Start anew' or 'Keep my old ship', function()
      form.join_fresh = not form.join_fresh
      lobby.redraw_next = true
    end, free(), 'Your old ship and company, or a new start with a new ship')
    local starts = join_start_choices()
    if #starts > 1 then
      row = ftable:addRow({id = 'x4lan_lobby_join_start'}, {})
      UI.text(row, 1, 2, 'Where you start', free() and 'label' or 'inactive')
      UI.dropdown(row, 3, 2, starts, form.join_start or '', function(id)
        form.join_start = tostring(id or '')
        lobby.redraw_next = true
      end, free(), "As a new player of a running game, or when you start anew (Default: the host's start)", 'join_start')
    end
  end
  return ftable:getVisibleHeight()
end
native.FRESH_TIP = 'For your next join, with a code or from the list: a new start instead of the ship you had in that game'

-- X4's pages of ours: which view draws one in this phase. A game being made, joined or started has the page for itself: the
-- Host menu and the settings give way to it (and are no way back from it).
lobby.PAGES = {[PAGE] = 'page', [PAGE .. '_host'] = 'host', [PAGE .. '_settings'] = 'settings'}
lobby.TITLES = {host = 'Host a game', settings = 'Multiplayer settings'}
function native.screen_of(parameter)
  local screen, view = lobby.PAGES[parameter], native.VIEWS[phase()] or 'start'
  if screen == 'host' and view ~= 'start' or screen == 'settings' and view ~= 'start' and view ~= 'game' and view ~= 'error' then
    local history = lobby.options.history
    if type(history) == 'table' and type(history[1]) == 'table' and history[1].optionParameter == PAGE then
      table.remove(history, 1)
    end
    return PAGE, 'page'
  end
  return parameter, screen
end

-- A test's picks (X4LS_TEST_PAGE_PICKS) are taken as their controls are drawn: the page opens the menu that has them, once.
native.SAVED_PICKS = {savemods = true, savemod = true, addplayers = true, addstart = true, ['continue'] = true}
function native.follow_picks()
  local picks = type(lobby_config.picks) == 'table' and lobby_config.picks or nil
  if not picks or lobby.picks_followed or not page_open() or not free() or lobby.PAGES[lobby.options.currentOption] ~= 'page' then
    return
  end
  local saved, host_menu = false, false
  for _, pick in ipairs(picks) do
    local key = tostring(pick):match('^([%w_]+)=') or ''
    saved = saved or native.SAVED_PICKS[key:gsub('%d+$', '')] == true
    host_menu = host_menu or not native.ELSEWHERE_PICKS[key]
  end
  if saved and #lobby.saved_games() == 0 or not saved and #host_starts() == 0 then
    return   -- the launcher has not told them yet
  end
  lobby.picks_followed = true
  if host_menu then
    form.host_saved, form.more_open = saved, true
    native.open('host')
  end
end
native.ELSEWHERE_PICKS = {roomlist = true, join_start = true}

-- A preview's state (x4ls lobby --page-preview; the launcher sends no such field) names the screen its picture is of: 'page',
-- 'host', 'saved', 'settings', 'join', or X4's own 'x4settings' and 'main'.
function native.follow_preview()
  local screen, stamp = lobby.state.screen, lobby.state.stamp
  if lobby_config.show ~= true or type(screen) ~= 'string' or lobby.previewed == stamp or not page_open() and lobby.previewed == nil then
    return
  end
  lobby.previewed = stamp
  native.close_window()
  local options = lobby.options
  options.history = {}
  form.host_saved, form.more_open = screen == 'saved', lobby.state.more_open == true
  if screen == 'x4settings' or screen == 'main' then
    options.submenuHandler(screen == 'main' and 'main' or 'settings')
    return
  end
  options.submenuHandler(PAGE)
  if screen == 'host' or screen == 'saved' then
    native.open('host')
  elseif screen == 'settings' then
    native.open('settings')
  elseif screen == 'join' then
    native.open_join()
  end
end

-- The progress view ---------------------------------------------------------------------------------------------------
-- preparing, joining, loading, session: the steps, the current one's bar, the button that stops it.

do   -- the progress view: their locals end with the block (the chunk is at LuaJIT's 200 locals)
local HOST_STEPS = {{key = 'session', text = 'Make the game'}, {key = 'online', text = 'Put it online for the others'}}
local JOIN_STEPS = {{key = 'lookup', text = 'Find the game'}, {key = 'download', text = 'Download the game'},
  {key = 'overlay', text = 'Prepare the game files'}, {key = 'x4', text = 'Start X4 with the game'}}

-- Whether this page hosts (the request it sent, or what the state says) and which step runs now.
local function progress_steps()
  local state = lobby.state
  local what = type(state.progress) == 'table' and state.progress.what or nil
  local current = phase()
  if current == 'joining' or what == 'download' or what == 'overlay' or what == 'lookup' then
    lobby.joining_flow = true
  end
  local joins = lobby.joining_flow or (lobby.last_request and not lobby.last_request:match('^HOST')) or false
  if current == 'loading' or current == 'session' then
    return {{text = 'Every player is ready', mark = 'done'}, {text = current == 'session' and 'Start the game' or 'Load the game',
      mark = 'now'}}
  end
  local steps = joins and JOIN_STEPS or HOST_STEPS
  local now_key
  if joins then
    now_key = current == 'joining' and 'lookup' or (what == 'download' and 'download') or (what == 'overlay' and 'overlay') or 'x4'
  else
    now_key = what == 'session' and 'session' or 'online'
  end
  local out, seen = {}, false
  for _, step in ipairs(steps) do
    local mark = seen and 'next' or (step.key == now_key and 'now' or 'done')
    if step.key == now_key then
      seen = true
    end
    out[#out + 1] = {text = step.text, mark = mark}
  end
  return out
end
native.progress_steps = progress_steps

local function progress_done()
  local progress = lobby.state.progress
  return type(progress) == 'table' and tonumber(progress.done) or nil
end

local PROGRESS_STATUS = {preparing = 'Getting the game ready', joining = 'Joining the game', loading = 'Loading the game',
  session = 'Starting the game'}

-- The seconds to the common load, counted on by the page itself. The launcher's 'loading' and 'session' states say them
-- (load_in); on 'session' the page runs the session's files and reads no state any more, so the page counts down from
-- the last one's arrival with X4's clock (apply_state). 9 Dec: no long number ("The game loads in 28 s"): the status
-- line is the launcher's line without a number ("Starting the game: ...") until the last COUNTDOWN_S seconds, then
-- 3, 2, 1, then 'Loading the game...'. An older launcher's line ("The game loads in N s: ...") loses its number too.
local COUNTDOWN_S = 3
local function load_count_text(text, seconds, elapsed)
  local left = math.max(0, math.ceil((tonumber(seconds) or 0) - (tonumber(elapsed) or 0)))
  if left <= 0 then
    return 'Loading the game...'
  end
  if left <= COUNTDOWN_S then
    return tostring(left)
  end
  local plain = tostring(text or ''):gsub('^The game loads in %d+ s:%s*', 'Starting the game: ', 1)
  plain = plain:gsub('%s*loads in %d+ s', '', 1)
  return plain ~= '' and plain or 'Starting the game...'
end
native.load_count_text = load_count_text
local function load_countdown()
  if not lobby.load_in then
    return nil
  end
  return function()
    local seconds, got = lobby.load_in, lobby.load_got
    if not seconds then
      return ''
    end
    return load_count_text(lobby.load_line, seconds, now() - got)
  end
end
native.load_countdown = load_countdown

local function cancel_text()
  local current = phase()
  if current == 'loading' or current == 'session' then
    return 'Leave'
  end
  return 'Cancel'
end

function native.progress_view(options, frame, head)
  local current = phase()
  local first = line(1)
  local status = (current == 'loading' or current == 'session') and load_countdown()
    or current == 'loading' and first ~= '' and first or moving(PROGRESS_STATUS[current] or 'Working')
  status_row(head, status)
  restarted_row(head)
  UI.spacer(head, 6)
  local steps = progress_steps()
  local active_index
  for index, step in ipairs(steps) do
    if step.mark == 'now' then
      active_index = index
      break
    end
  end
  local right = active_index and ('Step ' .. active_index .. ' / ' .. #steps) or nil
  UI.section(head, 5, 'Getting ready', right, 2, right and 2 or nil)
  for _, step in ipairs(steps) do
    local is_now = step.mark == 'now'
    local row = head:addRow(false, is_now and {bgColor = UI.color('optionsmenu_cell_background')} or {})
    if step.mark == 'done' then
      UI.icon(row, 1, 'widget_tick_01', 'icon_positive')
    elseif is_now then
      UI.icon(row, 1, 'order_wait', 'text_inprogress')
    end
    UI.text(row, 2, 1, step.text, is_now and 'strong' or (step.mark == 'next' and 'inactive' or 'label'))
    if is_now then
      UI.text(row, 3, 3, function()
        local done = progress_done()
        return done and (math.floor(math.max(0, math.min(1, done)) * 100) .. ' %') or ''
      end, 'strong', {halign = 'right'})
      row = head:addRow(false, {bgColor = UI.color('optionsmenu_cell_background')})
      UI.bar(row, 2, 4, progress_done)
    end
  end
  local what = type(lobby.state.progress) == 'table' and lobby.state.progress.what or nil
  if current ~= 'loading' and what == 'session' then   -- a second X4 makes the game: every line says it plainly
    UI.spacer(head, 4)
    for _, text in ipairs(type(lobby.state.lines) == 'table' and lobby.state.lines or {}) do
      if tostring(text) ~= '' and tostring(text) ~= 'Cancel stops it.' then
        local row = head:addRow(false, {})
        UI.text(row, 2, 4, plain(text), 'info')
      end
    end
  elseif current ~= 'loading' and first ~= '' then   -- the launcher's own line: what it does now, how long it takes
    UI.spacer(head, 4)
    local row = head:addRow(false, {})
    UI.text(row, 2, 4, plain(first), 'info')
  end
  UI.spacer(head, 6)
  UI.line(head, 5, 2)
  UI.spacer(head, 4)
  if cancellable() then
    local row = head_row(head, {id = 'x4lan_lobby_cancel'}, {})
    UI.button(row, 4, 2, cancel_text(), function()
      request('CANCEL')
    end, true, current == 'loading' and 'Leave the game: the others load it without you' or 'Stop and go back',
      action_error('x4lan_lobby_cancel'))
  end
end
end

-- The mods of the game one joins (state.mods_ask, docs/MODS.md "Accept and join"), simple by the owner's word of 1 Jan 2027: the
-- list, one warning when a mod in it may have program code nobody of us has checked, YES or NO. The join waits meanwhile and its
-- place is kept. Unseen: YES carries the list's key, so that it counts for the list on the screen alone, and only MODS_READ_S
-- after that very list appeared (the second of two clicks is no yes to something nobody has read); the keyboard and the
-- controller begin at NO, for a changed list again. What a press does (the subscriptions stay, X4 starts once) is YES's tip.
do
local MODS_READ_S, MODS_PRESSED_S = 1.5, 5
lobby.MODS_TITLE = 'This game uses these mods'
lobby.MODS_WARNING = 'Mods marked ! may contain program code. Say yes only if you trust this host.'   -- (may: one that is still to be
                                                                       -- fetched from the Workshop cannot be looked into before)
lobby.MODS_KEPT = 'Steam keeps the Workshop mods afterwards.'
-- Whether a mod is here or comes by itself behind YES; the others: lobby.ask_cannot.
local COMES = {on = true, get = true, update = true}
local function comes(mod)
  return mod.state == 'on' or mod.comes == true or mod.comes == nil and COMES[mod.state] == true
end

function lobby.mods_ask()   -- the list, as long as the launcher asks
  local ask = lobby.state.mods_ask
  if type(ask) ~= 'table' or type(ask.rows) ~= 'table' or #ask.rows == 0 then
    lobby.ask_shown, lobby.ask_pressed = nil, nil
    return nil
  end
  return ask
end
-- Program code nobody of us has checked. Not said at all: yes, for everything that has to come.
function lobby.ask_marked(mod)
  return mod.program == true or mod.program == nil and mod.state ~= 'on'
end
function lobby.ask_from(mod)
  if mod.state == 'on' then
    return 'already on this PC'
  end
  return mod.source == 'host' and 'from the host' or 'Steam Workshop'
end
-- The mods that come or are here; whether one of them is marked; whether one has to be fetched from the Workshop.
function lobby.ask_list(ask)
  local out, marked, fetched = {}, false, false
  for _, mod in ipairs(ask.rows) do
    if type(mod) == 'table' and comes(mod) then
      out[#out + 1] = mod
      marked = marked or lobby.ask_marked(mod)
      fetched = fetched or mod.state ~= 'on' and mod.source ~= 'host'
    end
  end
  return out, marked, fetched
end
-- What cannot come this way, in one line with what the player can do; nil: everything can.
function lobby.ask_cannot(ask)
  local host, own = {}, {}
  for _, mod in ipairs(ask.rows) do
    if type(mod) == 'table' and not comes(mod) then
      local names = mod.state == 'host' and host or own
      names[#names + 1] = (field(mod.name, 60) .. ' ' .. field(mod.version, 24)):gsub('%s+$', '')
    end
  end
  local out = {}
  if #own > 0 then
    out[1] = 'Cannot come this way: ' .. table.concat(own, ', ') .. '. Get ' .. (#own == 1 and 'it' or 'them') .. " from the author, put "
      .. (#own == 1 and 'it' or 'them') .. " into X4's extensions folder and join again."
  end
  if #host > 0 then
    out[#out + 1] = 'Yours is newer than the host\'s: ' .. table.concat(host, ', ') .. '. Ask the host to update ' .. (#host == 1 and 'it.' or 'them.')
  end
  return #out > 0 and table.concat(out, ' ') or nil
end
function lobby.ask_ready()   -- may YES be pressed now
  local ask = lobby.mods_ask()
  if not ask or ask.accept ~= true or ask.busy == true or not tostring(ask.key):match('^%x+$') then
    return false
  end
  local shown, pressed = lobby.ask_shown, lobby.ask_pressed
  return shown ~= nil and shown.key == ask.key and now() - shown.at >= MODS_READ_S
    and not (pressed and pressed.key == ask.key and now() - pressed.at < MODS_PRESSED_S)
end
function lobby.ask_press()
  if lobby.ask_ready() then
    local key = lobby.mods_ask().key
    lobby.ask_pressed = {key = key, at = now()}
    request('GETMODS|' .. key)
  end
end
function lobby.ask_note_shown(ask)
  if not lobby.ask_shown or lobby.ask_shown.key ~= ask.key then
    lobby.ask_shown = {key = ask.key, at = now()}
  end
  if ask.busy == true then
    lobby.ask_pressed = nil
  end
end
function lobby.ask_tip(ask)
  return type(ask.text) == 'string' and ask.text ~= '' and ask.text or 'The mods are fetched, and you join by yourself'
end

function native.mods_view(options, frame, head)
  local ask, geometry = lobby.mods_ask(), options.table
  lobby.ask_note_shown(ask)
  local busy, mods, marked, fetched = ask.busy == true, lobby.ask_list(ask)
  local y, width = UI.wide(options, frame, head, lobby.MODS_TITLE)
  local foot = body_table(frame, 4, geometry.x, y, width, geometry.height, 2)
  foot:setColWidthPercent(1, 20)
  foot:setColWidthPercent(4, 30)
  local cannot = lobby.ask_cannot(ask)
  if cannot then
    UI.text(foot:addRow(false, {}), 1, 4, cannot, 'body')
  end
  if busy then   -- pressed: what goes on
    for index = 1, 2 do
      if line(index) ~= '' then
        UI.text(foot:addRow(false, {}), 1, 4, plain(line(index)), index == 1 and 'strong' or 'body')
      end
    end
  else
    if fetched then
      UI.text(foot:addRow(false, {}), 1, 4, lobby.MODS_KEPT, 'info')
    end
    if marked then
      UI.text(foot:addRow(false, {}), 1, 4, lobby.MODS_WARNING, 'warning')
    end
  end
  UI.line(foot, 4, 1)
  foot:addEmptyRow(Helper.borderSize)
  local row = foot:addRow({id = 'x4lan_lobby_modsfoot'}, {})
  native.big(row, 1, 1, busy and 'Cancel' or 'NO', function() request('CANCEL') end, true, 'Back to the list of games', action_error('x4lan_lobby_cancel'))
  if ask.accept == true and not busy then
    native.big(row, 4, 1, 'YES, INSTALL AND JOIN', lobby.ask_press, lobby.ask_ready, lobby.ask_tip(ask), action_error('x4lan_lobby_modsaccept'))
  end
  foot.properties.y = geometry.y + geometry.height - foot:getVisibleHeight()
  local list = body_table(frame, 5, geometry.x, y, width, foot.properties.y - y - 2 * Helper.borderSize, 3)
  list:setColWidthPercent(1, 3)
  list:setColWidthPercent(3, 15)
  list:setColWidthPercent(4, 22)
  list:setColWidthPercent(5, 12)
  for index, mod in ipairs(mods) do
    local item = mod.state ~= 'on' and type(mod.item) == 'string' and mod.item:match('^%d+$') or nil
    row = list:addRow(item and {id = 'x4lan_lobby_mod' .. index} or false, {})
    UI.text(row, 1, 1, lobby.ask_marked(mod) and '!' or '', 'strong', {halign = 'center', color = 'text_warning'})
    UI.text(row, 2, 1, field(mod.name, 60), 'strong')
    UI.text(row, 3, 1, field(mod.version, 24), 'label')
    UI.text(row, 4, 1, lobby.ask_from(mod), 'label', {color = 'text_lowlight'})
    if item then
      UI.button(row, 5, 1, 'Page', function() request('MODPAGE|' .. item) end, true, "This mod's own page in the Steam Workshop",
        action_error('x4lan_lobby_mod' .. index))
    end
  end
  UI.chain(head, list, foot)
  lobby.body = {mods = list}
  lobby.give_places()
  UI.give_focus(frame, 'mods ' .. tostring(ask.key), {{'foot', foot}, {'list', list}}, options)   -- at NO, and there again for another list
end
end

-- The game view -------------------------------------------------------------------------------------------------------
-- hosting, waiting: the join code big with Copy, the players with ready marks, the connection, Start.

local function copy_code()
  request('COPY')
end

local function copied()
  return lobby.copied_at ~= nil and now() - lobby.copied_at < 2
end

function native.start_counts()
  local state = lobby.state
  local players = type(state.players) == 'table' and state.players or {}
  local ready = 0
  for _, player in ipairs(players) do
    if type(player) == 'table' and player.ready then
      ready = ready + 1
    end
  end
  local game = type(state.game) == 'table' and state.game or {}
  local max = tonumber(game.players_max)
  local open = type(game.open) == 'table' and #game.open or 0
  local wanted = max and (max - open) or #players
  local empty = wanted > ready and (wanted - ready) or 0
  local partial = state.can_start == true and open == 0 and max ~= nil and ready < wanted
  return #players, ready, max, open, wanted, empty, partial
end

local function game_status()
  local state = lobby.state
  local joined, ready, max, open, wanted, empty, partial = native.start_counts()
  local game = type(state.game) == 'table' and state.game or {}
  if state.host then
    if partial then
      if ready <= 1 then
        return '1 of ' .. wanted .. ' players ready: Start plays alone (' .. empty .. ' slot'
          .. (empty == 1 and '' or 's') .. ' parked) or wait for others.'
      end
      return ready .. ' of ' .. wanted .. ' players ready: Start now (' .. empty .. ' slot'
        .. (empty == 1 and '' or 's') .. ' parked) or wait for more.'
    end
    if state.can_start then
      return 'Every player is ready: Start the game when you are.'
    end
    return 'Waiting for players: ' .. ready .. ' of ' .. wanted .. ' ready.'
  end
  local slot = tonumber(state.slot)
  local name = type(game.name) == 'string' and field(game.name, MAX_NAME_BYTES) or ''
  local all = joined > 0 and ready >= wanted
  return 'Joined' .. (name ~= '' and (' ' .. name) or '') .. (slot and (' as player ' .. whole(slot)) or '')
    .. (all and '. Waiting for the host to start.' or '. The game loads once every player is ready and the host starts it.')
end
native.game_status = game_status

-- A joiner's step on the host's page (player.step, state.away; docs/NETPLAY.md "Joiner steps and the host's Start"):
-- (text, colour name). A joiner of an older release says none: "Getting ready".
local STEP_TEXT = {lookup = 'Joining', overlay = 'Building the game files', restart = 'X4 restarting',
  x4 = 'Starting X4', load = 'Loading the world', ready = 'Ready'}
local STALL_S = 120   -- a step without progress this long gets the hint "no progress for N minutes"
local function mb(bytes)
  return whole(math.floor((tonumber(bytes) or 0) / 1048576 + 0.5))
end
local function step_text(step, ready)
  if ready then
    return 'Ready', 'text_positive'
  end
  if type(step) ~= 'table' or type(step.what) ~= 'string' then
    return 'Getting ready', 'text_inprogress'
  end
  if step.what == 'error' then
    local why = type(step.why) == 'string' and step.why ~= '' and field(step.why, 80) or 'no reason given'
    return 'Join failed: ' .. why, 'text_error'
  end
  local text
  if step.what == 'download' then
    text = 'Downloading the game'
    local done = tonumber(step.done)
    if done then
      text = text .. ' ' .. math.floor(math.max(0, math.min(1, done)) * 100) .. '%'
    end
    local amounts = type(step.bytes) == 'table' and step.bytes or nil
    if amounts and tonumber(amounts[2]) and tonumber(amounts[2]) > 0 then
      text = text .. ' (' .. mb(amounts[1]) .. ' of ' .. mb(amounts[2]) .. ' MB)'
    end
  else
    text = step.what == 'lookup' and (step.why == 'mods?' and 'Reads the list of mods' or step.why == 'mods' and 'Getting the mods')
      or STEP_TEXT[step.what] or 'Getting ready'
  end
  local age = tonumber(step.age_s)
  if age and age >= STALL_S and step.what ~= 'ready' then
    local minutes = math.floor(age / 60)
    text = text .. ' (no progress for ' .. minutes .. (minutes == 1 and ' minute)' or ' minutes)')
    return text, 'text_warning'
  end
  return text, step.what == 'ready' and 'text_positive' or 'text_inprogress'
end
native.step_text = step_text

-- The lobby's slot list (9 Dec, slot select): state.slot_info = {{slot, last, new}}: the chat name of the player who last
-- played each slot of a continued game, and the slots that are new players; the rows' name: who sits there now.
function native.slot_info_of(state)
  local out = {}
  for _, entry in ipairs(type(state.slot_info) == 'table' and state.slot_info or {}) do
    local slot = type(entry) == 'table' and tonumber(entry.slot)
    if slot then
      out[slot] = {last = type(entry.last) == 'string' and field(entry.last, MAX_NAME_BYTES) or '', new = entry.new == true,
        start = type(entry.start) == 'string' and entry.start or nil, open = entry.open == true,
        -- names-1: this player's own slot of last time (its own saves say it) and when the slot was last played
        yours = entry.yours == true, when = type(entry.when) == 'string' and field(entry.when, 40) or ''}
    end
  end
  return out
end
-- What a slot is, in words: "Ben's player", "Your player last time", "New player", or '' (a new game's slot); with
-- when it was last played (names-1): "Ben's player · last played 10 Dec 10:40 PM".
function native.slot_owner_text(info)
  if not info then
    return ''
  end
  local when = (info.when or '') ~= '' and (' · last played ' .. info.when:sub(1, 1):lower() .. info.when:sub(2)) or ''
  -- a returning player's drop-in place (11 Dec, flexible player count): it joins while the game runs
  local later = info.open and ' · joins while the game runs' or ''
  if info.yours then
    return 'Your player last time' .. (info.last ~= '' and (' (' .. info.last .. ')') or '') .. when .. later
  end
  if info.last ~= '' then
    return info.last .. "'s player" .. when .. later
  end
  if not info.new then
    return ''
  end
  -- a new player's place (add-player 3): its start and when it joins
  local start = info.start and lobby.game_start_name(info.start) or nil
  return 'New player' .. (start and (' · ' .. start) or '')   -- one kind of slot (owner, 11 Dec): no 'joins later' wording
end
-- The line under this player's own row when its slot was another player's ("This was Ben's player."), else nil.
function native.was_line(info, name)
  if info and info.last ~= '' and not info.yours and info.last ~= (name or '') then
    return 'This was ' .. info.last .. "'s player."
  end
  return nil
end

-- The host's Move (slotui-1, 11 Dec): the choices of a joined player's slot dropdown: every slot of the common load but
-- the host's own; its own slot says "here", a taken one says it swaps, a free one whose player it was.
function native.move_choices(slot, max, own, open, info, occupied)
  local choices = {}
  for k = 1, max or 0 do
    if k ~= own and not open[k] then
      local text2
      if k == slot then
        text2 = 'here'
      elseif occupied[k] then
        text2 = 'swap with ' .. (occupied[k] ~= '' and occupied[k] or ('player ' .. k))
      else
        local owner = native.slot_owner_text(info[k])
        text2 = owner ~= '' and owner:gsub(' · last played.*$', '') or 'free'
      end
      choices[#choices + 1] = {id = tostring(k), text = 'Slot ' .. k, text2 = text2, icon = '', displayremoveoption = false}
    end
  end
  return choices
end
native.MOVE_TIP = "Put this player into another slot before the start (a taken slot: the two swap). A saved game's slot "
  .. 'is that player\'s ship, missions and story.'

local function player_rows(head)
  local state = lobby.state
  local players = type(state.players) == 'table' and state.players or {}
  local game = type(state.game) == 'table' and state.game or {}
  local max = tonumber(game.players_max)
  local open = {}
  for _, slot in ipairs(type(game.open) == 'table' and game.open or {}) do
    open[tonumber(slot) or -1] = true
  end
  local own = state.host and 1 or tonumber(state.slot)
  for _, player in ipairs(players) do   -- the host's own slot (a continued game hosted by its player K)
    if state.host and type(player) == 'table' and player.host then
      own = tonumber(player.slot) or own
    end
  end
  local info = native.slot_info_of(state)
  local takeovers = {}   -- the host's page, factions (names-1): slot -> whose company a joiner sits in, not allowed yet
  for _, entry in ipairs(type(state.takeovers) == 'table' and state.takeovers or {}) do
    if type(entry) == 'table' and tonumber(entry.slot) then
      takeovers[tonumber(entry.slot)] = type(entry.last) == 'string' and field(entry.last, MAX_NAME_BYTES) or 'another player'
    end
  end
  local factions = game.mode == 'factions'
  -- a joiner before the start may take a free slot (SLOT|<k>): its host or master says slot_choice
  local choose = not state.host and state.slot_choice == true and state.phase == 'waiting'
  local here = {}
  local occupied = {}   -- slot -> its player's name ('' unnamed): the host's Move says whom a swap moves
  for index, player in ipairs(players) do
    if type(player) == 'table' then
      occupied[tonumber(player.slot) or index] = type(player.name) == 'string' and field(player.name, MAX_NAME_BYTES) or ''
    end
  end
  UI.section(head, 5, 'Players', (#players) .. (max and (' / ' .. whole(max)) or ''), 2, 2)
  for index, player in ipairs(players) do
    if type(player) == 'table' then
      local slot = tonumber(player.slot) or index
      here[slot] = true
      local you = slot == own
      -- the host's Remove of a joined player before the start (KICK|<slot>; playtest 7 Dec item 17)
      local kickable = state.host and not player.host and not you and state.phase == 'hosting'
      local row = head:addRow({id = 'x4lan_lobby_player' .. slot}, kickable and {} or {interactive = false})
      if player.ready then
        UI.icon(row, 1, 'widget_tick_01', 'icon_positive')
      else
        UI.icon(row, 1, 'order_wait', 'text_inprogress')
      end
      local name = type(player.name) == 'string' and field(player.name, MAX_NAME_BYTES) or ''
      local owner = native.slot_owner_text(info[slot])
      local card = type(player.card_name) == 'string' and field(player.card_name, MAX_NAME_BYTES) or ''
      if card ~= '' then   -- the custom start this player brings (customstarts.py)
        owner = (owner ~= '' and (owner .. '. ') or '') .. 'Own start: ' .. card
        name = name .. (name ~= '' and ' · ' or '') .. card
      end
      UI.text(row, 2, 1, 'Slot ' .. slot .. (name ~= '' and (' · ' .. name) or ''), you and 'strong' or 'label',
        you and {color = 'text_player_current'} or nil, owner ~= '' and owner or nil)
      local role = player.host and (you and 'Host · You' or 'Host') or (you and 'You' or '')
      if kickable and not open[slot] and state.slot_move ~= nil and (max or 0) > 2 then
        -- the host's Move (slotui-1): the dropdown names the slots; choosing another sends MOVE|<slot>|<to>
        UI.dropdown(row, 3, 1, native.move_choices(slot, max, own, open, info, occupied), tostring(slot), function(id)
          local to = tonumber(id)
          if to and to ~= slot then
            request('MOVE|' .. slot .. '|' .. to)
          end
        end, true, native.MOVE_TIP)
      else
        UI.text(row, 3, 1, role, 'label', {color = 'text_lowlight'})
      end
      local text, color = step_text(not player.host and player.step or nil, player.ready)
      if kickable then
        UI.text(row, 4, 1, text, 'label', {color = color})
        UI.kick_button(row, 5, slot, function(k)
          lobby.kick_asked = nil
          request('KICK|' .. k)
        end, function() return lobby.kick_asked end, function(k)
          lobby.kick_asked = k
          pcall(redraw)
        end)
      else
        UI.text(row, 4, 2, text, 'label', {color = color})
      end
      local was = native.was_line(info[slot], name)
      local takeover = state.host and takeovers[slot] or nil
      if takeover then   -- factions (names-1): another player's company changes hands only by the host's Allow
        local note = head:addRow({id = 'x4lan_lobby_allow' .. slot}, {})
        UI.text(note, 2, 3, (name ~= '' and name or 'This player') .. ' sits in ' .. takeover .. "'s company: its ships, "
          .. 'stations and money.', 'label', {color = 'text_warning'})
        UI.button(note, 5, 1, 'Allow', function()
          request('ALLOW|' .. slot)
        end, true, 'Let this player play ' .. takeover .. "'s company in this game (Remove: free the slot instead)",
          action_error('x4lan_lobby_allow' .. slot))
      elseif was then   -- whose player this slot was (the owner asked for the name of the slot's last player)
        local note = head:addRow(false, {interactive = false})
        UI.text(note, 2, 4, you and was or (owner .. '.'), 'label', {color = you and 'text_warning' or 'text_lowlight'})
      elseif owner ~= '' and not player.host then   -- slotui-1: what the slot is, always in sight (not only a mouse-over)
        local note = head:addRow(false, {interactive = false})
        UI.text(note, 2, 4, 'Slot: ' .. owner .. '.', 'label', {color = 'text_lowlight'})
      end
    end
  end
  local away = {}   -- joiners who left for X4's restart or with an error lately (state.away)
  for _, entry in ipairs(type(state.away) == 'table' and state.away or {}) do
    if type(entry) == 'table' and tonumber(entry.slot) and type(entry.step) == 'table' then
      away[tonumber(entry.slot)] = entry.step
    end
  end
  for slot = 1, max or 0 do   -- the slots nobody has taken yet
    if not here[slot] then
      local takeable = choose and not open[slot]
      local row = head:addRow({id = 'x4lan_lobby_player' .. slot}, takeable and {} or {interactive = false})
      UI.text(row, 2, 1, 'Slot ' .. slot, 'inactive')
      local owner = native.slot_owner_text(info[slot])
      local what = owner   -- whose player it was, or New player (one kind of slot: no drop-in wording)
      UI.text(row, 3, 1, what, 'inactive', nil, what ~= '' and what or nil)   -- the whole text as a mouse-over (narrow)
      if away[slot] then
        local text, color = step_text(away[slot], false)
        UI.text(row, 4, takeable and 1 or 2, text, 'label', {color = color})
      else
        UI.text(row, 4, takeable and 1 or 2, 'Free', 'inactive')
      end
      if takeable then   -- first come: the host or master moves this player, every page shows it
        -- factions (names-1): another player's company asks first (its ships, stations and money); the host allows it
        local other = factions and info[slot] and info[slot].last ~= '' and not info[slot].yours
        local asked = lobby.take_asked == slot
        UI.button(row, 5, 1, (other and not asked) and 'Take...' or 'Take', function()
          if other and not asked then
            lobby.take_asked = slot
            lobby.take_asked_at = now()
            pcall(redraw)
            return
          end
          if other and lobby.take_asked_at and now() - lobby.take_asked_at < lobby.SECOND_CLICK_S then
            note('SLOT ' .. slot .. ': a second click of the same Take... ignored')   -- double-clicked (lobbyfix-1)
            return
          end
          lobby.take_asked = nil
          request('SLOT|' .. slot)
        end, true, other and (asked and ('Yes: play ' .. info[slot].last .. "'s company (its ships, stations and money) "
          .. 'in this game; the host allows it before the start') or (info[slot].last .. "'s company: press again to take it"))
          or (owner ~= '' and ('Play this slot: ' .. owner .. ' (its ship, missions and story)') or 'Play this slot instead of yours'),
          action_error('x4lan_lobby_take' .. slot))
        if other and asked then
          local note = head:addRow(false, {interactive = false})
          UI.text(note, 2, 4, 'Player ' .. slot .. ' is ' .. info[slot].last .. "'s company: its ships, stations and money "
            .. 'become yours for this game. Press Take again to take it; the host allows it before the start.', 'label',
            {color = 'text_warning'})
        end
      end
    end
  end
end

function native.game_view(options, frame, head)
  local state = lobby.state
  status_row(head, game_status())
  restarted_row(head)
  local said = lobby.code_note()
  if said then   -- above the code: it is read before the code is sent
    UI.spacer(head, 6)
    local row = head:addRow(false, {interactive = false})
    if said.home then
      UI.icon(row, 1, 'workshop_error', 'icon_warning')
    elseif said.copied ~= nil then   -- a tick only for the code that works everywhere, not for a server that is silent
      UI.icon(row, 1, 'widget_tick_01', 'icon_positive')
    end
    UI.text(row, 2, 4, said.text, said.home and 'warning' or 'body')
  end
  local warned = lobby.host_warning()
  if warned then
    UI.spacer(head, 6)
    local row = head:addRow(false, {interactive = false})
    UI.icon(row, 1, 'workshop_error', 'icon_warning')
    UI.text(row, 2, 4, warned, 'warning')
  end
  local code = type(state.code) == 'string' and state.code ~= '' and state.code or nil
  local invite = type(state.invite) == 'string' and state.invite ~= '' and state.invite or nil
  if code or invite then
    UI.spacer(head, 6)
    UI.section(head, 5, invite and 'Invite code' or 'Join code', nil, 2)
    local row = head_row(head, {id = 'x4lan_lobby_copy', callback = copy_code}, {bgColor = UI.color('optionsmenu_cell_background')})
    if code and not invite and #code <= 16 then
      UI.text(row, 2, 1, field(code, MAX_NAME_BYTES), 'code')
    else
      UI.text(row, 2, 1, 'Invite code', 'strong', nil, invite or code)
    end
    local copy = UI.button(row, 3, 3, function()
      return copied() and 'Copied' or 'Copy'
    end, copy_code, true, 'Put the code on the clipboard to send it to the other players', action_error('x4lan_lobby_copy'))
    if code and not invite and #code <= 16 then   -- in the middle of the big code's row
      copy.properties.y = math.floor((UI.CODE - UI.ROW) / 2)
    end
    row = head:addRow(false, {})
    local where = (invite and 'The invite code' or 'The code') .. ' is on your clipboard. Send it to the other players.'
    if said and type(said.hint) == 'string' then
      where = said.hint
    end
    UI.text(row, 2, 4, state.host and where or 'Others can join this game with this code.', 'info')
    local game = type(state.game) == 'table' and state.game or {}
    -- no address on the page (a stream would show it): LAN players find the game in their list or use the code
    if state.host and type(game.address) == 'string' and game.address:match('^[%d%.]+$') then
      row = head:addRow(false, {})
      UI.text(row, 2, 4, 'Players on your network also find this game in their list of games on the network.', 'info')
    end
  end
  if type(state.players) == 'table' and #state.players > 0 then
    UI.spacer(head, 8)
    player_rows(head)
  end
  local connection, details, ping, ping_ms = UI.connection(state.network)
  if connection then
    UI.spacer(head, 8)
    UI.section(head, 5, 'Connection', nil, 2)
    local row = head:addRow(false, {interactive = false})
    UI.text(row, 2, 1, connection, 'label', nil, details)
    UI.text(row, 3, 3, ping or '', 'label', {halign = 'right', color = UI.ping_color(ping_ms)})
    if type(state.network) == 'table' and state.network.firewall == 'blocked' then
      row = head_row(head, {id = 'x4lan_lobby_firewall'}, {})
      UI.icon(row, 1, 'workshop_error', 'icon_warning')
      UI.text(row, 2, 2, lobby.firewall_text('Windows Firewall blocks direct connections.'), 'warning')
      UI.button(row, 4, 2, 'Allow', lobby.firewall_ask, true, 'Let other players connect to this PC directly instead of through the server (Windows asks first)',
        action_error('x4lan_lobby_firewall'))
    end
  end
  local game = type(state.game) == 'table' and state.game or nil
  if game then
    local parts = {}
    local name = field(game.name, MAX_NAME_BYTES)
    if name ~= '' then
      parts[#parts + 1] = name
    end
    if game.public ~= nil or state.public ~= nil then
      parts[#parts + 1] = (game.public == true or (game.public == nil and state.public == true)) and 'Public' or 'Private'
    end
    local start = game_start_name(game.start)
    if start then
      parts[#parts + 1] = 'Start: ' .. start
    end
    local rule_label
    if type(game.card_rule) == 'string' and lobby.CARD_RULE_IDS[game.card_rule] then
      rule_label = lobby.card_rule_label(game.card_rule, game.card_budget)
    elseif state.host and lobby.my_cards() and lobby.my_cards().cards ~= false then
      rule_label = lobby.card_rule_label(lobby.card_rule())
    end
    if rule_label then
      parts[#parts + 1] = rule_label
    end
    if #parts > 0 then
      UI.spacer(head, 8)
      UI.section(head, 5, 'Game', nil, 2)
      local row = head:addRow(false, {interactive = false})
      UI.text(row, 2, 4, table.concat(parts, ' · '), 'label')
    end
  end
  for _, text in ipairs(lobby.known_lines()) do
    local row = head:addRow(false, {interactive = false})
    UI.text(row, 2, 4, text, 'info')
  end
  if lobby.my_cards() and ((not state.host and (state.phase == 'waiting' or state.phase == 'joined'))
      or (state.host and state.phase == 'hosting' and lobby.my_cards().cards ~= false and lobby.card_rule() ~= 'off')) then
    local info = native.slot_info_of(state)
    local is_saved_slot = false
    if state.host then
      if type(game) == 'table' and game.continued == true then
        is_saved_slot = true
      else
        for _, entry in pairs(info) do
          if type(entry) == 'table' and entry.new ~= true and (entry.last ~= '' or entry.yours == true) then
            is_saved_slot = true
            break
          end
        end
      end
    else
      local own_info = info[tonumber(state.slot) or 0]
      is_saved_slot = type(own_info) == 'table' and own_info.new ~= true and (own_info.last ~= '' or own_info.yours == true)
    end
    if not (state.host and is_saved_slot) then
      local choices, current = lobby.my_card_choices(state.host == true)
      if is_saved_slot and not state.host and choices[1] then
        choices[1].text = 'None: keep saved ship'
      end
      if #choices > 1 then
        UI.spacer(head, 8)
        UI.section(head, 5, 'Your start', nil, 2)
        local pick_row = head_row(head, {id = 'x4lan_lobby_joinstart'}, {})
        UI.text(pick_row, 2, 1, 'Start', 'label', nil, state.host
          and 'Choose your saved Custom Game Editor start before pressing Start'
          or (is_saved_slot
            and 'Keep your saved ship, or choose a Custom Game Editor start to spawn fresh before the host presses Start'
            or 'Choose which game start (or modded start) you begin in before the host presses Start'))
        UI.dropdown(pick_row, 3, 3, choices, current, function(id)
          local text = lobby.choose_card(choices, id)
          if text then request(text) end
        end, true, is_saved_slot
          and 'Keep your saved ship (None) or pick a custom start to replace your ship when the host presses Start'
          or 'Pick your own start for this game; the host builds the session with everyone\'s chosen starts when pressing Start', 'joinstart')
        if lobby.shared_start_line() then
          local company_row = head:addRow({id = 'x4lan_lobby_joinstart_company'}, {interactive = false})
          UI.text(company_row, 2, 4, lobby.shared_start_line(), 'hint')
        end
        if state.host then
          local warn = lobby.card_mismatch_warning(game and game.start or '')
          if warn then
            local warn_row = head:addRow({id = 'x4lan_lobby_cardwarn'}, {interactive = false})
            UI.text(warn_row, 2, 4, warn, 'warning')
          end
        elseif not lobby.has_saved_custom_starts() and lobby.my_cards().cards ~= false
          and not (type(game) == 'table' and game.card_rule == 'off') then
          local hint_row = head:addRow({id = 'x4lan_lobby_joinstart_hint'}, {interactive = false})
          UI.text(hint_row, 2, 4, lobby.NO_CARDS_HINT, 'hint')
        end
      end
    end
  end
  UI.spacer(head, 6)
  UI.line(head, 5, 2)
  UI.spacer(head, 4)
  local row = head_row(head, {id = 'x4lan_lobby_actions'}, {})
  if cancellable() then
    UI.button(row, state.host and 3 or 4, state.host and 1 or 2, state.host and 'Close the game' or 'Leave the game', function()
      request('CANCEL')
    end, true, state.host and 'The game is deleted; players who joined are told so' or 'Leave this game and go back',
      action_error('x4lan_lobby_cancel'))
  end
  if state.host then
    -- always pressable (startbtn-1): a press before every player is ready says why below instead of doing nothing
    local can = state.can_start == true
    local _, _, _, _, _, empty, partial = native.start_counts()
    UI.button(row, 4, 2, native.start_label, lobby.start_press, true,
      partial and ('Load the game now with the players who are ready (' .. empty .. ' empty slot'
        .. (empty == 1 and '' or 's') .. ' stay parked for this session)')
      or (can and 'Load the game now with the players who are ready'
        or 'Every joined player must be ready first; the game starts only when you press it'),
      action_error('x4lan_lobby_startgame'), not can and 'text_inactive' or nil)
    row = head:addRow(false, {interactive = false})
    UI.text(row, 2, 4, native.start_line, 'info')
    if lobby.start_question() then
      row = head_row(head, {id = 'x4lan_lobby_wait'}, {})
      UI.button(row, 4, 2, 'Wait', lobby.start_wait, true, 'The game starts only when you press Start',
        action_error('x4lan_lobby_wait'))
    end
  end
end

-- The host's Start button's text and the line under it, read every frame (no rebuild needed to show that a press took).
function native.start_label()
  if lobby.start_pending() then
    return 'Starting...'
  end
  if lobby.start_question() then
    return 'Start anyway'
  end
  local _, ready, _, _, wanted, _, partial = native.start_counts()
  if partial then
    return ready <= 1 and 'Start alone' or ('Start (' .. ready .. ' of ' .. wanted .. ')')
  end
  return 'Start the game'
end
function native.start_line()
  if lobby.start_pending() then
    return 'Starting the game: every player loads it in a few seconds.'
  end
  if lobby.start_question() then
    return lobby.START_QUESTION
  end
  local joined, _, _, _, _, empty, partial = native.start_counts()
  if partial then
    return empty .. ' empty slot' .. (empty == 1 and ' stays' or 's stay') .. ' parked for this session and cannot join once it runs.'
  end
  local refused = lobby.start_refused_at
  if refused and now() - refused < lobby.START_REFUSED_S and lobby.state.can_start ~= true then
    if joined <= 1 then
      return 'Not yet: wait for at least one other player to join. ' .. game_status()
    end
    return 'Not yet: every player must be ready first. ' .. game_status()
  end
  return ''
end

-- The error view ------------------------------------------------------------------------------------------------------
-- error, nohelper: what happened and what to do, in X4's warning colours, and no form under it.


local function error_lines()
  local out = {}
  for _, text in ipairs(type(lobby.state.lines) == 'table' and lobby.state.lines or {}) do
    text = tostring(text)
    if text ~= '' and text ~= 'Cancel to go back.' then
      out[#out + 1] = plain(text)
    end
  end
  return out
end

-- What Try again sends: the page's own last host or join request, else the one the launcher made by itself and failed
-- (the state's retry: the round after a Resync joins without the page; row 88, 9 Dec: no Try again was offered then).
function native.retry_request()   -- (a field: the main chunk is at Lua's 200 locals)
  if lobby.last_request then
    return lobby.last_request
  end
  local retry = lobby.state and lobby.state.retry
  if type(retry) == 'string' and RETRIED[retry:match('^[A-Z]+') or ''] then
    return retry
  end
  return nil
end

local function try_again()
  local again = native.retry_request()
  if again and free() then
    request(again)
  end
end

function native.error_view(options, frame, head)
  local helperless = phase() == 'nohelper'
  local lines = error_lines()
  local title = (lines[1] or 'Something went wrong.'):gsub(':$', '')
  local row = head:addRow(false, {fixed = true})
  UI.text(row, 2, 4, '', 'status')   -- the status line's place: the notice says it all
  row = head:addRow(false, {})
  UI.icon(row, 1, 'workshop_error', helperless and 'icon_warning' or 'icon_error')
  UI.text(row, 2, 4, title, 'title', {color = helperless and 'text_warning' or 'text_error'})
  for index = 2, #lines do
    row = head:addRow(false, {})
    UI.text(row, 2, 4, lines[index], 'body')
  end
  local ask = lobby.mods_ask()
  if ask and lobby.ask_cannot(ask) then   -- mods that no press brings: which, and what to do
    row = head:addRow(false, {})
    UI.text(row, 2, 4, lobby.ask_cannot(ask), 'body')
  end
  UI.line(head, 5, 2)
  row = head_row(head, {id = 'x4lan_lobby_actions'}, {})
  if helperless then
    UI.button(row, 4, 2, 'Try again', function()
      if lobby.reset_misses then
        lobby.reset_misses()
      end
    end, true, 'Look for the multiplayer helper again', action_error('x4lan_lobby_retry'))
    return
  end
  UI.button(row, 3, 1, 'Back', function()
    request('CANCEL')
  end, true, 'Back to the Multiplayer page', action_error('x4lan_lobby_cancel'))
  if native.retry_request() then
    UI.button(row, 4, 2, 'Try again', try_again, true, 'Send the same host or join request once more',
      action_error('x4lan_lobby_retry'))
  end
  local get = lobby.state.mods_get   -- a join stopped for the game's mods (mods.py): Steam can get its Workshop items
  if type(get) == 'table' then
    if type(get.text) == 'string' and get.text ~= '' then
      row = head:addRow(false, {})
      UI.text(row, 2, 4, get.text, 'body')
    end
    if type(get.items) == 'table' and #get.items > 0 and get.page then   -- Steam refused it, or X4's sync did not bring it: the
      row = head_row(head, {id = 'x4lan_lobby_getmods'}, {})             -- one step left is the player's own. (No button here takes
      UI.button(row, 4, 2, 'Open its Workshop page', function()          -- several mods with one press: Try again asks for each.)
        request('MODPAGE')
      end, true, 'Steam shows ' .. tostring(get.page) .. ': press Subscribe there', action_error('x4lan_lobby_modpage'))
    end
  end
  if lobby_config.netplay and PIPE then   -- the Steam helper's log, in Explorer
    row = head_row(head, {id = 'x4lan_lobby_openlog'}, {})
    UI.button(row, 4, 2, 'Open log folder', function()
      request('OPENLOG')
    end, true, "Show the mod's log in Explorer: " .. log_place(),
      action_error('x4lan_lobby_openlog'))
  end
  if lobby_config.netplay then   -- a failed host or join: Send report is offered at once
    head:addEmptyRow(UI.SECTION / 2)
    UI.report_section(head, 5, 2, report_info('error'))
  end
end

-- The restart notice --------------------------------------------------------------------------------------------------

do   -- the restart notice: their locals end with the block (the chunk is at LuaJIT's 200 locals)
local function quit_left()
  if not lobby.quit_at or not lobby.quit_total then
    return nil
  end
  return math.max(0, lobby.quit_at - now()) / lobby.quit_total
end

-- A restart notice with Restart now and Cancel (state.restart_cancel, the Steam helper's host, join, continue and
-- 'alone' notices): RESTART_TITLES by state.restart_for, the helper's lines, the seconds left, the two buttons.
local RESTART_TITLES = {host = 'X4 restarts to host the game', join = 'X4 restarts to join the game',
  continue = 'X4 restarts to continue the game', alone = 'X4 restarts to host the game',
  profile = 'X4 restarts into its multiplayer profile'}
local RESTART_PROFILE = 'Your single-player game is not affected: your own profile, saves and settings stay as they are.'
native.RESTART_TITLES = RESTART_TITLES
native.RESTART_PROFILE = RESTART_PROFILE

local function restart_cancellable()
  return phase() == 'restart' and lobby.state.restart_cancel == true
end

local function seconds_left()
  if not lobby.quit_at then
    return nil
  end
  return math.max(0, math.ceil(lobby.quit_at - now()))
end

local function countdown_text()
  local left = seconds_left()
  if not left then
    return 'X4 restarts now.'
  end
  return 'X4 restarts in ' .. whole(left) .. ' s.'
end
native.countdown_text = countdown_text
lobby.countdown_text = countdown_text

-- Restart now: X4 quits at the next frame (the helper waits for it to close). Cancel: no restart, back to the page.
local function restart_now()
  if lobby.quit_at then
    note('RESTART now (the player)')
    lobby.quit_at = now()
  end
end

local function restart_cancel()
  if lobby.second_click('CANCEL') then   -- the Host / Join / Continue press that brought this notice, clicked twice
    return
  end
  note('RESTART cancelled (the player): X4 stays')
  lobby.quit_at = nil
  lobby.quit_total = nil
  request('CANCEL')
end
lobby.restart_now = restart_now
lobby.restart_cancel = restart_cancel

function native.restart_view(options, frame, head)
  local row = head:addRow(false, {fixed = true})
  UI.text(row, 2, 4, '', 'status')
  local choice = restart_cancellable()
  local card = {bgColor = UI.color('optionsmenu_cell_background')}
  row = head:addRow(false, card)
  UI.text(row, 2, 4, choice and (RESTART_TITLES[lobby.state.restart_for] or 'X4 restarts into the game')
    or 'X4 restarts into the game', 'title')
  for _, text in ipairs(error_lines()) do
    row = head:addRow(false, card)
    UI.text(row, 2, 4, text, 'body')
  end
  row = head:addRow(false, card)
  UI.text(row, 2, 4, choice and RESTART_PROFILE or 'Your own profile and saves are not touched.', 'info')
  if choice then
    row = head:addRow(false, card)
    UI.text(row, 2, 4, countdown_text, 'strong')
  end
  row = head:addRow(false, card)
  UI.bar(row, 2, 4, quit_left)
  if not choice then
    return
  end
  UI.spacer(head, 6)
  UI.line(head, 5, 2)
  UI.spacer(head, 4)
  row = head_row(head, {id = 'x4lan_lobby_restartnow'}, {})
  UI.button(row, 3, 1, 'Cancel', restart_cancel, true, 'No restart: back to the Multiplayer page',
    action_error('x4lan_lobby_cancel'))
  UI.button(row, 4, 2, 'Restart now', restart_now, true, 'X4 closes at once and comes back in its multiplayer profile',
    action_error('x4lan_lobby_restartnow'), 'text_positive')
end
end

-- The start choice of a drop-in join ----------------------------------------------------------------------------------
-- choosing (state.choices, state.slot): the starts in X4's own list (the head, so the arrow keys move through it as on
-- X4's New game page), the selected one's picture and text beside it (function cells reading menu.selectedOption).

function native.choosing_view(options, frame, head)
  local slot = tonumber(lobby.state.slot)
  status_row(head, 'A running game: choose where you start.' .. (slot and (' You join as player ' .. whole(slot) .. '.') or ''))
  local list, total = choices()
  local list_y = body_y(head)
  UI.section(head, 5, 'Starts', nil, 2)
  local any_module = false
  for _, choice in ipairs(list) do
    local id = 'x4lan_lobby_choice' .. string.format('%d', choice.index)
    local row = head_row(head, {id = id, choice = choice.index, gamestart = choice.gamestart, label = choice.label})
    if choice.index == 0 then
      UI.icon(row, 1, 'menu_recommended', nil, CHOICE_TIP_HOST)
    end
    UI.text(row, 2, 1, choice.label, 'label', nil, choice.index == 0 and CHOICE_TIP_HOST or CHOICE_TIP)
    UI.button(row, 3, 3, 'Start here', function()
      pick_start(choice.index)
    end, choosing(), choice.index == 0 and CHOICE_TIP_HOST or CHOICE_TIP, action_error(id))
    any_module = any_module or start_module(choice.gamestart) ~= nil
  end
  if total > #list then
    local row = head:addRow(false, {})
    UI.text(row, 2, 4, 'and ' .. (total - #list) .. ' more', 'inactive')
  end
  UI.line(head, 5, 2)
  local row = head_row(head, {id = 'x4lan_lobby_cancel'}, {})
  UI.button(row, 4, 2, 'Cancel', function()
    request('CANCEL')
  end, true, 'Do not join: back to the Multiplayer page', action_error('x4lan_lobby_cancel'))
  if not any_module then
    return
  end
  -- the selected start's picture and text (the row X4's menu has selected: options.selectedOption)
  widen(options, frame)
  local geometry = options.table
  local right_x = geometry.x + geometry.width + Helper.borderSize
  local right_width = (tonumber(geometry.widthExtraWide) or math.floor(geometry.width * 1.6)) - geometry.width - Helper.borderSize
  local info_table = body_table(frame, 1, right_x, list_y, right_width, geometry.y + geometry.height - list_y, 0)
  local function selected()
    local data = options.selectedOption
    local start = type(data) == 'table' and data.gamestart and start_module(data.gamestart) or nil
    return data, start
  end
  row = info_table:addRow(false, {bgColor = UI.color('optionsmenu_cell_background')})
  row[1]:createIcon(function()
    local _, start = selected()
    return start and start.image or 'gamestart_default'
  end, {width = right_width, height = math.floor(right_width * 9 / 16), scaling = false})
  row = info_table:addRow(false, {bgColor = UI.color('optionsmenu_cell_background')})
  UI.text(row, 1, 1, function()
    local data, start = selected()
    return start and tostring(start.name or '') or (type(data) == 'table' and tostring(data.label or '') or '')
  end, 'strong')
  row = info_table:addRow(false, {bgColor = UI.color('optionsmenu_cell_background')})
  UI.text(row, 1, 1, function()
    local data, start = selected()
    local text = start and tostring(start.description or '') or ''
    if type(data) == 'table' and data.choice == 0 then
      return CHOICE_TIP_HOST .. '.'
    end
    return (text ~= '' and (text .. '\n\n') or '') .. 'Your ship is made in the running game when you join; the others play on.'
  end, 'info')
end

-- The page during a game in the start menu (x4ls lobby --page-preview, phase preview_session, no launcher sends it): the
-- probe's page as UI.session_page draws it in a session, from the state, to see it in X4. state.view: 'stats' or 'report';
-- state.sync, state.resync, state.companies, state.receivers, state.colors: what the probe would know.
function native.preview_session_view(options, frame, head)
  local state = lobby.state
  local amount = state.amount or ''
  UI.MAP_MARKER = type(state.marker) == 'string' and state.marker or 'square'   -- (to see X4's marks side by side)
  UI.session_page(head, {options = options, view = state.view, slot = tonumber(state.slot) or 2, clients = tonumber(state.clients) or 2,
    mods = function() return state.mods end, left = state.left == true, hosts = state.hosts == true, lobby = state, confirming = state.confirming == true,
    active = function() return state.left ~= true end, minutes = function() return '12:34' end,
    copy = function() request('COPY') end, copied = function() return false end, kick = state.hosts == true and function() end or nil,
    let_in = state.hosts == true and function() end or nil,
    confirm = function() end, leave = function() end, open = function() end, back = function() end, copy_text = function() end,
    color = function(slot) return type(state.colors) == 'table' and state.colors[slot] or nil end,
    company = function(slot) return type(state.companies) == 'table' and state.companies[slot] or nil end,
    slow = function(slot) return slot == tonumber(state.slow) end,
    resync = {host = state.hosts == true, state = function() return type(state.resync) == 'table' and state.resync or {} end,
      left = function() return type(state.resync) == 'table' and state.resync.left or nil end, start = function() end},
    restart = {host = state.hosts == true, state = function() return {} end, start = function() end},
    map = function() return type(state.map) == 'table' and state.map or nil, 'off' end, step_ms = function(slot) return type(state.step_ms) == 'table' and state.step_ms[slot] or nil end,
    sync = {lines = function() return type(state.sync) == 'table' and state.sync or {} end, toggle = function() end,
      address = function() return '203.0.113.77:47000' end, address_shown = function() return false end, show_address = function() end},
    transfer = {own = function() return type(state.receivers) == 'table' end, receivers = function() return state.receivers end, stations = true,
      to = function() end, set_to = function() end, amount = function() return amount end, set_amount = function(text) amount = text end,
      balance = function() return 1250000 end, send = function() end},
    report = {send = function() end, note = function() return '' end, set_note = function() end, typing = function() end}})
end

local VIEWS = {idle = 'start', browsing = 'start', starting = 'start', preparing = 'progress', joining = 'progress',
  loading = 'progress', session = 'progress', hosting = 'game', joined = 'game', waiting = 'game', error = 'error',
  nohelper = 'error', restart = 'restart', choosing = 'choosing', preview_session = 'preview_session'}
native.VIEWS = VIEWS

-- Whether the views can be drawn here: X4's frame of the page with its table (the head), Helper, the menu's geometry.
local function native_ready(options, head)
  local frame = options.optionsFrame
  local geometry = options.table
  return lobby_config.netplay == true and not lobby.native_off and type(frame) == 'table'
    and type(frame.addTable) == 'function' and type(frame.properties) == 'table' and type(head) == 'table'
    and type(head.addRow) == 'function' and type(head.properties) == 'table' and type(Helper) == 'table'
    and type(Helper.scaleY) == 'function' and type(geometry) == 'table' and tonumber(geometry.x) ~= nil
    and tonumber(geometry.width) ~= nil and tonumber(geometry.height) ~= nil
end

-- The view of the phase into X4's page; false when the rows are drawn instead. A view that fails is not tried again:
-- the page is drawn again at the next frame, with the rows (one DRAW_FALLBACK row in the log).
local function draw_native(options, head)
  if not native_ready(options, head) then
    return false
  end
  lobby.body = nil
  local named = VIEWS[phase()] or 'start'
  if named == 'progress' and lobby.mods_ask() then
    named = 'mods'
  end
  local view = native[((lobby.screen == 'host' or lobby.screen == 'settings') and lobby.screen or named) .. '_view']
  UI.sizes(head)
  local ok, why = pcall(view, options, options.optionsFrame, head)
  if not ok then
    lobby.native_off = true
    lobby.redraw_next = true
    note('DRAW_FALLBACK ' .. tostring(why))
  end
  return true
end
lobby.draw_native = draw_native

-- X4's own Extensions page in X4 Online's X4: its On/Off on an official pack counts for the next new game hosted here (the
-- launcher reads what X4 wrote: dlcs.py), and one sentence of ours above X4's own says so, and why a saved game may show
-- another list. X4 asks its menu for that text at every draw. Not in a Steam-started X4 (PIPE): that page is the player's own.
lobby.EXTENSIONS_TEXT = UI.NAME .. ': a DLC pack turned on or off here counts for the next NEW game you host, after X4 was '
  .. 'started again. A saved game keeps the packs it was made with.'
function lobby.extensions_page(options)
  local stock = options.warningExtensions
  if PIPE or lobby_config.netplay ~= true or type(stock) ~= 'function' then
    return
  end
  options.warningExtensions = function(...)
    local text = stock(...)
    return type(text) == 'string' and (lobby.EXTENSIONS_TEXT .. '\n\n' .. text) or text
  end
end

lobby.settings_entry = {id = PAGE .. '_settings', name = 'Multiplayer', submenu = PAGE .. '_settings'}
lobby.single_entry = {id = 'x4lan_single', name = 'Single-player: your own X4', callback = function()
  if free() then
    request('SINGLEPLAYER')
  end
end}
local function install(options)
  local rows = page_rows()
  -- lobby.title: the entry's name (a playtest kit's menu says so, so a PC with it and an X4 Online install shows two
  -- rows that can be told apart)
  local title = type(lobby_config.title) == 'string' and lobby_config.title ~= '' and lobby_config.title or 'Multiplayer'
  local entry = {id = PAGE, name = title, submenu = PAGE, mouseOverText = 'Host or join a multiplayer game'}
  local stock_row = options.displayOption
  local stock_draw = options.displayOptions
  local stock_handle = options.submenuHandler
  options.displayOption = function(ftable, option, ...)
    if lobby.drawing then   -- the stock page's rows: ours instead, once
      if not lobby.drawn then
        lobby.drawn = true
        if not draw_native(options, ftable) then
          draw_rows(stock_row, ftable, ...)
        end
      end
      return
    end
    local main = options.currentOption == 'main' and options.isStartmenu
    if main and type(option) == 'table' and option.id == 'settings' then
      pcall(stock_row, ftable, entry, ...)
      if lobby_config.single then   -- X4 that Steam's Play started through X4 Online: the player's own game, one press away
        pcall(stock_row, ftable, lobby.single_entry, ...)
      end
    end
    if options.currentOption == 'settings' and options.isStartmenu and lobby_config.netplay and not lobby.native_off
        and type(option) == 'table' and option.id == 'privacy' then
      pcall(stock_row, ftable, lobby.settings_entry, ...)
    end
    return stock_row(ftable, option, ...)
  end
  options.displayOptions = function(parameter, ...)
    if not lobby.PAGES[parameter] then
      return stock_draw(parameter, ...)
    end
    parameter, lobby.screen = lobby.native.screen_of(parameter)
    lobby.drawing = true
    lobby.drawn = false
    lobby.editing = false   -- a new page has no active edit box
    lobby.stale = false
    local ok, why = pcall(stock_draw, 'multiplayer', ...)
    lobby.drawing = false
    options.currentOption = parameter   -- a refresh draws this page again
    if not ok then
      note('DRAW_ERROR ' .. tostring(why))
    elseif not lobby.drawn then
      note('DRAW_EMPTY the menu drew no row of the multiplayer page')
    end
    note('PAGE phase=' .. tostring(lobby.state.phase) .. (lobby.screen ~= 'page' and ' screen=' .. tostring(lobby.screen) or ''))   -- the page was drawn (opened, or refreshed for a new state)
  end
  options.submenuHandler = function(parameter, ...)
    if lobby.PAGES[parameter] then
      return options.displayOptions(parameter)
    end
    if parameter == nil and page_open() then   -- Back from the page to a nameless entry (show_once)
      note('BACK_UNNAMED the page was left to an entry with no page name: as from a first page')
      if options.isStartmenu then
        return stock_handle('main', ...)
      end
      if type(options.closeMenu) == 'function' then
        return options.closeMenu('back')
      end
    end
    return stock_handle(parameter, ...)
  end
  local stock_window = options.createContextMenuUserQuestion
  options.createContextMenuUserQuestion = function(frame, ...)
    if lobby.native.window_open() then
      return lobby.native.join_window(frame)
    end
    return stock_window(frame, ...)
  end
  lobby.extensions_page(options)
  lobby.options = options
  lobby.installed = true
  note('MENU_INSTALLED rows=' .. #rows)
end

-- X4's "Modified game detected" notice at the start menu: in the launcher's X4 this is the disposable multiplayer
-- profile, where it says nothing new and costs a click at every start. In a Steam-started X4 (PIPE) it is the player's
-- own game and the notice is theirs to read: left alone.
local function close_modified_notice(options)
  if (PIPE and not lobby_config.preview) or options.contextMenuMode ~= 'modified' then
    return
  end
  if type(__CORE_DETAILMONITOR_USERQUESTION) == 'table' then
    __CORE_DETAILMONITOR_USERQUESTION['modified'] = true
  end
  local closed = type(options.closeContextMenu) == 'function' and pcall(options.closeContextMenu)
  options.contextMenuMode = nil
  note('MODIFIED_NOTICE closed=' .. tostring(closed))
end

local function find_options_menu()
  if type(Menus) ~= 'table' then
    return nil
  end
  local found
  for _, menu in ipairs(Menus) do
    if type(menu) == 'table' and menu.name == 'OptionsMenu' then
      found = menu
    end
  end
  return found
end

local function try_install()
  if lobby.installed or lobby.tries >= INSTALL_TRIES then
    return
  end
  lobby.tries = lobby.tries + 1
  local options = find_options_menu()
  if not options then
    return
  end
  lobby.tries = INSTALL_TRIES   -- one attempt once the menu is there
  local functions = type(options.displayOption) == 'function' and type(options.displayOptions) == 'function'
    and type(options.submenuHandler) == 'function'
  if not functions then
    note('MENU_REFUSED why=no_menu_functions')
    return
  end
  install(options)
  -- X4's start-menu notice at this start (the 2 Dec 2026 hotfix's privacy notice: 'privacypolicy'; X4 shows it until
  -- its OK). A test of it (lobby.privacy_ok, X4LS_TEST_PRIVACY_OK=1) presses that OK as a person would.
  note('START_NOTICE mode=' .. tostring(options.contextMenuMode))
  if lobby_config.privacy_ok and options.contextMenuMode == 'privacypolicy' and type(options.buttonPrivacyPolicyOK) == 'function' then
    local pressed = pcall(options.buttonPrivacyPolicyOK)
    note('PRIVACY_NOTICE ok_pressed=' .. tostring(pressed) .. ' mode=' .. tostring(options.contextMenuMode))
  end
  close_modified_notice(options)
end

-- Polling ----------------------------------------------------------------------------------------------------------------

local polls = 0
local read_failed = false
local misses = 0
local NOHELPER_MISSES = 3   -- unanswered pipe reads before the page says the helper is missing

local function state_chunk()
  if not PIPE then
    return chunk_of('lobby/state.lua')
  end
  local ok, chunk, why = pcall(loadfile, PIPE .. 'state')
  if ok and chunk then
    return chunk
  end
  return nil, tostring(ok and why or chunk)
end

local function read_state()
  local chunk, why = state_chunk()
  if not chunk then
    return nil, why
  end
  local ok, state = pcall(chunk)
  if not ok or type(state) ~= 'table' then
    return nil, state
  end
  return state
end

-- Try again on the nohelper notice: the helper is looked for again (NOHELPER_MISSES more reads before the notice).
lobby.reset_misses = function()
  misses = 0
  lobby.state = {phase = 'starting', lines = {'Starting...'}}
  redraw()
end

-- The state could not be read: the launcher may be replacing the file right now, and the next poll reads it.
local function state_missed(why)
  if not read_failed then
    read_failed = true
    note('STATE_UNREAD ' .. tostring(why))
  end
  misses = misses + 1
  if PIPE and misses == NOHELPER_MISSES and lobby.state.phase ~= 'nohelper' then   -- nobody answers the pipe
    local what = lobby_config.netplay and 'the multiplayer helper' or '"X4 Multiplayer Playtest"'
    lobby.state = {phase = 'nohelper', lines = {'The multiplayer helper is not running.',
      'Start ' .. what .. ' from the Windows Start menu, then open this page again.'}}
    redraw()
  end
end

-- The public list once, when the open page first shows the start rows without games (Refresh asks again).
local function first_browse()
  local state = lobby.state
  if not lobby_config.netplay or lobby.browsed or state.phase ~= 'idle' or state.games ~= nil or not page_open() then
    return
  end
  lobby.browsed = true
  request('BROWSE')
end

-- lobby.show (x4ls lobby --show; the Steam helper's lobby always): the page opens by itself once, as if Multiplayer had
-- been chosen. Tried at every poll until it has opened, not only when a new state comes: the options menu may be
-- registered after the first state was read. And on 'session' too, before the session's config replaces the page's:
-- an X4 that starts with the session already installed (a story session's restart for its load order, a first start
-- straight into a join) may read 'session' first, and until 0.25.2 showed X4's plain main menu until the load (3 Dec).
local function show_once(state)
  if not lobby_config.show or lobby.shown or not lobby.installed or state.phase == 'starting' then
    return
  end
  lobby.shown = true
  -- X4's openSubmenu files the page it leaves (currentOption) as the one Back returns to. Before the menu drew a page
  -- currentOption is nil: that entry made Back call X4's submenuHandler with no name (18 Dec, player reports: three
  -- 'Invalid call' rows after the page was closed, and the graphics settings could not be changed after). Then the page
  -- opens the way X4 opens a menu's first page: nothing filed, and Back leads where it leads from any first page.
  local options = lobby.options
  local opener = options.currentOption ~= nil and options.openSubmenu or options.submenuHandler
  local shown, err = pcall(opener, PAGE, PAGE)
  note('SHOW ' .. tostring(shown) .. ' ' .. tostring(err))
end

-- lobby.auto (a test switch of the Steam menu page): 'join' chooses Join once, as if it had been clicked; 'start' the
-- first free start of the running game.
local function auto_once(state)
  if lobby.autoed or state.phase ~= 'idle' then
    return
  end
  if lobby_config.auto == 'join' then
    lobby.autoed = true
    request('JOIN')
    return
  end
  if lobby_config.auto ~= 'start' or state.game ~= 'running' or not state.joinable or type(state.starts) ~= 'table' then
    return
  end
  for _, start in ipairs(state.starts) do
    local slot = tonumber(start.slot)
    if not start.taken and slot then
      lobby.autoed = true
      request('JOIN' .. slot)
      return
    end
  end
end

local function apply_state(state)
  local changed = state.phase ~= lobby.state.phase
  lobby.state = state
  lobby.firewall_hears(state)
  lobby.native.take_clip()
  local load_in = tonumber(state.load_in)   -- the countdown's start (load_countdown); kept through 'session'
  if (state.phase == 'loading' or state.phase == 'session') and load_in then
    -- 'session' may be the first state with it (a start a few seconds ahead: the 'loading' ones fell between two reads)
    local first = type(state.lines) == 'table' and state.lines[1] and tostring(state.lines[1]) or nil
    lobby.load_line = state.phase == 'loading' and first or lobby.load_line or 'Starting the game...'
    lobby.load_in, lobby.load_got = load_in, now()
  elseif state.phase ~= 'loading' and state.phase ~= 'session' then
    lobby.load_line, lobby.load_in, lobby.load_got = nil, nil, nil
  end
  if changed then
    note('PHASE ' .. tostring(state.phase))
    lobby.start_asked_at, lobby.start_refused_at = nil, nil   -- the host's Start press belongs to its hosting phase
  end
  if state.phase == 'session' and not PIPE then
    pcall(try_install)   -- the menu, if it came this frame: the page shows the join's state until the game loads
    show_once(state)
    start_session()
    return
  end
  -- X4MP_HOST_SAME_X4: this X4 makes the hosted game's session save itself (netlobby.SameX4Capture). ui/config.lua is
  -- the capture's now: its files run here, and its x4ls_autostart starts the new game from this start menu.
  if state.phase == 'capture' and not PIPE then
    show_once(state)
    start_session()
    return
  end
  if state.phase == 'restart' and PIPE and not lobby.quit_at then   -- the page shows why, then X4 closes
    local after = tonumber(state.quit_after) or QUIT_DELAY_S
    lobby.quit_total = math.max(1, math.min(30, after))
    lobby.quit_at = now() + lobby.quit_total
    note('RESTART notice for ' .. after .. ' s, then X4 quits')
  end
  if state.phase == 'idle' or state.phase == 'browsing' then   -- the next progress is a new host or join
    lobby.joining_flow = nil
  end
  show_once(state)
  auto_once(state)
  redraw()
end

-- The DLC packs X4 itself runs with here, told to the launcher once (dlcs.said): HASDLC|<id>,<id>-,... without the ids'
-- common beginning; '-': X4 has the pack and it is switched off; '?': X4 lists it with an error, and nobody knows whether it
-- runs. X4 leaves a pack's folder out when Steam does not name the pack as this account's, and says so in its log alone: the
-- launcher, which sees the folder, let such a player into a game whose save his X4 then refused (29 Dec). The list X4's own Extensions page shows (ego_gameoptions). A change made on that page since the
-- start counts at X4's next start only, so nothing is called switched off then.
lobby.PACK_BYTES = 180
function lobby.tell_packs()
  if lobby.packs_told or not lobby_config.netplay or type(GetExtensionList) ~= 'function' then
    return
  end
  lobby.packs_told = true
  local ok, list = pcall(GetExtensionList)
  if not ok or type(list) ~= 'table' or #list == 0 then   -- (this page is an extension itself: an empty list is none)
    note('PACKS unknown: X4 gave no list of its extensions')
    return
  end
  local asked, changed = true, false
  if type(HaveExtensionSettingsChanged) == 'function' then
    asked, changed = pcall(HaveExtensionSettingsChanged)
  end
  local out = {}
  for _, entry in ipairs(list) do
    local id = type(entry) == 'table' and type(entry.id) == 'string' and entry.id:match('^ego_dlc_([a-z0-9_]+)$')
    if id then
      out[#out + 1] = id .. (entry.error and '?' or entry.enabled == false and asked and not changed and '-' or '')
    end
  end
  table.sort(out)
  local text = table.concat(out, ',')
  if #text > lobby.PACK_BYTES then
    note('PACKS unknown: the list is too long to be told')
    return
  end
  lobby.request('HASDLC|' .. text)
end

local function update()
  if lobby.loaded then
    return
  end
  pcall(try_install)
  polls = polls + 1
  frames_run = frames_run + 1
  if lobby.quit_at and now() >= lobby.quit_at then   -- the helper starts X4 again for the session once this one is gone
    lobby.quit_at = nil
    note('QUIT for the session')
    if type(QuitGame) == 'function' then
      QuitGame()
    end
    return
  end
  -- A redraw held while the player typed, now; or, while the box stays active, once no key came for EDIT_HOLD_S (a
  -- box X4 keeps active must not hold a new list or a new phase back: the public games of 25 Nov never showed while
  -- the code box was active). The typed text stays (the form keeps it).
  if lobby.stale and (not lobby.editing or now() - (lobby.typed_at or 0) >= EDIT_HOLD_S) then
    lobby.stale = false
    lobby.editing = false
    redraw()
  end
  if lobby.under_window and not lobby.native.window_open() then   -- the window closed: the page under it as it is now
    redraw()
  end
  pcall(lobby.native.follow_picks)
  pcall(lobby.native.follow_preview)
  if UI.report_due() then   -- a Send report the launcher did not answer: the button is free again
    lobby.redraw_next = true
  end
  if lobby.redraw_next then   -- the form changed what the page shows (the player counts), or a view failed: drawn again
    lobby.redraw_next = false
    redraw()
  end
  local answer = lobby.answer   -- the helper's state at the end of a spelled request
  if answer then
    lobby.answer = nil
    if answer.stamp ~= lobby.state.stamp then
      apply_state(answer)
      if lobby.loaded then
        return
      end
    end
  end
  if polls % (lobby.previewed and 2 or PIPE and PIPE_POLL_FRAMES or POLL_FRAMES) ~= 0 then   -- a few times a second
    return
  end
  local state, why = read_state()
  if not state then
    state_missed(why)
    return
  end
  misses = 0
  if state.stamp ~= lobby.state.stamp then
    apply_state(state)
    if lobby.loaded then
      return
    end
  end
  show_once(lobby.state)   -- the menu was not there yet when this state came: the page opens now, not at the next one
  pcall(lobby.tell_packs)
  pcall(first_browse)
end
lobby.update = update
SetScript('onUpdate', update)
note('READY files=' .. #(lobby_config.files or {}))
