# What worked

## In-memory file system in tests
`provide { std.sys.MemFs, std.sys.Clock.Live, ... }` runs the real store code, locks included, without touching the disk. Verified: 31 tests in under 2 s.

## An independent import check
`tools/import_check.py` reads the source and the app's file with its own code and compares numbers and wording. Byte for byte equal exports back it up.

## Superscript round trip
Import then export of a real 715 line file gave identical operations.
