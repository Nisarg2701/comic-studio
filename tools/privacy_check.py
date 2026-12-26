"""Refuse to publish private material. Checks staged files, tracked files and every commit in history."""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BAD_TYPES = {".sup", ".bak", ".log", ".pdf", ".exe", ".zip", ".env"}
PICTURES = {".png", ".jpg", ".jpeg", ".webp", ".gif"}
PATTERNS = [r"[A-Za-z]:\\+(?:Users|project)\\", r"[A-Za-z0-9._+-]+@(?!users\.noreply\.github\.com|anthropic\.com|example\.)[A-Za-z0-9-]+\.[A-Za-z][A-Za-z.]+",
            r"gh[pousr]_[A-Za-z0-9]{30,}", r"sk-[A-Za-z0-9-]{20,}", r"-----BEGIN [A-Z ]*PRIVATE KEY"]
SELF = "tools/privacy_check.py"


def git(*a):
    return subprocess.run(["git", *a], cwd=ROOT, capture_output=True, check=True).stdout


def main():
    terms_file = ROOT / "private" / "terms.txt"
    if not terms_file.exists():
        sys.exit("private/terms.txt is missing: list the private words first")
    terms = [t for t in terms_file.read_text(encoding="utf-8").splitlines() if t.strip()]
    words = re.compile(r"(?<![a-z0-9])(?:" + "|".join(map(re.escape, terms)) + r")(?![a-z0-9])", re.I)
    rules = [re.compile(p) for p in PATTERNS]
    blobs = {}
    for line in git("rev-list", "--all", "--objects").decode("utf-8", "replace").splitlines():
        sha, _, path = line.partition(" ")
        if path:
            blobs[sha] = path
    for line in git("ls-files", "-s").decode("utf-8", "replace").splitlines():
        meta, path = line.split("\t", 1)
        blobs[meta.split()[1]] = path
    found = []
    for sha, path in blobs.items():
        if git("cat-file", "-t", sha).strip() != b"blob":
            continue
        ext = pathlib.PurePosixPath(path).suffix.lower()
        if ext in BAD_TYPES:
            found.append(f"{path}: file type {ext} must stay private")
        if ext in PICTURES:
            if not path.startswith(("docs/images/", "sample/")):
                found.append(f"{path}: pictures only belong in docs/images or sample")
            continue
        text = git("cat-file", "blob", sha).decode("utf-8", "replace")
        for r in [words] + ([] if path == SELF else rules):
            for m in r.finditer(text):
                found.append(f"{path}:{text.count(chr(10), 0, m.start()) + 1}: {m.group(0)!r} ({sha[:8]})")
    log = git("log", "--all", "--format=%h %an %ae %cn %ce %B").decode("utf-8", "replace")
    for r in [words] + rules:
        found += [f"commit log: {m.group(0)!r}" for m in r.finditer(log)]
    print("\n".join(found) or f"ok: {len(blobs)} files in history and index are clean")
    sys.exit(bool(found))


main()
