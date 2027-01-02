# Using Comic Studio

Start `ComicStudio.exe`. The first time, choose a folder for your stories. Everything saves by itself about a second after you stop typing.

The name at the top left is the open story. Press it to choose another or start a new one; everything under it, from **Beats** to **Versions**, belongs to that story.

To let go of the chosen beat, panel or balloon, click empty space beside it, click its number again, or press Esc. While you are typing, the first Esc only stops the typing. Your words stay either way.

The left and right arrow keys turn the page in Script, Boards and Table read; in Boards up and down do too. While you are typing they move the cursor as usual, so press Esc or click empty space first, or use Ctrl+Page Up and Ctrl+Page Down.

## Beats
Write what happens. Press Tab, or **Add dialogue** on the right, to say who speaks: `MIRA: Hello?`, `SFX: BOOM`, `CAPTION: Later.` Tab moves on, Ctrl+Enter starts the next beat. On the right you can split at the cursor, merge, reorder, say who is present, and start an act or part. The strip at the top shows the pace: taller bars hold more words, blue is speech, pink is sound, yellow is where you are. Click a bar to go there.

## Script
**New script** makes one from the beats, one panel for each and five to a page. From then on the two are separate: change either one freely and the other stays as it is. Move and split panels until the pages turn where you want. A line in pink warns of a crowded balloon (over 25 words) or panel (over 50).

## Boards
This is the finished page.
- Click a panel, then **Add balloon**, and type.
- Hindi and Gujarati can be typed anywhere, alone or beside English. On pages they use the comic font Baloo, which comes with the app, whatever font a design names. Other Indian scripts use the Nirmala font of Windows.
- Drag a balloon to place it. Drag the pink dot to aim its tail.
- For a voice from outside the panel, put `off` after the name: `MIRA (off): Wait.` (`off-screen` and `O.S.` work too). The tail turns inward, a notch in the balloon on the side nearer the border; a thought cloud trails its bubbles to the border instead. Aim the tail by hand (drag the pink dot in the notch) for an ordinary one.
- For a line said by several people at once, choose the balloon and press **Add tail**, then drag each dot to its speaker. With more than one tail the dots are numbered, and **Remove tail 2** takes away just that one. **No tail** and **Reset place** take the added ones too; Ctrl+Z brings them back.
- Use the slider for size, **No tail** for a plain bubble, **Join to last** to link two balloons.
- **Choose picture** puts art in the panel. Drag it to move it and turn the wheel to zoom.
- **Remove sparkles** paints out the small star an image tool leaves in the lower right corner of a picture. Check the result: something pale and star shaped in the art can be taken for one.
- **Pencil** sketches in a panel.
- Pick a panel layout, or type your own: `a a b / c c c`.
- **All pages** shows the book as it opens, page 1 on the right.

## Designs
Sounds and balloons have one usual look until you want more.
- When a panel is finished, press **Design for this scene** in Boards, or **Design this page for its scenes**. A blast gets fire, a zap lightning, a crash cracks, a splash water, a bell rings around it, a rush of air speed lines, slime runs down its letters, a spell shines and a broken signal glitches. A boom in a panel where lightning strikes gets lightning. Colours stand out from the art. A line that says `thinks`, `whispers`, `shouts`, `radio`, `trembling` or `growls` in brackets after the name gets a balloon to match. Calm speech keeps the usual balloon.
- Lines that already have a design keep it. To do one again, choose the line and press **Fit to scene**.
- Under **Look** you can pick any design for the chosen line, from the script or marked **(studio)**, or go back to **Usual**.
- **Designs**, under **Studio**, holds the designs every story and script can use. A script that uses one gets its own copy, so changing it in the studio later leaves finished pages as they are.
- The same screen shows the designs only the open script has. **Save to studio** makes one reusable.
- Make a new design or change the shape, letters, effect, colours, outline, tilt and size, and see it as you go. There are 23 effects: some change the letters themselves (stone, metal, ice, crack, slime, blood), some fill the space around them (blast, smoke, dust, wind, water, magic, dark, echo, halftone) and some do both. **Strength of the effect** makes one calmer or wilder. Changing a script's own design changes every line there that uses it.

It works from the sound's own letters, the words of the panel and the picture's colours. It does not understand what is drawn, so look at the result.

## Table read, Notes, Versions
**Table read** lists every spoken line in order; click one to go to it. **Notes** are reminders on a page or panel, never lettered. **Versions** keeps the script exactly as it is under a name. Click a version to see what changed since. Going back to one saves the draft as a new version first.

## Deleting a script
**Delete script**, at the foot of the right side in Script, asks first and says how many pages the script has. The draft and all its versions go; the beats, characters, designs and other scripts stay as they are. To get it back, open **Settings** and choose it under **Deleted scripts**. It returns with all its versions. Ctrl+Z does not bring back a script.

If an agent deletes the script you have open, the window closes it and tells you. What you had just typed is kept with the script in the backups.

## Deleting a storyboard
**Delete storyboard**, at the foot of the right side in Beats, asks first and says how many beats and scripts go with it. Characters, pictures, designs and other stories stay as they are. To get it back, open **Settings** and choose it under **Deleted storyboards**. It returns to its place in the list with its scripts and all their versions. Ctrl+Z does not bring back a storyboard. As with a script, one that an agent deletes while you have it open is closed, and what you had just typed is kept.

## Characters
A sheet is shown as a page to read: headings, **bold**, lists and tables. Click a text to change it. There it stands as you type it: `**bold**`, `*italic*`, `- ` before each thing in a list, `| Who | Now |` for a table with `|---|---|` under its first row. **On this sheet**, on the right, jumps to a section. Reference photos, and every beat and panel the character appears in, stand beside it.

## Export
Finished pages as PDF or PNG, the script as PDF or Markdown, beats and character sheets as Markdown.

**This page for print** sharpens the lines with [Upscayl](https://upscayl.org), a free app that runs on your own graphics card, and writes a JPG at 300 dots per inch. It takes about half a minute a page and needs Upscayl installed. If graphics jobs take turns on your PC, put the command that starts them in `graphics_gate`, a list, in `comic-settings.json`.

## Human and Agent
The switch at the top right shows any screen as the exact text an agent reads, with the command that prints it. In **Settings**, **Copy MCP settings** gives you what to paste into your agent's settings. What an agent changes appears within about a second, and what you are typing stays.

For Claude Code and Antigravity there is a plugin with the same tools and the working rules. `python tools/plugin.py` makes it in `dist/plugin`:
- Claude Code: `claude plugin marketplace add ./dist/plugin`, then `claude plugin install comic-studio@comic-studio`
- Antigravity: `agy plugin install ./dist/plugin`

## If something goes wrong
Ctrl+Z undoes, also after saving. **Settings** can take you further back.
- **Go back to earlier beats**: before the beats change, the app keeps a copy of them. Each row says when that was, how much it holds and how many beats differ from now. Copies less than ten minutes apart are one row, which is how it was before that stretch of work; **Show every copy** lists them all. Going back keeps a copy of now first, and scripts are not touched.
- **Deleted scripts** and **Deleted storyboards** come back whole.
- The first copy of each day and everything deleted are kept for good.

 If you and an agent change the same words at once, yours stay and the agent's go to the `conflicts` folder.

The program needs no network and never uses one.
