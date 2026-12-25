# Plan

One question per screen, one source of data for people and agents.

| Screen | The question it answers | Its main job |
|---|---|---|
| Beats | What happens, in what order? | Write and rearrange beats |
| Script | What is on each page, and does it fit? | Turn beats into pages, panels and balloons; keep versions |
| Boards | How do the pages look side by side? | Panel layouts, spreads, a picture or sketch in each panel |
| Characters | Who is this, and where are they? | Sheet, photos, appearances |
| Compare | What changed between two versions? | Read, then restore |
| Settings | Where is my data, and is it safe? | Folder, backups, agent setup |

Every screen has a Human / Agent switch. Agent shows the exact text that `comic show ...` prints, with the command.

## Look
The idea is the print shop. The ground is press black, pages are real paper, and the process inks carry meaning:
cyan is speech, magenta is sound and warnings, yellow is "you are here". Everything else stays neutral.
Headings are Bahnschrift Condensed, text is Segoe UI, agent text is Cascadia Mono or Consolas; all ship with Windows.

The element only this app has is the **pacing strip**: the whole document as one row of tiny panels, one per beat, inked by what the beat holds. It shows the rhythm at a glance and jumps to any beat.

## Build order
1. Core and storage: model, numbering, Markdown both ways, merge, backups, versions. CLI and MCP on top.
2. Window: shell, Beats with live reload and undo, then Script, Boards, Characters, Compare, Settings.
3. Exports: Markdown, PDF, `.sup`.
4. Audit, offline test, guide.
