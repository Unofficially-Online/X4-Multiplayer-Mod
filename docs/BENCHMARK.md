# Comparing two versions on your PC, while you work

This measures how fast two versions of Silver's Multiplayer Mod run the same save on your PC, while you go on working.

**What it does to your X4:** it starts X4 by itself, without sound and in windows behind your other windows, plays six
games one after the other, and closes X4 after each. Keyboard and mouse stay yours. Your own saves, settings and
your installed version of the mod are not changed.

**Never compare a game in the background with a visible one.** Compare only what one run of this tool measured.

## What you need

- X4: Foundations on Steam, with Steam running.
- Silver's Multiplayer Mod installed.
- This tool: it is in the `repo` folder of a version of the mod that has this page (`docs\BENCHMARK.md`), or in the download
  `X4-Online-benchmark.zip`. Unpack the zip into a folder of its own, for example `C:\x4-benchmark`.
- The installers (`X4-Online-<version>-windows.msi`, older ones without `-windows`) of the two versions you want to compare, from the
  [releases page](https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases). They are only unpacked, not
  installed: your installed copy of the mod stays as it is.
- A multiplayer save. Host a game from your busy save with the mod, save in it, and close it. If the two versions are
  not the same age, make the save with the **older** one: a version may not read a newer one's save.

Nothing else: Python is part of the mod.

## The command

Close X4 and Silver's Multiplayer Mod. Open the Start menu, type `powershell`, press Enter, and paste this. Change the two file names on
the last line first. With the zip, also make the second line say where you unpacked it: `$t = "C:\x4-benchmark"`.

```powershell
$x = "$env:LOCALAPPDATA\X4 Online"
$t = "$x\repo"
& "$x\python\python.exe" "$t\tools\dev\perf_bench.py" versus --background --solo 1 --save newest `
  --a "$HOME\Downloads\X4-Online-0.29.0.2.msi" --b "$HOME\Downloads\X4-Online-0.30.0-windows.msi"
```

If you installed the mod into another folder, put that folder on the first line.

- `--save newest` takes your newest multiplayer save. For another one, give its file: `--save "D:\...\name.xml.gz"`.
- `--solo 1` starts one X4. Leave it out to play both players on this PC: two X4 then run at once, with twice the memory.
- `--minutes 3 --repeats 3` is what you get without them: three games of three minutes for each version.

## How long it takes

Six games. Each one loads your save and then plays three minutes of game time, longer if your PC cannot keep up with the
save. With a load of two minutes that is about half an hour. The first time, X4's data is unpacked once as well.

## While it runs

- X4 takes the front when it reaches its menu and when a load ends. Your window has it back at once. If you type at that
  very moment, a letter can get lost.
- To look at a game, click its window or choose it on the taskbar. While the game is still starting, it goes back behind
  your windows again. After that it stays in front until you click another window.
- Your own work slows the games down. That is why the two versions play in turn (A B, B A, A B): your work meets both. The
  result still says `NOISY` when other programs needed much of the processor. Reading, writing and browsing are fine;
  please do not build, render or play something else meanwhile.
- Windows does not go to sleep and keeps the screen on until the tool ends.
- To stop, press Ctrl+C in the PowerShell window.

## The result

It ends with a small table: steps a second (more is better) and milliseconds a step (less is better), with every single
game in brackets. "Pictures a second" says `n/a`: these games draw one picture for each step, so there is nothing more to
count. "No clear difference" means that the games of one version differ as much from each
other as from the other version's.

The last line names a folder. Please send the files in it: `comparison.md`, `a.json` and `b.json`. They hold the
measurements, the name of the save file, and the names of programs that used much of your processor meanwhile. They hold
no saves, no folder names and no player names.

## Good to know

- A game in the background and a visible one are not compared with each other: the result says so when you try.
- These games have their own X4 folder view (`x4ls-lanes-background` on the drive X4 is on), because Windows remembers
  that they are muted. Your own games keep their sound.
- They play in an X4 profile of their own (folder `45863` in `Documents\Egosoft\X4`, with two players also `45864`).
  Your normal profile and the one Silver's Multiplayer Mod plays in are not used: saves, settings, loadouts and station plans stay.
- The mod sends nothing from these games: no reports, no logs.

## What it leaves on your PC

About 1 GB, all of it yours to delete when no benchmark runs:

- In the tool's folder (`repo` or where you unpacked the zip): `.local\perf-bench` (the unpacked versions, a copy of your
  save, the results) and `.local\x4ls` (X4's unpacked data). In the folder `X4 Online`, the mod's own, keep `.local\x4ls`. An update or
  removal of Silver's Multiplayer Mod does not take these folders away.
- The X4 profiles `45863` and `45864` named above.
- Windows' volume mixer remembers that X4 in the folder of these games is muted. That touches no other X4.
