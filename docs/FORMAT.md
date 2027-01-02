# The data folder

Everything is plain UTF-8 JSON with a two space indent, plus pictures. Any program may read it. To change it, prefer `comic.exe`: it checks the change, keeps a backup and joins it with what someone else is typing. If you do write a file yourself, write a new file beside it and rename it over the old one, so the app never reads half a file.

```
studio.json                                     order of the stories
stories/STORY/story.json                        a storyboard
stories/STORY/scripts/SCRIPT/draft.json         the working draft of a script
stories/STORY/scripts/SCRIPT/v0001.json         a saved version, never changed again
characters/NAME.json                            a character sheet
designs.json                                    the studio's designs, for every script
media/HASH.jpg, HASH.png                        pictures, named by their content
backups/                                        copies made by the app
backups/story.STORY/TIME deleted/               a deleted storyboard: its beats, scripts and versions, as they were
backups/story.STORY.SCRIPT/TIME deleted/        a deleted script: its draft and versions, as they were
conflicts/                                      words that lost when two writers changed the same place
cache/                                          small copies of photos; safe to delete
.lock                                           held for a moment while anyone writes
```

Folder names are lower case letters, digits and hyphens. In commands a story is `night-tram`, a script `night-tram/main`, a character `@mira`, and the studio's designs `+designs`.

## Rules that hold everywhere

- Every beat, section, page, panel and remark has an `id` that never changes and is never reused. Refer to things by id. Numbers are worked out from the order.
- A missing key means its default. An unknown key is not kept.
- `format` is 1. A later format that old programs cannot read will raise it.
- Positions are whole numbers in thousandths; `size` and `zoom` are percent.

## story.json

| Key | Meaning |
|---|---|
| `format`, `id`, `name`, `title`, `status`, `intro` | `status` is free text, `draft` at first |
| `sections` | acts and parts, in order |
| `beats` | every beat, in order |

**Section**: `id`; `level`, 2 for an act and 3 for a part; `title`; `prefix`, put before its beat numbers (`I` gives I1, I2); `start`, the number its first beat gets, or 0 to count on.

**Beat**: `id`; `section`; `action`; `lines`; `silent`; `notes`, never lettered; `characters`, ids of who is present beyond those named in the text.

**Line**: `who`, the speaker; `mod`, as in `MIRA (off)`; `text`; `place`, only when it was moved by hand; `design`, in scripts only, the id of a design; `behind`, in scripts only, true for a sound that passes behind the panel's cut-out figure, left out when false. `SFX` is a sound, `CAPTION` and `CARD` are boxes, `NOTE` is never lettered. An empty `who` continues the line before.

**Place**: `x`, `y`, the centre inside the panel; `size`; `tail`, one of `auto`, `none`, `point`; `tip_x`, `tip_y` for `point`; `chain`, true to join the balloon before it; `more`, only when a balloon has several tails: the tips of the others as `[x, y]` pairs. `tail` and the tips of `more` are all measured in the panel, so they stay put when the balloon moves. With `tail` `none` there are no tails and `more` is empty.\n\n`line-place` numbers tails from 1, the first being the one `tail` describes. `--tails 200,900/500,950/800,900` sets them all, `--add_tail 500,950` adds, `--remove_tail 2` takes one away, `--tail none` takes all. A program from before `more` drops it when it saves a script, so restart agents that still run the old `comic.exe`.

## draft.json

`format`, `id`, `story`, `name`, `title`, `pages`, `panels`, `remarks`, `designs` when there are any, and `front` and `back`, the lines of an imported file before the first page and after the last.

**Page**: `id`, `title`, `grid`, `rh`, `spread`, `gutter`, `lead`, and `layout`, `book`, `extra` kept from imported files. `grid` is rows of letters, one letter for each panel: `a a b / c c c` puts panel 1 across two thirds of the top row. An empty grid means the usual layout. `rh` is the relative height of each row, `1, 1.5`. `spread` joins the page to the next. `book` holds words with `|` between: `bleed` fills the page with its one panel and no border, `inset` puts the last panel small in the lower right corner and leaves it out of the grid, and others such as `cover` are labels.

**Panel**: `id`; `page`; `shot`; `beats`, ids of the beats it was made from; `text`; `lines`; `image`, a file in `media`; `cutout`, left out when there is none, a PNG in `media` of the picture's foreground figure on a see-through ground, the same pixel size as `image`; `zoom`, `pan_x`, `pan_y` from -1000 to 1000; `sketch`, pencil strokes as `points` x, y, x, y; `reference`, `extra`.

**Behind the figure**: inside a panel with a cut-out the picture is drawn first, then the sounds with `behind`, then the cut-out with the picture's `zoom` and `pan`, then every other sound, balloon and caption. Without a cut-out `behind` does nothing. Another picture, or none, takes the cut-out out. `panel-image --cutout file.png` sets it and `--cutout ""` removes it; `line-edit --line 1 --behind true` sets the switch. A program from before this drops both when it saves a script, so restart a window or agent that still runs an old one.

The script is a copy, not a view: after the first draft nothing done to the beats changes a script, and nothing done to a script changes the beats. `beats` in a panel is only a link back to where it came from.

**Design**: `id`; `name`; `kind`, `sound` or `balloon`; and how it looks. A line whose design is missing has the usual look. `designs.json` holds `format` and `designs` of the same kind for every script. A script that uses one gets its own copy with its own id, so changing a studio design never changes a page.

| Key | Meaning |
|---|---|
| `shape` | sound: `straight`, `arc`, `wave`, `shake`. Balloon: `round`, `cloud`, `burst`, `shaky`, `whisper`, `box`, `electric` |
| `font` | `heavy`, `wide`, `narrow`, `comic`, `hand`, `thin`, `jagged`, `chunky`, `round`, `brush`, `scratchy`, `stencil`, `digital`, `ancient`, `bangers`. `comic` and `bangers` come with the app. From `jagged` to `ancient` they are Office or Windows fonts; a PC without them uses the nearest one it has |
| `effect`, `spark`, `power` | sounds only: `fire`, `blast`, `lightning`, `smoke`, `dust`, `wind`, `water`, `ice`, `drip`, `slime`, `blood`, `crack`, `stone`, `metal`, `neon`, `glow`, `magic`, `dark`, `speed`, `rings`, `echo`, `halftone`, `glitch`, or empty; its colour, empty for the usual; its strength, 10 to 200 percent |
| `fade` | sounds only: the colour at the foot of the letters, with `letters` at the top |
| `letters`, `edge`, `fill`, `shadow` | colours like `#ffcc00`; empty for the usual. `fill` is a balloon's paper, or a burst behind a sound; `shadow` is for sounds |
| `size`, `width`, `force` | percent, 40 to 300; outline, 0 to 30; strength of the shape, -100 to 100 |
| `angle`, `gap`, `tall`, `grow`, `depth` | sounds only: tilt in degrees, space between letters, height in percent, growth from first letter to last, length of the shadow |

**Remark**: `id`; `on`, a page or panel id; `text`; `reply`; `done`.

## Versions and characters

A version is `number`, `name`, `created` in UTC, and the whole `script`.

**Deleting a script**: `script-delete` moves the script's whole folder, the draft and every version, into its backups in one step. If that fails, nothing is deleted. Nothing else changes, and a story without scripts is a normal story. A deletion is never thrown away by itself.
- `restore` with that backup moves the folder back, every version byte for byte, so the backup becomes the script again. If a new script has taken the name, that one goes to the backups whole first. An older backup of the draft can be put back too, and brings the versions of the last deletion with it.
- `info` lists what can come back under `deleted`, with the `doc` and `backup` that `restore` takes.
- A script that was deleted while someone had it open is not made again by their next save. Their unsaved words are joined into the draft in the backup.
- A single saved version cannot be deleted.

**Deleting a storyboard**: `story-delete` moves the story's whole folder, the beats and every script it still has, into its backups in one step, in the same way. The story leaves the order in `studio.json`; characters, media, designs and other stories do not change.
- The order as it was goes along as `order.json`. `restore` puts the story back after the nearest story that stood before it, and takes that file away again. An older backup of the beats can be put back too, and brings the scripts of the last deletion with it.
- `info` lists the story under `deleted`. Scripts deleted earlier are backups of their own: they are listed again, and can come back, once their story is there.
- Its id is not given to a new story, so the backups of two stories never mix.
- An open window closes the story and does not make it again. Unsaved words, in the beats and in the open script, are joined into the backup.

A character is `format`, `id`, `name`, `title`, `aliases`, `intro`, `sections` (`id`, `title`, `text`) and `photos` (`file` in media, `caption`). A character appears in a beat or panel when its id is listed, or when its name or an alias speaks there or stands in the text.

## Commands

```
comic --data FOLDER COMMAND --name value ...
comic --data FOLDER COMMAND --json '{"name": "value"}'
comic help            every command
comic help COMMAND    what it takes
comic mcp             the same commands as MCP tools, over standard input and output
```

Every answer is one line of JSON with `ok`. When `ok` is false, `error` says why and the exit status is 1. Without `--data`, `COMIC_DATA` or the folder chosen in the app is used. `comic show --doc night-tram/main --at 3` prints page 3 as text with ids: the same text as the Agent view.

To letter a finished page: `design-scene --script night-tram/main --on 1`, look at it with `export --format png --page 1`, then adjust with `design-edit`, or give one line another design with `line-design`. `show --at designs` lists them.

When two writers change different fields, both changes stay. When they change the same field, the later save wins, the other words go to `conflicts/`, and the answer names the place in `clashes`.
