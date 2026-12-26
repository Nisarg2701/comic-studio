"""Makes the Claude Code and Antigravity plugin for this PC in dist/plugin: the files in plugin/ and where comic.exe is.
    python tools/plugin.py
    claude plugin marketplace add ./dist/plugin
    claude plugin install comic-studio@comic-studio
    agy plugin install ./dist/plugin
"""
import json
import pathlib
import shutil

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "dist" / "plugin"
exe = ROOT / "dist" / "comic.exe"
assert exe.exists(), "run tools/verify.py first"
shutil.copytree(ROOT / "plugin", OUT, dirs_exist_ok=True)
# No data folder here: comic.exe uses the one chosen in the app.
servers = {"mcpServers": {"comic-studio": {"command": exe.as_posix(), "args": ["mcp"]}}}
for name in (".mcp.json", "mcp_config.json"):  # Claude Code, Antigravity
    (OUT / name).write_text(json.dumps(servers, indent=2) + "\n", encoding="utf-8", newline="\n")
print("plugin is ready in dist/plugin")
