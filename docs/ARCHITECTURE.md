# How it is built

Two programs share one body of code in namespace `comic`.

| Folder | What it holds | May touch |
|---|---|---|
| `core/` | stories, scripts, characters, numbering, joining changes, checks, lettering, fonts, drawing, PDF, Superscript | nothing: values in, values out |
| `store/` | reading and saving, locks, backups, versions, pictures, page drawing, exports | the disk |
| `cli/` | the table of commands, the command line, the MCP server | the disk, standard input and output |
| `app/` | the window | the disk, the screen, dialogs, the clipboard |

`comic.main` builds `comic.exe`. `comic.studio.main` builds `ComicStudio.exe`.

## The files are the truth

The window holds nothing that is not in the data folder, apart from the last second of typing. Every save takes the lock, reads the file again, joins the change onto it (`core/merge.blood`, a three way join on ids and fields), keeps a backup, and swaps the new file in whole. The window looks at the time stamps of its open files every 0.7 seconds and takes changes in through the same join, so an agent and a person can work on one story together.

## The window

- `state.blood`: everything the window knows, typing, undo. No disk, no screen, so it is tested without a window.
- `update.blood`: what each click and key does to the state.
- `widgets.blood`: the look, wrapped text and the text editor.
- `draw.blood`: the screens. They read the state and send messages.
- `window.blood`: the loop. Handlers leave jobs in a list; the loop does saving, dialogs, the clipboard and pictures between turns.

Undo keeps the document before and after each step. Undoing joins the step backwards, so an agent's later change elsewhere survives it.

The Agent view does not imitate the command line. It runs the same function `comic.exe` runs and shows the result under the command.

## Pages

`core/letter.blood` decides where balloons go and `store/page.blood` draws the finished page into memory. The window, PNG and PDF all use that one drawing, so what you see is what you export. The page is 1911 by 2560.

## Offline

`package.blood` does not list `.Net`, so code that opens a connection does not compile. The Blood runtime still links Windows' socket library; `tools/audit.py` runs both programs and checks that neither holds a socket.

## Checks

- `python tools/verify.py`: tests, check, lint, both builds.
- `python tools/audit.py`: about 130 hostile inputs against the built program.
- `python tools/drive.py`: clicks, types and takes pictures in the real window.
- `python tools/import_check.py`: compares an imported story with its source, beat by beat.
- `python tools/privacy_check.py`: run before a push. Looks for private words, paths and files in every commit.
