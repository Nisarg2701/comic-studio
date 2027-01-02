# Comic Studio

An offline studio for writing comics on Windows. Beats, scripts, lettered pages and character sheets live in one window, as plain files that you and your AI agents can both open. Written in Rust with [egui](https://github.com/emilk/egui).

![Lettering a page](docs/images/boards.png)

- **Beats**: write, split, merge, reorder and group the story, with a strip that shows its pace.
- **Script**: pages, panels and balloons first drafted from the beats and then edited on their own, with a warning when a balloon is crowded. Every saved version is kept and can be compared.
- **Boards**: the finished page. Put pictures and pencil sketches in panels, write dialogue and place each balloon, tail and sound by hand. A sound can pass behind a character, with a cut-out of the figure.
- **Designs**: sounds and balloons beyond the usual look. Press one button on a finished panel to get lettering that suits its action and colours, or shape your own.
- **Table read, notes and characters**: every line in order, reminders on panels, and sheets with reference photos that know where each character appears.
- **Export**: PDF, PNG, print ready JPG and Markdown.
- **Human or Agent**: one switch shows any screen as the text an agent reads.

![Designing a sound](docs/images/designs.png)
![Writing beats](docs/images/beats.png)
![The same page as an agent sees it](docs/images/agent.png)

It makes no network connections. The story and art in these pictures are samples made for this page.

## Build

You need Windows 10 or 11, [Rust](https://rustup.rs) 1.101 or later with the Microsoft C++ build tools, and Python.

```
python tools/verify.py
```

This checks the code, runs the tests and writes `dist/ComicStudio.exe` and `dist/comic.exe`. Keep both and the `fonts` folder together. The first build downloads the pinned Rust packages; the finished programs need no network.

## Read more

[Using it](docs/GUIDE.md), [the data folder and commands](docs/FORMAT.md), [how it is built](docs/ARCHITECTURE.md).

MIT licensed. The fonts have their own licences in `fonts/`.
