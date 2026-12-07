# What is not built yet

Bevel95 works as a daily taskbar, but much of the three Windows is still missing. This is the
short list, grouped; the reasons behind what exists are in [decisions.md](decisions.md). Nothing
here is promised, and an issue is the place to say what matters to you.

## The taskbar and Start menu
- The taskbar on the other edges of the screen.
- The notification area by keyboard (Win+B); Windows 2000's pictures in balloons (information,
  warning, error).
- Windows 98's menus sliding open; six of Windows 2000's Start Menu settings.
- Programs that ask where the taskbar is get the hidden Windows taskbar's place, so a few may
  put their pop-ups slightly too high.

## The looks
- 256 colors as a third choice beside True Color and 16 Colors; in 16 Colors a few pictures are
  still converted by rule instead of drawn as the Windows drew them.
- Other languages of Windows than English.

## Folder windows and Explorer
- Thumbnails, Choose Columns, Customize this Folder, the other Explorer bars (Search, Favorites,
  History), Find, Send To, Format, Rename in the tree, dragging folders in the tree.
- The web view's picture preview; Control Panel, Printers, the Recycle Bin and network places
  open Windows' own windows.
- Undo for file operations is being reworked.

## Programs
- More classic programs: Notepad, Paint and others. Today there are Minesweeper, Solitaire and
  the Calculator (with their Help books, whose words are written anew for Bevel95).

## Platforms
- Windows 10 is untried; Windows 7 and 8.1 would need Rust's Windows 7 target and fallbacks for
  a few newer Windows calls.
- Linux: the core (every look, every rule) has no Windows in it by design, but the Windows layers
  would need counterparts there.
