# Repair of Silver's Multiplayer Mod (a release asset). To run it: right-click this file, 'Run with PowerShell' (Windows
# PowerShell, part of Windows). No Python and no files of the mod are needed. It is a plain script: open it in any text
# editor to read what it does before you run it. It knows every version of the mod, also those that were called X4 Online.
# What it does, for a player whose install or removal of the mod broke (Steam's Play of X4 then says "the system cannot
# find the path specified", or the mod cannot be uninstalled):
#  1. ends the mod's helper (programs of its install folder, or %LOCALAPPDATA%\X4 Online)
#  2. removes a registered version with its own uninstaller (when one is registered)
#  3. closes Steam, gives X4 back its own Play (launch options that start the mod's helper.pyw --steam-play) and
#     takes the mod out of the Steam library, for every Steam user of this PC; a copy of each changed file is kept
#     beside it (*.x4online-repair); then starts Steam again
#  4. when the mod is not installed any more: its leftover shortcuts, its start-with-Windows entry and its
#     Multiplayer menu in X4's extensions folder
# Nothing else of Steam, X4, your profile or your saves is touched.
$ErrorActionPreference = 'Stop'
$savedKit = $null
try { $savedKit = (Get-ItemProperty 'HKCU:\Software\X4 Online\InstallDir' -Name X4Online -ErrorAction SilentlyContinue).X4Online } catch {}
$kit = if ($savedKit -and $savedKit.Trim()) { $savedKit.Trim().TrimEnd('\') } else { Join-Path $env:LOCALAPPDATA 'X4 Online' }
$upgradeCode = '{8D3B6E2A-41C7-4F95-A0E8-6B19C2D74F31}'
$modName = "Silver's Multiplayer Mod"
$names = @($modName, 'X4 Online')   # its name, and the one it had: shortcuts and the entry in Steam may have either
$steamName = '(?i)\x01appname\x00(?:' + (($names | ForEach-Object { [regex]::Escape($_) }) -join '|') + ')\x00'
function Say($text) { Write-Host $text }

function Stop-Kit {
    $k = $kit.ToLower() + '\'
    Get-CimInstance Win32_Process | Where-Object {
        ($_.ProcessId -ne $PID) -and (($_.ExecutablePath -and $_.ExecutablePath.ToLower().StartsWith($k)) -or
        ($_.CommandLine -and $_.CommandLine.ToLower().Contains($k + 'helper.pyw')))
    } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue; Say "ended $($_.Name) ($($_.ProcessId))" }
}

function Get-PackedGuid($guid) {   # Windows Installer's registry spelling of a GUID
    $g = $guid.Trim('{}').Replace('-', '')
    $parts = @($g.Substring(0, 8), $g.Substring(8, 4), $g.Substring(12, 4))
    $out = ($parts | ForEach-Object { -join ($_.ToCharArray()[($_.Length - 1)..0]) }) -join ''
    for ($i = 16; $i -lt 32; $i += 2) { $out += $g[$i + 1] + $g[$i] }
    return $out
}

function Get-UnpackedGuid($packed) {
    $p = $packed
    $a = -join $p.Substring(0, 8).ToCharArray()[7..0]; $b = -join $p.Substring(8, 4).ToCharArray()[3..0]
    $c = -join $p.Substring(12, 4).ToCharArray()[3..0]; $rest = ''
    for ($i = 16; $i -lt 32; $i += 2) { $rest += $p[$i + 1] + $p[$i] }
    return '{' + "$a-$b-$c-$($rest.Substring(0, 4))-$($rest.Substring(4))" + '}'
}

function Get-Products {
    $key = 'HKCU:\Software\Microsoft\Installer\UpgradeCodes\' + (Get-PackedGuid $upgradeCode)
    if (-not (Test-Path $key)) { return @() }
    return @((Get-Item $key).Property | Where-Object { $_ -match '^[0-9A-Fa-f]{32}$' } | ForEach-Object { Get-UnpackedGuid $_ })
}

function Get-SteamRoot {
    try { return (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -Name SteamPath).SteamPath.Replace('/', '\') } catch { return $null }
}

function Test-Steam { return [bool](Get-Process steam -ErrorAction SilentlyContinue) }

# binary KeyValues (shortcuts.vdf): skip one value / one map
function Skip-String([byte[]]$b, [ref]$i) { while ($b[$i.Value] -ne 0) { $i.Value++ }; $i.Value++ }
function Skip-Map([byte[]]$b, [ref]$i) {
    while ($true) {
        $t = $b[$i.Value]; $i.Value++
        if ($t -eq 8) { return }
        Skip-String $b $i
        switch ($t) { 0 { Skip-Map $b $i } 1 { Skip-String $b $i } 2 { $i.Value += 4 } 3 { $i.Value += 4 }
                      7 { $i.Value += 8 } 10 { $i.Value += 8 } default { throw "unknown type $t" } }
    }
}

function Repair-Shortcuts($file) {
    $b = [IO.File]::ReadAllBytes($file)
    $latin = [Text.Encoding]::GetEncoding(28591)
    $head = $latin.GetBytes([char]0 + 'shortcuts' + [char]0)
    if ($b.Length -lt $head.Length -or $latin.GetString($b, 0, $head.Length).ToLower() -ne $latin.GetString($head)) { return $false }
    $i = $head.Length; $kept = @(); $dropped = 0
    while ($b[$i] -ne 8) {
        $start = $i; $i++
        $keyStart = $i; Skip-String $b ([ref]$i); $bodyStart = $i
        Skip-Map $b ([ref]$i)
        $text = $latin.GetString($b, $bodyStart, $i - $bodyStart)
        $isOurs = ($text -match $steamName) -and (
            ($text -match '(?i)\x01exe\x00[^\x00]*\\X4 Online\\') -or
            ($text -match '(?i)\x01launchoptions\x00[^\x00]*helper\.pyw" --play'))
        if ($isOurs) { $dropped++ } else { $kept += , ($b[$bodyStart..($i - 1)]) }
    }
    if ($dropped -eq 0) { return $false }
    $out = New-Object System.Collections.Generic.List[byte]
    $out.AddRange([byte[]]$head)
    for ($n = 0; $n -lt $kept.Count; $n++) {
        $out.Add(0); $out.AddRange($latin.GetBytes("$n")); $out.Add(0); $out.AddRange([byte[]]$kept[$n])
    }
    $out.AddRange([byte[]]$b[$i..($b.Length - 1)])
    Copy-Item -LiteralPath $file -Destination ($file + '.x4online-repair') -Force
    [IO.File]::WriteAllBytes($file, $out.ToArray())
    return $true
}

function Repair-LaunchOptions($file) {
    $text = [IO.File]::ReadAllText($file)
    $pattern = '(?im)^[ \t]*"LaunchOptions"[ \t]+"[^\r\n]*helper\.pyw\\"[ \t]+--steam-play[^\r\n]*"[ \t]*\r?\n'
    if ($text -notmatch $pattern) { return $false }
    Copy-Item -LiteralPath $file -Destination ($file + '.x4online-repair') -Force
    [IO.File]::WriteAllText($file, [regex]::Replace($text, $pattern, ''), (New-Object Text.UTF8Encoding($false)))
    return $true
}

function Get-SteamLeftovers($root) {
    $found = @()
    foreach ($user in Get-ChildItem (Join-Path $root 'userdata') -Directory -ErrorAction SilentlyContinue) {
        $cfg = Join-Path $user.FullName 'config'
        $lc = Join-Path $cfg 'localconfig.vdf'; $sc = Join-Path $cfg 'shortcuts.vdf'
        if ((Test-Path $lc) -and ([IO.File]::ReadAllText($lc) -match '(?i)helper\.pyw\\"[ \t]+--steam-play')) { $found += $lc }
        if ((Test-Path $sc) -and ([Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($sc)) -match $steamName)) { $found += $sc }
    }
    return $found
}

function Get-ChosenFolder {   # the X4 folder the player chose in the mod (repo\.local\launcher-settings.json), or $null
    try { $game = (Get-Content -LiteralPath (Join-Path $kit 'repo\.local\launcher-settings.json') -Raw | ConvertFrom-Json).game } catch { return $null }
    if (($game -is [string]) -and $game.Trim()) { return $game }
    return $null
}

# the window stays open at the end (also after an error) so that you can read what was done
try {
Say "$modName - repair"
$chosen = Get-ChosenFolder   # read before the uninstaller runs: it may take the file away
Stop-Kit
foreach ($code in Get-Products) {
    Say "removing the installed version ($code) ..."
    $p = Start-Process msiexec.exe -ArgumentList @('/x', $code, '/qb') -Wait -PassThru
    Say "  its uninstaller ended with $($p.ExitCode)"
}
Stop-Kit

$root = Get-SteamRoot
if ($root -and (Test-Path $root)) {
    $left = @(Get-SteamLeftovers $root)
    if ($left.Count) {
        $wasRunning = Test-Steam
        if ($wasRunning) {
            Say 'closing Steam (it writes its files again when it exits) ...'
            Start-Process (Join-Path $root 'steam.exe') -ArgumentList '-shutdown'
            $end = (Get-Date).AddSeconds(90)
            while ((Test-Steam) -and (Get-Date) -lt $end) { Start-Sleep -Seconds 1 }
        }
        if (Test-Steam) {
            Say 'Steam did not close. Close it (Steam menu, Exit), then run this again; or in Steam: right-click X4: Foundations,'
            Say "Properties, General, Launch options: clear the line, and remove ""$modName"" (or ""X4 Online"") from the library."
        } else {
            foreach ($file in $left) {
                if ($file -like '*localconfig.vdf') { if (Repair-LaunchOptions $file) { Say "X4's Play is Steam's own again: $file" } }
                else { if (Repair-Shortcuts $file) { Say "the mod left the Steam library: $file" } }
            }
            if ($wasRunning) { Start-Process 'steam://open/main'; Say 'Steam started again' }
        }
    } else { Say 'Steam: nothing of the mod is left' }
    # the mod's record of what it put into Steam: gone from Steam now, so a new install starts with the switch off
    $record = Join-Path $kit 'repo\.local\steam.json'
    if ((-not @(Get-SteamLeftovers $root).Count) -and (Test-Path -LiteralPath $record)) { Remove-Item -LiteralPath $record -Force; Say "removed $record" }
}

if (-not (Test-Path (Join-Path $kit 'python\pythonw.exe'))) {
    $menus = @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))
    foreach ($folder in $menus) {
        foreach ($name in $names) {
            Get-ChildItem -LiteralPath $folder -Filter "*$name*.lnk" -ErrorAction SilentlyContinue | ForEach-Object {
                Remove-Item -LiteralPath $_.FullName -Force; Say "removed the shortcut $($_.FullName)" }
        }
    }
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if ((Get-ItemProperty $run -ErrorAction SilentlyContinue).X4Online) { Remove-ItemProperty $run -Name X4Online; Say 'removed the start-with-Windows entry' }
    $x4s = @()
    if ($root) {
        $libraries = @($root) + @(Select-String -Path (Join-Path $root 'steamapps\libraryfolders.vdf') -Pattern '"path"\s+"([^"]+)"' -ErrorAction SilentlyContinue |
            ForEach-Object { $_.Matches[0].Groups[1].Value.Replace('\\', '\') })
        $x4s += @($libraries | ForEach-Object { Join-Path $_ 'steamapps\common\X4 Foundations' })
    }
    if ($chosen) { $x4s += $chosen }   # an X4 outside Steam's libraries, chosen in the mod ("Choose the X4 folder")
    foreach ($x4 in $x4s) {
        $menu = Join-Path $x4 'extensions\x4online_menu'
        if ((Test-Path (Join-Path $menu 'content.xml')) -and ((Get-Content (Join-Path $menu 'content.xml') -Raw) -match 'id="x4online_menu"')) {
            Remove-Item -LiteralPath $menu -Recurse -Force; Say "removed the mod's menu from $menu" }
    }
}
Say 'done.'
} catch {
    Say "the repair stopped: $_"
} finally {
    Write-Host ''
    Read-Host 'Press Enter to close this window' | Out-Null
}
