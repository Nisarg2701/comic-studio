# Coding decisions

## Own text editor component instead of `v.editor`
Options: `v.editor` with `ui.SharedDocument`; a one-line `v.input` per paragraph; our own component on raw input events. `v.editor` has no desktop keyboard path in `ui.app` 0.0.23 (typing never reaches the document). Chose our own: a stack per visual line (selection rectangle, text, caret), about 150 lines, all in Blood.

## Own run loop
`ui.app.run` hides the loop. `ui.app.Runner.open/next/with_window` lets dialogs, image uploads, clipboard and file saves run between turns, outside drawing.

## Offline by construction
No package lists `.Net` in `caps`, so a socket call does not compile. Checked again on the finished program by reading its imports.

## Window tests post messages to one window handle
Options: a desktop automation tool that moves the real mouse; SendInput; posted messages. Posted messages leave the mouse and keyboard free and are repeatable. `tools/drive.py` does it.

## A private word list guards the public repository
The list itself is private, so the checker that reads it can be public. It scans the whole history, not only the latest files.
