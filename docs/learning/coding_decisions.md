# Coding decisions

## Look: the print shop
Options: warm dark "writer's app"; comic pop art; print shop. Chose print shop: neutral press black, real paper pages, and process inks that each mean one thing (cyan speech, magenta sound and warnings, yellow current). It gives comic feel without decoration. Fonts are ones Windows already has, so nothing is downloaded or bundled.

## Mock in HTML, app in Blood
A static page took minutes and settled layout and colour before writing UI code. Review found: page 1 must sit on the right of its spread, and the speaker column was too wide.

## Flat lists with a `section` or `page` field
Options: beats nested inside sections; one flat ordered list. Flat, because moving a beat is then one changed field, and merging a person's edit with an agent's edit stays simple.

## Own line comparison instead of the `diff` package
`diff` asks for `allow_ffi` and ten callbacks. Comparing two scripts needs about 30 lines.

## One page renderer for preview, PNG and PDF
Options: draw balloons with window primitives and again with PDF operators; one software renderer. One renderer, because three copies of balloon geometry would drift. A 1911 by 2560 page takes about 0.1 s.

## Everything merges
Every save compares three texts: what the edit started from, the edit, and the disk. Lists merge by `id`. Undo is the same merge the other way round, so undoing never removes an agent's work.

## One command table
Command line, help and MCP tools are generated from one text table, so they cannot disagree.

## Two programs
The command line does not link the window packages, so agents get a 3 MB program with no C code in it.
