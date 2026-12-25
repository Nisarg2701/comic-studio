"""Everything a change must pass: tests, type check, lint and a build of both programs. Fails on the first problem."""
import os, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

import finish_exe

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
env = dict(os.environ)
env["PATH"] += os.pathsep + r"C:\Program Files\LLVM\bin" + os.pathsep + os.path.expandvars(r"%LOCALAPPDATA%\Programs\Blood\bin")


def run(name, *cmd):
    r = subprocess.run(["blood.exe", *cmd], cwd=ROOT, env=env, capture_output=True, text=True, encoding="utf-8", shell=False, executable=shutil.which("blood", path=env["PATH"]))
    return name, r.returncode, (r.stdout + r.stderr).strip()


def report(results):
    for name, code, out in results:
        print(f"{name}: {'ok' if code == 0 else 'FAILED'}")
        if code:
            print(out[-6000:])
            sys.exit(1)


os.makedirs(os.path.join(ROOT, "dist", "fonts"), exist_ok=True)
for f in os.listdir(os.path.join(ROOT, "fonts")):
    shutil.copy2(os.path.join(ROOT, "fonts", f), os.path.join(ROOT, "dist", "fonts", f))
report([run("tests", "test")])
report([run("check", "check"), run("lint", "lint")])
builds = [("command line", "comic.main", "dist/comic.exe")]
if os.path.isdir(os.path.join(ROOT, "app")) and os.listdir(os.path.join(ROOT, "app")):
    builds.append(("window", "comic.studio.main", "dist/ComicStudio.exe"))
with ThreadPoolExecutor(2) as pool:
    report(pool.map(lambda b: run(b[0], "--frozen", "build", b[1], "-o", b[2]), builds))
if len(builds) > 1:
    finish_exe.finish(os.path.join(ROOT, "dist", "ComicStudio.exe"))
