# How it is built

Two programs share one library, `comic`.

| Folder | What it holds | May touch |
|---|---|---|
| `src/core/` | stories, scripts, characters, numbering, joining changes, checks, lettering, fonts, drawing, PDF | nothing: values in, values out |
| `src/store/` | reading and saving, locks, backups, versions, pictures, page drawing, exports | the disk |
| `src/cli/` | the table of commands, the command line, the MCP server | the disk, standard input and output |
| `src/app/` | the window | the disk, the screen, dialogs, the clipboard |

`src/bin/comic.rs` builds `comic.exe`. `src/bin/studio.rs` builds `ComicStudio.exe`; `build.rs` gives it its icon.

## The files are the truth

The window holds nothing that is not in the data folder, apart from the last second of typing. Every save takes the lock, reads the file again, joins the change onto it (`core/merge.rs`, a three way join on ids and fields), keeps a backup, and swaps the new file in whole. The window looks at its open files every 0.7 seconds and takes changes in through the same join, so an agent and a person can work on one story together. A story or script that was deleted meanwhile is closed, not written again; unsaved words go into its backup.

Beats and scripts are two documents. A script starts as a copy of the beats and is never tied to them again.

## The window

It uses egui, which draws the whole window again for each frame.

- `state.rs`: everything the window knows, what each click and key does to it, typing, undo. No disk and no screen.
- `jobs.rs`: what needs the disk, a dialog or the clipboard. Screens leave jobs in a list, and they run after the frame.
- `widgets.rs`: the look, the text field, the keys. The window is drawn as a comic page: square panels with gutters, a yellow caption box for where you are, balloons for speech, tilted magenta for sounds.
- `draw.rs`: the screens. They read the state and call it.
- `tests.rs`: the state on its own, then the whole window driven without a screen.

Undo keeps the document before and after each step. Undoing joins the step backwards, so an agent's later change elsewhere survives it.

The Agent view does not imitate the command line. It runs the same function `comic.exe` runs and shows the result under the command.

## Pages

`core/letter.rs` decides where balloons go and `store/page.rs` draws the finished page into memory. The window, PNG and PDF all use that one drawing, so what you see is what you export. The page is 1911 by 2560.

`core/design.rs` holds designs for sounds and balloons: their shapes, and the rules that choose one from a line's words and the colours of the art behind it. No AI is involved. `fit_scene` in `store/page.rs` reads those colours from the page as drawn, for the window and the command line alike.

An effect has two halves: `core/effect.rs` draws shapes such as bolts, shards and cracks, and `core/surface.rs` shades point by point from the distance to the edge of the letters, for fire, smoke, liquids, stone and metal. Both work in units of the letters' height, so the window and the print match.

`core/clean.rs` repairs pictures: it finds and paints out sparkle marks, and letters a glowing band. Its results match OpenCV's Telea inpainting to within a few levels of grey. A repaired panel picture is a new file in `media/`; the old one stays.

## Offline

No networking package is in the build. `tools/audit.py` checks that, then runs both programs and checks that neither holds a socket. Upscayl, for pages for print, is a separate program started only when asked.

## Checks

- `python tools/verify.py`: format, lint, tests, both builds.
- `python tools/audit.py`: about 180 hostile inputs against the built program.
- `python tools/drive.py`: clicks, types and takes pictures in the real window (needs Pillow).
- `python tools/import_check.py`: compares an imported story with its source, beat by beat.
- `python tools/plugin.py`: makes the Claude Code and Antigravity plugin from `plugin/`, pointing at this PC's `comic.exe`.
- `python tools/privacy_check.py`: run before a push. Looks for private words, paths and files in every commit.
