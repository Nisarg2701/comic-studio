"""Drive a real app window for verification: post input to it and capture it.

Input is posted to one window handle, so the mouse and keyboard stay free.
    python tools/drive.py <exe> [--arg A]... --out DIR step [step ...]
Steps: wait:MS  click:X,Y  drag:X1,Y1,X2,Y2  type:TEXT  key:NAME[+shift][+ctrl]  wheel:X,Y,NOTCHES
       shot:NAME  size:W,H  dialog:PATH (fill the open file dialog)
Coordinates are client pixels at 100% scale; they are multiplied by the window's DPI scale.
"""
import argparse
import atexit
import ctypes as C
import ctypes.wintypes as W
import os
import subprocess
import sys
import time

from PIL import Image

u, g = C.WinDLL("user32"), C.WinDLL("gdi32")
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
for f, r, a in [
    ("PostMessageW", W.BOOL, [W.HWND, W.UINT, W.WPARAM, W.LPARAM]),
    ("SendMessageW", C.c_ssize_t, [W.HWND, W.UINT, W.WPARAM, W.LPARAM]),
    ("GetDC", W.HDC, [W.HWND]), ("ReleaseDC", C.c_int, [W.HWND, W.HDC]),
    ("PrintWindow", W.BOOL, [W.HWND, W.HDC, W.UINT]), ("GetDpiForWindow", W.UINT, [W.HWND]),
    ("GetDlgItem", W.HWND, [W.HWND, C.c_int]), ("SetWindowPos", W.BOOL, [W.HWND, W.HWND] + [C.c_int] * 4 + [W.UINT]),
]:
    getattr(u, f).restype, getattr(u, f).argtypes = r, a
for f, r, a in [
    ("CreateCompatibleDC", W.HDC, [W.HDC]), ("CreateCompatibleBitmap", W.HBITMAP, [W.HDC, C.c_int, C.c_int]),
    ("SelectObject", W.HGDIOBJ, [W.HDC, W.HGDIOBJ]), ("DeleteObject", W.BOOL, [W.HGDIOBJ]), ("DeleteDC", W.BOOL, [W.HDC]),
    ("GetDIBits", C.c_int, [W.HDC, W.HBITMAP, W.UINT, W.UINT, C.c_void_p, C.c_void_p, W.UINT]),
]:
    getattr(g, f).restype, getattr(g, f).argtypes = r, a

KEYS = {"enter": 13, "esc": 27, "tab": 9, "back": 8, "del": 46, "left": 37, "up": 38, "right": 39, "down": 40,
        "home": 36, "end": 35, "space": 32, "pgup": 33, "pgdn": 34}
EXT = {46, 37, 38, 39, 40, 36, 35, 33, 34}


def windows(pid):
    found = []

    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(h, _):
        p, r = W.DWORD(), W.RECT()
        u.GetWindowThreadProcessId(W.HWND(h), C.byref(p))
        if p.value == pid and u.IsWindowVisible(W.HWND(h)) and u.GetClientRect(W.HWND(h), C.byref(r)) and r.right:
            c = C.create_unicode_buffer(80)
            u.GetClassNameW(W.HWND(h), c, 80)
            found.append((h, c.value))
        return True
    u.EnumWindows(each, 0)
    return found


def shot(h, path):
    r = W.RECT()
    u.GetClientRect(W.HWND(h), C.byref(r))
    w, ht = r.right, r.bottom
    dc = u.GetDC(h)
    m = g.CreateCompatibleDC(dc)
    b = g.CreateCompatibleBitmap(dc, w, ht)
    g.SelectObject(m, b)
    u.PrintWindow(h, m, 3)  # client area, including GPU composed content
    hdr = (C.c_uint32 * 10)(40, w, C.c_uint32(-ht).value, 1 | 32 << 16, 0, 0, 0, 0, 0, 0)
    buf = C.create_string_buffer(w * ht * 4)
    g.GetDIBits(m, b, 0, ht, buf, hdr, 0)
    g.DeleteObject(b)
    g.DeleteDC(m)
    u.ReleaseDC(h, dc)
    Image.frombuffer("RGB", (w, ht), buf, "raw", "BGRX", 0, 1).save(path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument("--arg", action="append", default=[])
    ap.add_argument("--out", default=".")
    ap.add_argument("steps", nargs="+")
    a = ap.parse_args()
    p = subprocess.Popen([os.path.abspath(a.exe), *a.arg], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    atexit.register(lambda: p.poll() is None and p.kill())  # never leave the window behind
    h, end = None, time.time() + 15
    while not h and time.time() < end and p.poll() is None:
        time.sleep(0.05)
        h = next((x for x, _ in windows(p.pid)), None)
    if not h:
        p.kill()
        sys.exit("no window; output: " + p.stdout.read().decode(errors="replace")[:2000])
    time.sleep(0.6)
    sc = u.GetDpiForWindow(h) / 96

    def pt(x, y):
        return (int(float(y) * sc) & 0xFFFF) << 16 | int(float(x) * sc) & 0xFFFF

    def key(vk, up=False):
        lp = 1 | (u.MapVirtualKeyW(vk, 0) << 16) | ((1 << 24) if vk in EXT else 0) | (0xC0000000 if up else 0)
        u.PostMessageW(h, 0x101 if up else 0x100, vk, lp)
    me, target = C.windll.kernel32.GetCurrentThreadId(), u.GetWindowThreadProcessId(W.HWND(h), None)

    def press(vk, mods):
        u.AttachThreadInput(me, target, True)
        old = (C.c_ubyte * 256)()
        u.GetKeyboardState(old)
        st = (C.c_ubyte * 256)(*old)
        for m, k, left in (("ctrl", 17, 162), ("shift", 16, 160), ("alt", 18, 164)):
            st[k] = st[left] = 0x80 if m in mods else 0
        u.SetKeyboardState(st)
        key(vk)
        time.sleep(0.03)  # the letter must reach the window before the key comes up
        key(vk, True)
        time.sleep(0.03)
        u.SetKeyboardState(old)
        u.AttachThreadInput(me, target, False)

    for s in a.steps:
        op, _, v = s.partition(":")
        if op == "wait":
            time.sleep(int(v) / 1000)
        elif op == "click":
            q = pt(*v.split(","))
            u.PostMessageW(h, 0x200, 0, q)
            u.PostMessageW(h, 0x201, 1, q)
            u.PostMessageW(h, 0x202, 0, q)
        elif op == "drag":
            x1, y1, x2, y2 = map(float, v.split(","))
            u.PostMessageW(h, 0x200, 0, pt(x1, y1))
            time.sleep(0.05)
            u.PostMessageW(h, 0x201, 1, pt(x1, y1))
            for i in range(1, 9):
                time.sleep(0.02)
                u.PostMessageW(h, 0x200, 1, pt(x1 + (x2 - x1) * i / 8, y1 + (y2 - y1) * i / 8))
            u.PostMessageW(h, 0x202, 0, pt(x2, y2))
        elif op == "type":
            for ch in v:
                code = u.VkKeyScanW(W.WCHAR(ch))
                press(code & 255, ["shift"] if code >> 8 & 1 else [])
        elif op == "key":
            name, *mods = v.split("+")
            vk = KEYS.get(name) or ord(name.upper())
            press(vk, mods)
        elif op == "wheel":
            x, y, n = v.split(",")
            u.PostMessageW(h, 0x200, 0, pt(x, y))  # the wheel turns what is under the mouse
            r = W.POINT(int(float(x) * sc), int(float(y) * sc))
            u.ClientToScreen(W.HWND(h), C.byref(r))
            u.PostMessageW(h, 0x20A, (int(float(n) * 120) & 0xFFFF) << 16, (r.y & 0xFFFF) << 16 | r.x & 0xFFFF)
        elif op == "size":
            w, ht = v.split(",")
            u.SetWindowPos(h, None, 0, 0, int(int(w) * sc), int(int(ht) * sc), 0x16)
        elif op == "dialog":
            end, dlg = time.time() + 8, None
            while not dlg and time.time() < end:
                time.sleep(0.1)
                dlg = next((x for x, c in windows(p.pid) if c == "#32770"), None)
            if not dlg:
                print("FAIL: no file dialog")
                continue
            time.sleep(0.6)
            edits = []

            @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
            def child(c, _):
                n = C.create_unicode_buffer(40)
                u.GetClassNameW(W.HWND(c), n, 40)
                if n.value == "Edit" and u.IsWindowVisible(W.HWND(c)):
                    edits.append(c)
                return True
            u.EnumChildWindows(W.HWND(dlg), child, 0)
            t = C.create_unicode_buffer(v)
            for e in edits:
                u.SendMessageW(e, 0x0C, 0, C.addressof(t))
            time.sleep(0.2)
            # A folder dialog may take the first press as "go there" and the second as "choose it".
            for _ in range(4):
                if u.IsWindow(W.HWND(dlg)):
                    u.PostMessageW(dlg, 0x111, 1, 0)
                    time.sleep(0.8)
        elif op == "shot":
            time.sleep(0.15)
            shot(h, f"{a.out}/{v}.png")
        time.sleep(0.06)
        if p.poll() is not None:
            print("FAIL: app exited", p.returncode, "after", s)
            break
    if p.poll() is None:
        u.PostMessageW(h, 0x10, 0, 0)
        try:
            p.wait(4)
        except subprocess.TimeoutExpired:
            p.kill()
            print("killed after close timeout")
    print("exit", p.returncode, p.stdout.read().decode(errors="replace")[:3000])


main()
