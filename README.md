# Comic Studio

An offline studio for writing comics on Windows. Beats, scripts, lettered pages and character sheets live in one window, as plain files that you and your AI agents can both open. Written in [Blood](https://github.com/anomalyco/blood).

![Lettering a page](docs/images/boards.png)

- **Beats**: write, split, merge, reorder and group the story, with a strip that shows its pace.
- **Script**: pages, panels and balloons made from the beats, with a warning when a balloon is crowded. Every saved version is kept and can be compared.
- **Boards**: the finished page. Put pictures and pencil sketches in panels, write dialogue and place each balloon, tail and sound by hand.
- **Table read, notes and characters**: every line in order, reminders on panels, and sheets with reference photos that know where each character appears.
- **Export**: PDF, PNG, Markdown and Superscript.
- **Human or Agent**: one switch shows any screen as the text an agent reads.

![Writing beats](docs/images/beats.png)
![The same page as an agent sees it](docs/images/agent.png)

It makes no network connections. The story and art in these pictures are samples made for this page.

## Build

You need Windows 10 or 11, Blood 0.0.23, LLVM with Clang, the Microsoft C++ build tools and Windows SDK, and Python with Pillow.

```
python tools/verify.py
```

This runs the tests and writes `dist/ComicStudio.exe` and `dist/comic.exe`. Keep both and the `fonts` folder together. The first build downloads the pinned Blood packages; the finished programs need no network.

## Read more

[Using it](docs/GUIDE.md), [the data folder and commands](docs/FORMAT.md), [how it is built](docs/ARCHITECTURE.md).

MIT licensed. The fonts have their own licences in `fonts/`.
