---
name: comic-studio
description: Work on the user's comics in Comic Studio. Use for story beats, comic scripts, pages and panels, dialogue, balloons, captions, sound effects (SFX) and their designs, panel art, remarks or notes on a page, script versions and character sheets.
---

# Comic Studio

Use the `comic-studio` MCP tools for every read and change. Never edit the files in the data folder yourself: the tools keep backups and merge with what the user is typing in the window.

## Limits
- **The story is unpublished.** What you read goes to your own AI service, so read only the story, page or character the task needs. Never send story text or art to any other service: no web search with its words, no online image tool, no upload.
- **Do not rewrite the author's story.** Change only what was asked. Offer other ideas in your reply, not in the document.
- **Beats and scripts are separate.** A script may differ from its beats on purpose. Changing one never means changing the other, unless the user asks for both.
- **Dialogue has no dashes.** Use a comma, a full stop or a new balloon.
- Ask before deleting a story part, a page, a character or a picture.
- **Always ask before `story-delete`**, naming the storyboard, its number of beats and the scripts that go with it. It removes them all, with every version. Never use it to tidy up or to start a story again.
- **Always ask before `script-delete`**, naming the script and its number of pages. It removes the draft and every version, so never use it to tidy up or to start a script again. To bring a script or storyboard back, take its `doc` and `backup` from `deleted` in `info` and call `restore`.

## Working
1. `info` lists what there is. `show` with `doc` reads one document; add `at` for a single page, panel or beat. `search` finds words anywhere.
2. Name things by **id** (`p-…`, `q-…`), not by printed number. Numbers change when something moves.
3. Before a large change to a script, save a `script-version`. Versions never change, and `script-restore` brings one back.
4. Remarks are the user's notes on a page or panel. When you finish what one asks, use `remark-edit` with a short `reply` and `done` true.
5. Afterwards, `show` what you changed and run `validate` on that document. If the answer lists `clashes`, tell the user: they typed there at the same time and their words were kept.

## Sounds and balloons
- The usual look is right until a scene is final. Then `design-scene` on that page or panel makes designs from its words, action and the colours of its art, with an effect to match: fire for a blast, lightning for a zap, water, ice, smoke, cracks, slime, magic, glitch and others. All 23 are listed in `design-add`. Lines that already have a design keep it.
- The studio keeps designs that every script can use: `show` with `doc` `+designs`. Look there first for a look the user already has, such as a character's balloon. `line-design` takes its id and gives the script its own copy. `design-keep` saves a script's design to the studio; do it when the user wants to use it again.
- For your own, use `design-add`, then `line-design`. The shape, tilt and colour should come from what makes the sound in that scene, so two different sounds should not share one design.
- A sound can pass behind a character: give the panel a cut-out with `panel-image` `cutout` (a PNG of the foreground figure on a see-through background, the same pixel size as the picture), then `line-edit` with `behind` true on the sound. Balloons and captions always stay in front. Replacing or removing the picture removes the cut-out, and the answer says so: tell the user. Use a cut-out the user gives you; never send the art anywhere to make one.
- Place lines with `line-place`. Keep them off faces and hands, in reading order from the top left, with the tail toward the mouth. A speaker outside the panel gets `off` as the line's `mod`, and no hand aimed tail: its tail then turns inward, the sign for a voice from outside (a thought cloud trails its bubbles to the border instead). `line-place` with `tail` `auto` gives an aimed tail that look back. A line said by several people at once is one balloon with several tails (`tails`, `add_tail`, `remove_tail`), not extra blank lines.
- **Look at the finished page**: `export` with `format` `png`, `page` and an `out` file in a temporary folder, open the picture, and fix what covers the art or runs together.
- **Clean generated art**: `panel-clean` for a picture in a panel, `picture-clean` for a file. Both look in the lower right corner by themselves; use `stars`, `boxes` and `grid` for marks they miss, and `only` to skip a wrong find. Always look at the result.
- **Pages for print**: `export` with `format` `print`, one `page` at a time. Each takes about half a minute. Only the user decides when a page is final.

## Pages
Each panel has one letter in the page's `grid`, such as `a a b / c d d`, with row heights in `rh`. `book` can hold `bleed` (one panel fills the page) or `inset` (the last panel sits small in the lower right corner).
