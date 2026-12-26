"""Attack the built command line with hostile input, and check that nothing can reach a network.

    python tools/audit.py [folder to work in]
Every case must end in a plain refusal: no crash, no hang, no file outside the data folder.
"""
import json
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zipfile
import zlib
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLI = os.path.join(ROOT, "dist", "comic.exe")
work = tempfile.mkdtemp(dir=sys.argv[1] if len(sys.argv) > 1 else None)
data = os.path.join(work, "data")
bad = []


def run(cmd, stdin=None, **args):
    r = subprocess.run([CLI, "--data", data, cmd, "--json", "-"] if stdin is None else [CLI, "--data", data, cmd],
                       input=json.dumps(args).encode() if stdin is None else stdin, capture_output=True, timeout=20)
    try:
        out = json.loads(r.stdout.decode("utf-8", "replace").splitlines()[0])
    except (ValueError, IndexError):
        out = None
    return r.returncode, out


def refuse(label, cmd, **args):
    """The command must say no, politely."""
    try:
        code, out = run(cmd, **args)
    except subprocess.TimeoutExpired:
        bad.append(f"{label}: hung")
        return
    if out is None or code not in (0, 1) or out.get("ok") is not False:
        bad.append(f"{label}: exit {code}, {str(out)[:160]}")


def survive(label, cmd, **args):
    """The command may take it or refuse it, but must not crash or hang."""
    try:
        code, out = run(cmd, **args)
        if out is None or code not in (0, 1):
            bad.append(f"{label}: exit {code}, {str(out)[:160]}")
    except subprocess.TimeoutExpired:
        bad.append(f"{label}: hung")


def write(name, b):
    p = os.path.join(work, name)
    with open(p, "wb") as f:
        f.write(b)
    return p


def png(w, h, raw):
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def sup(name, entries):
    p = os.path.join(work, name)
    with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
        for k, v in entries:
            z.writestr(k, v)
    return p


os.makedirs(data)
assert run("story-new", name="Sample")[1]["ok"]
assert run("beat-add", story="sample", action="One.", lines="MIRA: Hi")[1]["ok"]
assert run("script-new", story="sample", name="Main")[1]["ok"], run("script-new", story="sample", name="Main")
assert run("character-new", name="Mira")[1]["ok"]
before = {os.path.join(d, f) for d, _, fs in os.walk(work) for f in fs}

jobs = []
# 1. Names that try to leave the data folder.
for n in ["../x", "..\\x", "a/../../x", "C:\\x", "/x", "\\\\host\\share", "sample/..", "sample/../..", "con", "nul", "a:b", ".", "..", "", "x\0y", "%2e%2e/x", "sample/main/x", "@../x", "@..\\..\\x"]:
    jobs += [(refuse, f"show {n!r}", "show", dict(doc=n)), (refuse, f"beat-add {n!r}", "beat-add", dict(story=n, action="x")),
             (refuse, f"character-edit {n!r}", "character-edit", dict(character=n, name="x"))]
# 2. Pictures that lie about themselves.
ok = png(4, 4, b"\0" + b"\1" * 12 + (b"\0" + b"\1" * 12) * 3)
pics = {"huge.png": png(60000, 60000, b"\0" * 1000), "zero.png": png(0, 0, b""), "short.png": ok[:40], "empty.png": b"", "text.png": b"hello",
        "bomb.png": png(20000, 20000, b"\0" * 80_000_000), "exe.png": b"MZ" + b"\0" * 500, "head.jpg": b"\xff\xd8\xff\xe0", "svg.png": b"<svg onload=1/>"}
for n, b in pics.items():
    jobs.append((refuse, f"picture {n}", "character-photo", dict(character="mira", file=write(n, b), caption="x")))
random.seed(1)
jpg = None
try:
    import io
    from PIL import Image
    f = io.BytesIO()
    Image.effect_noise((64, 64), 60).convert("RGB").save(f, "JPEG")
    jpg = f.getvalue()
except ImportError:
    pass
for k in range(40):
    src = bytearray(jpg if jpg and k % 2 else ok)
    for _ in range(6):
        src[random.randrange(2, len(src))] = random.randrange(256)
    jobs.append((survive, f"broken picture {k}", "character-photo", dict(character="mira", file=write(f"r{k}.{'jpg' if jpg and k % 2 else 'png'}", bytes(src)), caption="x")))
# 3. Superscript files: escaping names, bombs, nonsense.
for n, e in {"slip.sup": [("../../evil.txt", "x")], "abs.sup": [("C:/evil.txt", "x")], "none.sup": [], "junk.sup": [("script.json", "{{{")],
             "bomb.sup": [("script.json", b"0" * 300_000_000)], "deep.sup": [("script.json", "[" * 200000)]}.items():
    jobs.append((refuse, f"superscript {n}", "script-new", dict(story="sample", name="Bad " + n[:4], file=sup(n, e))))
jobs.append((refuse, "superscript not a zip", "script-new", dict(story="sample", name="Bad", file=write("nozip.sup", b"PK\3\4" + b"\xff" * 200))))
# 4. Text and arguments.
jobs += [(refuse, "missing file", "story-new", dict(name="F", file=os.path.join(work, "nope.md"))), (refuse, "folder as file", "story-new", dict(name="F", file=work)),
         (survive, "long text", "beat-edit", dict(story="sample", beat="1", notes="x" * 2_000_000)), (survive, "strange text", "beat-edit", dict(story="sample", beat="1", action="\u202e\u0000\ud7ff\U0001f600\r\n\t")),
         (refuse, "number out of range", "panel-edit", dict(script="sample/main", panel="99.99", text="x")), (refuse, "huge number", "script-restore", dict(script="sample/main", version="99999999999999999999")),
         (refuse, "negative", "script-restore", dict(script="sample/main", version="-1"))]
for k, v in {"size": "99999999999999999999", "width": "-1", "force": "nan", "letters": "red", "edge": "#ggg", "font": "../x", "shape": "cloud"}.items():
    jobs.append((refuse, f"design {k} {v}", "design-add", {"script": "sample/main", "kind": "sound", "name": "Bad", k: v}))
jobs += [(refuse, "design of no kind", "design-add", dict(script="sample/main", kind="x", name="Bad")), (refuse, "no such design", "line-design", dict(script="sample/main", panel="1.1", line="1", design="../x")),
         (refuse, "scene of no panel", "design-scene", dict(script="sample/main", on="99.99"))]
clean = dict(file=write("clean.png", ok), out=os.path.join(work, "cleaned.png"))
for k, v in {"stars": "1,2", "boxes": "a", "look": "9" * 400, "only": "-1", "grid": "maybe", "out": os.path.join(data, "x.png"), "file": work}.items():
    jobs.append((refuse, f"clean {k}", "picture-clean", {**clean, k: v}))
jobs += [(survive, "clean far away", "picture-clean", {**clean, "stars": "100000,-100000,100000", "boxes": "99999,99999,-99999,-99999"}), (refuse, "too many marks", "picture-clean", {**clean, "stars": "/".join(["1,1,1"] * 101)}),
         (refuse, "clean a panel with no picture", "panel-clean", dict(script="sample/main", panel="1.1")), (refuse, "band of nothing", "picture-band", dict(clean, words=clean["file"], area="5,5,1,1"))]
with ThreadPoolExecutor(6) as pool:
    list(pool.map(lambda j: j[0](j[1], j[2], **j[3]), jobs))

# 5. The MCP server must answer or ignore each line, and stay up.
lines = [b"", b"{", b"[]", b"null", b'{"jsonrpc":"2.0"}', b'{"jsonrpc":"2.0","id":1,"method":"nope"}', b'{"jsonrpc":"2.0","id":2,"method":"tools/call"}',
         b'{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"show","arguments":{"doc":"../../x"}}}',
         b'{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"../show","arguments":[]}}', b"\xff\xfe\x00", b"[" * 100000, b'{"id":' + b"9" * 5000 + b"}",
         b'{"jsonrpc":"2.0","id":99,"method":"tools/list"}']
try:
    r = subprocess.run([CLI, "--data", data, "mcp"], input=b"\n".join(lines) + b"\n", capture_output=True, timeout=20)
    if b'"id":99' not in r.stdout.replace(b" ", b"") or r.returncode:
        bad.append(f"mcp: exit {r.returncode}, {r.stdout[-200:]} {r.stderr[-200:]}")
except subprocess.TimeoutExpired:
    bad.append("mcp: hung")

# 6. Damaged data files are refused and left alone.
p = os.path.join(data, "stories", "sample", "story.json")
good = open(p, "rb").read()
for n, b in {"cut": good[: len(good) // 2], "empty": b"", "wrong": b"[1,2]", "binary": bytes(range(256))}.items():
    write(os.path.join("data", "stories", "sample", "story.json"), b)
    refuse(f"damaged file, {n}", "beat-add", story="sample", action="x")
    if open(p, "rb").read() != b:
        bad.append(f"damaged file, {n}: was overwritten")
write(os.path.join("data", "stories", "sample", "story.json"), good)

# A script whose designs hold nonsense still opens and draws.
p = os.path.join(data, "stories", "sample", "scripts", "main", "draft.json")
good = open(p, "rb").read()
doc = json.loads(good)
wild = dict(size=2**63 - 1, width=-(2**63), force=10**18, angle=10**18, gap=-(10**18), tall=0, grow=10**18, depth=2**62, letters="red", edge="#", fill="#ffffff", shadow="#000000", font="?")
kinds = [("sound", s) for s in ("arc", "wave", "shake", "?")] + [("balloon", s) for s in ("cloud", "burst", "shaky", "whisper", "box", "?")]
doc["designs"] = [dict(wild, id=f"d-{i}", name="x", kind=k, shape=s) for i, (k, s) in enumerate(kinds)]
doc["panels"][0]["lines"] = [dict(who="SFX" if k == "sound" else "MIRA", text="BOOM " * 40, design=f"d-{i}") for i, (k, _) in enumerate(kinds)]
write(p, json.dumps(doc).encode())
survive("wild designs", "export", doc="sample/main", format="png", page="1", out=os.path.join(work, "wild.png"))
if not os.path.exists(os.path.join(work, "wild.png")):
    bad.append("wild designs: the page was not drawn")
write(p, good)

# 7. Nothing was written outside the data folder.
for d, _, fs in os.walk(work):
    for f in fs:
        q = os.path.join(d, f)
        if q not in before and not q.startswith(data) and d != work:
            bad.append(f"stray file: {q}")
for q in (os.path.join(os.path.dirname(work), "evil.txt"), "C:/evil.txt"):
    if os.path.exists(q):
        bad.append(f"escaped: {q}")

# 8. Neither program holds a socket while it runs, and neither is built from a networking package.
cargo = shutil.which("cargo") or os.path.expanduser("~/.cargo/bin/cargo")
tree = subprocess.run([cargo, "tree", "--target", "x86_64-pc-windows-msvc", "-e", "normal", "--prefix", "none"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True).stdout
built = {line.split()[0] for line in tree.splitlines() if line}
for name in {"tokio", "hyper", "reqwest", "ureq", "curl", "socket2", "rustls", "openssl", "native-tls", "webbrowser"} & built:
    bad.append(f"built with the networking package {name}")
running = [subprocess.Popen([CLI, "--data", data, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL),
           subprocess.Popen([os.path.join(ROOT, "dist", "ComicStudio.exe"), "--data", data])]
for _ in range(6):
    time.sleep(0.7)
    held = subprocess.run(["netstat", "-ano"], capture_output=True, text=True).stdout.splitlines()
    for p in running:
        if p.poll() is not None:
            bad.append(f"{p.args[0]} stopped by itself")
        for line in held:
            if line.split()[-1:] == [str(p.pid)]:
                bad.append(f"socket held: {line.strip()}")
for p in running:
    p.kill()
    p.wait()

shutil.rmtree(work)
print(f"{len(jobs) + 5} hostile cases")
print("\n".join(bad) if bad else "ok: every one was refused cleanly, and neither program opened a socket")
sys.exit(bool(bad))
