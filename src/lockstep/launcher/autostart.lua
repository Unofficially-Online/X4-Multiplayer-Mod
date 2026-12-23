-- x4ls autostart (snapshot capture only): from X4's start menu, start one new game.
-- The UI reloads when the new game begins; the start-menu check keeps this from repeating.
local gamestart = X4LAN_CONFIG and X4LAN_CONFIG.x4ls_autostart
if type(gamestart) ~= 'string' or not gamestart:match('^[A-Za-z0-9_]+$') then return end
local ffi = require('ffi')
pcall(ffi.cdef, 'const char* GetGameStartName(void);')
local current = ffi.string(ffi.C.GetGameStartName())
if current ~= 'startmenu' then return end
-- Slot 1's own custom start (customstarts.py): its editor save in this capture profile's customgamestart folder, found
-- in X4's own list of saved custom starts by its file name and imported as X4's editor does before its New Game.
local import = X4LAN_CONFIG.x4ls_autostart_import
if type(import) == 'string' and import:match('^[A-Za-z0-9_]+$') then
  for _, decl in ipairs({'typedef struct { const char* id; const char* name; const char* filename; } CustomGameStartInfo;',
                         'uint32_t GetNumAvailableCustomGameStarts(const char* id);',
                         'uint32_t GetAvailableCustomGameStarts(CustomGameStartInfo* result, uint32_t resultlen, const char* id);',
                         'void ResetCustomGameStart(const char* id);',
                         'void ImportCustomGameStart(const char* id, const char* filename, const char* gamestartid);'}) do
    pcall(ffi.cdef, decl)
  end
  local n = ffi.C.GetNumAvailableCustomGameStarts(gamestart)
  local buf = ffi.new('CustomGameStartInfo[?]', math.max(n, 1))
  n = ffi.C.GetAvailableCustomGameStarts(buf, n, gamestart)
  local found
  for i = 0, n - 1 do
    local filename = ffi.string(buf[i].filename)
    if ffi.string(buf[i].id) == gamestart and filename:find(import, 1, true) then
      found = filename
    end
  end
  if not found then
    DebugError('[X4LAN] X4LS_AUTOSTART ERROR: import ' .. import .. ' not found among ' .. tostring(n) .. ' saved custom starts')
    return
  end
  ffi.C.ResetCustomGameStart(gamestart)
  ffi.C.ImportCustomGameStart(gamestart, found, gamestart)
  DebugError('[X4LAN] X4LS_AUTOSTART imported ' .. found)
end
DebugError('[X4LAN] X4LS_AUTOSTART new game ' .. gamestart)
Helper.addDelayedOneTimeCallbackOnUpdate(function() NewGame(gamestart) end, true, getElapsedTime() + 3)
