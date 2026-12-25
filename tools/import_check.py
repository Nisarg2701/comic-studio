"""Checks an imported storyboard against the Markdown it came from, without using the app's own code.

usage: python tools/import_check.py STORY_JSON SOURCE_MD

Reads both files itself, compares the number of beats, every beat number and every line of text, and
prints only counts, never story text.
"""
import json, re, sys

HEAD = re.compile(r"^([A-Z]{0,2})(\d+)\.(?: (.*))?$")


def source_beats(path):
    beats, sections, now = [], [], None
    for line in open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n").split("\n"):
        m = HEAD.match(line)
        if line.startswith(("## ", "### ")):
            sections.append(line.split(" ", 1)[1])
            now = None
        elif m:
            now = [m[1] + m[2], [m[3] or ""]]
            beats.append(now)
        elif line and now:
            now[1].append(line)
    return beats, sections


def app_beats(path):
    s = json.load(open(path, encoding="utf-8"))
    by_id = {x["id"]: x for x in s["sections"]}
    out, last, now = [], {}, None
    for b in s["beats"]:
        sec = by_id[b["section"]]
        first = b["section"] != now
        now = b["section"]
        n = sec["start"] if first and sec["start"] else last.get(sec["prefix"], 0) + 1
        last[sec["prefix"]] = n
        lines = [b["action"]] if b["action"] else []
        for l in b["lines"]:
            who = l["who"] + (f" ({l['mod']})" if l["mod"] else "")
            lines.append(f"{who}: {l['text']}" if who else l["text"])
        if b["silent"]:
            lines.append("(silent)")
        out.append([f"{sec['prefix']}{n}", lines])
    return out, [x["title"] for x in s["sections"]], s["status"]


want, want_sections = source_beats(sys.argv[2])
got, got_sections, status = app_beats(sys.argv[1])
bad = [w[0] for w, g in zip(want, got) if w != g]
print(f"beats: source {len(want)}, app {len(got)}; first {got[0][0]}, last {got[-1][0]}; status {status}")
print(f"acts and parts: source {len(want_sections)}, app {len(got_sections)}, same titles: {want_sections == got_sections}")
print(f"beats whose number or wording differs: {len(bad)} {bad[:10]}")
sys.exit(0 if len(want) == len(got) and not bad and want_sections == got_sections else 1)
