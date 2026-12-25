---
name: blood-craft
description: Verified lessons for building desktop apps in Blood 0.0.23 on Windows, from this repository. Read before writing any Blood code here. Adds to the `blood` skill.
---

# Blood craft

Only things checked on Blood 0.0.23, Windows 11. Longer notes are in `references/`.

## Tooling
- LLVM must be on PATH to build. In Git Bash: `export PATH="$PATH:/c/Program Files/LLVM/bin"`.
- Packages with C code: write the `Dep` in `package.blood` with `allow_ffi: true` (and `allow_callbacks`), then `blood pkg lock`. `blood pkg add` refuses them.
- `blood build --dev -o x.exe` is the quick loop (about 9 s for a window).
- Leave `.Net` out of `caps` and a socket call will not compile: that is the offline guarantee.

## Syntax slips
- Variants on one line need commas: `enum Msg { Open, Save }`.
- A capturing closure cannot be bound to a name; pass it straight to a call, or write a small function.
- A float list needs its type: `let m: Vec<f64> = [1.0, 0.0]`; so does a tuple picked by `if`.
- Build entries are symbols, not files: `main` in namespace `comic` is `comic.main`.
- `ui.Color.from_rgb(0xRRGGBB, 1.0)`; `srgb` takes `u8, u8, u8, f32`.

## Ownership in practice
- `s[a..b]`, a trimmed slice and a `for` element all borrow. Write `.clone()` where the value is stored or returned. `split`, `trim` on an owned `str` and `replace` give owned text.
- `Vec.insert` and `Vec.remove` can fail; handle it. `let .Some(x) = (try v.remove(i)).ok() else { .. }` is the short form, and `let _ = (try f()).ok()` is how to ignore a failure without a lint.
- `[("k", s)]` moves `s`; pass `s.clone()` to use it again.
- Non-`Copy` structs get `.clone()` by themselves; `@derive(Clone)` is refused.

## Failures
- `catch` must cover every error of the call; `_ => ?` passes the rest on.
- Lock, do, release: `let l = hold()?; let r = try inner(); l.release(); r?`. A helper cannot catch the failures of a closure it is given.

## JSON
- `@derive(Eq, std.Json)`; a missing key takes the field's default and an unknown key is ignored. `@std.Json(omit_empty)` works on `Option`, not on `bool`.
- `std.json.Value` compares with `==`, and `Object { keys, values }` can be matched to walk it.

## Tests
- `provide { std.sys.MemFs, std.sys.Clock.Live, std.sys.Random.Live, std.sys.SystemEnv, std.sys.SystemProcess }` runs real file code in memory, including locks. `std.sys.Host` already holds `Fs`, so the two cannot be combined.
- `blood-lint.json`: `{"allow": ["rule_name"]}`.

## Pictures and text without a window
`image` decodes JPG and PNG, resamples and encodes. There is no text drawing outside a window: `core/ttf.blood` reads TrueType outlines and `core/raster.blood` fills them, in about 250 lines.

## Window loop with host work
Dialogs, clipboard, uploads and saves must run between turns. Handlers push a job; the loop does it:
```
let r = ui.app.Runner.open<ui.app.Main, Msg>()
defer r.close()
while r.next(mut s, { st, mut sh => sh.window(ui.app.MAIN, "Title", 900.0, 640.0) }, { id, st, mut v => draw(st, mut v) }, { mut st, move m, mut c => on(mut st, move m, mut c) }) {
    for t in std.mem.take(mut s.todo) { /* dialogs, saves */ r.invalidate_all() }
}
```
Provide `ui.WindowHost, ui.desktop.Host.Live, std.sys.Host`. Image upload: `r.with_window(ui.app.MAIN) { mut w => id = .Some(w.upload_image(px, w, h)) }`.

## Text editing
`v.editor` does not receive typing on Windows. Build an editor from a stack per visual line (selection, text, caret) and take events right after the container closes:
```
if ui.engine.mark_input_last(mut v) {
    if ui.engine.take_input_event(mut v) is .Some(ev) { v.reply = .Some(msg); v.input_reply = ui.engine.INPUT_REPLY_SEND }
}
```
There, `v.measure_text` works, so clicks map to characters. An `on_input` closure cannot measure. `ui.edit_key`, `ui.edit_step` and `ui.next_utf8_cluster` give word movement and whole letters. Ctrl arrives as `mods.cmd`.

## Verifying a window
`tools/drive.py app.exe --out DIR click:X,Y type:TEXT key:enter dialog:PATH shot:NAME` posts input to that window only and captures it. Coordinates are at 100% scale.
