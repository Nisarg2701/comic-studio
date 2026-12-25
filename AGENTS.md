# Comic Studio: rules for agents

An offline comic writing studio for Windows, written in Blood 0.0.23. Machine-specific paths are in `private/local.md`, which is never committed.

## Limits
- **The author's comic project is read only.** Never create, edit, move or delete anything in it. Test on copies.
- **Story and art never leave this PC**: not to GitHub, not to any online service. That covers beats, scripts, versions, character sheets, photos, art, `.sup` files, graph output, backups, and screenshots that show any of them.
- Change nothing outside this repository and the data folder.
- The app is **strictly offline**: no sockets, telemetry, update check, web fonts or online AI. No package may list `.Net` in `caps`.
- Before anything uses the graphics card for rendering or training, follow the graphics card rules named in `private/local.md`.
- Use security-defense skills only on this app on this PC.

## Before every push
Run `python tools/privacy_check.py`. It checks tracked files and the whole history for private terms (`private/terms.txt`), personal paths, email and file types that must stay private. If something private was pushed: make the repository private, remove it from history, and report it.
Tests, docs and README pictures use only the made-up sample story in `sample/`.

## Working
- Smallest version that fully works. Build in slices; commit and push each.
- Read `.claude/skills/blood-craft/SKILL.md` before writing Blood.
- `python tools/verify.py` runs tests, check, lint and build. Look at the real window as well (`tools/drive.py`).
- The CLI is the one place that changes data for agents; the MCP server only calls it. The formats are in `docs/FORMAT.md`.
- Never overwrite a script version. Never lose text being typed.
- Do not rewrite the author's story. Dialogue has no dashes.

## Learning docs
Add to `docs/learning/` as things happen: `coding_decisions.md` (choice, options, why), `success.md` (what worked, how it was verified), `failures.md` (exact error, cause, fix or "unsolved", Blood version). At the end of each phase move verified lessons into the `blood-craft` skill (about 200 lines, detail in `references/`), commit docs and skill together, then reset the three docs to their headings. No story content, personal paths or names in them.
