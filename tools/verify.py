"""Everything a change must pass: format, lint, tests and a build of both programs into dist/. Stops at the first problem.
    python tools/verify.py
"""
import os
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
env = dict(os.environ)
env["PATH"] += os.pathsep + os.path.expanduser("~/.cargo/bin")


def cargo(name, *args):
    for _ in range(6):
        r = subprocess.run([shutil.which("cargo", path=env["PATH"]), *args], cwd=ROOT, env=env, capture_output=True, text=True, encoding="utf-8")
        out = r.stdout + r.stderr
        if "LNK1104" not in out:  # Windows still holds the program that ran a moment ago
            break
        time.sleep(3)
    print(f"{name}: {'ok' if r.returncode == 0 else 'FAILED'}")
    if r.returncode:
        sys.exit(out[-6000:])


cargo("format", "fmt", "--check")
cargo("lint", "clippy", "--all-targets", "--locked", "--", "-D", "warnings")
cargo("tests", "test", "--locked")
cargo("build", "build", "--release", "--locked")
os.makedirs(f"{ROOT}/dist/fonts", exist_ok=True)
for f in os.listdir(f"{ROOT}/fonts"):
    shutil.copy2(f"{ROOT}/fonts/{f}", f"{ROOT}/dist/fonts/{f}")
for f in ("comic.exe", "ComicStudio.exe"):
    shutil.copyfile(f"{ROOT}/target/release/{f}", f"{ROOT}/dist/{f}")
print("dist is ready")
