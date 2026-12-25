# What failed

- `clang: command not found` (Blood 0.0.23): LLVM's `bin` was not on PATH. Fix: add it for the build command.
- `syntax_error: expected comma, newline or }`: enum variants on one line need commas. Fix: `enum Msg { Open, Save }`.
- `blood pkg add ui` stops with `authority approval required`. Fix: write the `Dep` by hand with `allow_ffi` and `allow_callbacks`, then `blood pkg lock`.
- `ui.Color.srgb` type error: it takes three `u8` and an `f32` alpha. Use `ui.Color.from_rgb(0xRRGGBB, 1.0)`.
- `v.editor` shows text but ignores typing on Windows. Unsolved upstream; own component instead.
- The test driver cannot change the file name in the Save dialog by `WM_SETTEXT` (it can in Open). Unsolved; tests save to the suggested name.
