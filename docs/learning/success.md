# What worked

- **Test window (Blood 0.0.23, Windows 11)**: opens, multi-line editor with wrap, caret, drag selection and accented letters, JPG shown, open and save dialogs, file written. Verified with `tools/drive.py` screenshots and by reading the saved file.
- **Hit testing with real text widths**: `ui.engine.mark_input_last(mut v)` then `ui.engine.take_input_event(mut v)` inside the view; answer with `v.reply` and `v.input_reply`. Verified by dragging a selection across a wrapped line.
- **Packages with C code**: write each `Dep` with its flags in `package.blood`, then `blood pkg lock`. Verified: 10 dependencies locked.
- **Dev build**: `blood build --dev` takes about 9 s for a UI program.
- **Capture a GPU drawn window**: `PrintWindow` with flags 3 returns the real picture, even when the window is covered.
