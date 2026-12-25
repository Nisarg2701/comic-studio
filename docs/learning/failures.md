# What failed

## Compile errors met on Blood 0.0.23
- `view_escapes` when a slice was kept: `s[a..b]` borrows. Fix: `.clone()` where it is kept, or `let x: str = s[a..b].clone()` first.
- `mut_place_empty` when a field was assigned from another list's element in a loop. Fix: build new values and push them.
- `an open callback failure row cannot be caught here`: a helper taking a closure cannot turn its failures into its own. Fix: take the lock, call a named function with `try`, release, then `r?`.
- `linear_not_consumed` with `TempDir` and `?`. Fix: `MemFs`.
- Capturing closures cannot be bound to a name. Fix: a small function.
- `rejected authority` for the `diff` package (needs C and callbacks). Fix: own comparison.
