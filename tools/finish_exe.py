"""Finish the window program: no console window beside it, and the studio's icon.

Blood 0.0.23 has no build option for either, so this edits the built file with Windows' own calls.
    python tools/finish_exe.py dist/ComicStudio.exe
"""
import ctypes as C
import io
import struct
import sys

from PIL import Image, ImageDraw


def icon(size):
    im = Image.new("RGBA", (360, 360), (255, 210, 31, 255))
    d = ImageDraw.Draw(im)
    for box in [(40, 40, 139, 319), (170, 40, 319, 189), (170, 220, 319, 319)]:
        d.rectangle(box, fill=(17, 18, 22, 255))
    b = io.BytesIO()
    im.resize((size, size), Image.LANCZOS).save(b, "PNG")
    return b.getvalue()


def finish(path):
    k = C.WinDLL("kernel32", use_last_error=True)
    k.BeginUpdateResourceW.restype = C.c_void_p
    k.BeginUpdateResourceW.argtypes = [C.c_wchar_p, C.c_int]
    k.UpdateResourceW.argtypes = [C.c_void_p, C.c_void_p, C.c_void_p, C.c_ushort, C.c_char_p, C.c_uint]
    k.EndUpdateResourceW.argtypes = [C.c_void_p, C.c_int]
    h = k.BeginUpdateResourceW(path, 0)
    assert h, C.get_last_error()
    sizes = [16, 24, 32, 48, 256]
    group = struct.pack("<HHH", 0, 1, len(sizes))
    ok = True
    for n, s in enumerate(sizes, 1):
        png = icon(s)
        ok &= bool(k.UpdateResourceW(h, 3, n, 1033, png, len(png)))
        group += struct.pack("<BBBBHHIH", s % 256, s % 256, 0, 0, 1, 32, len(png), n)
    ok &= bool(k.UpdateResourceW(h, 14, 1, 1033, group, len(group)))
    assert ok and k.EndUpdateResourceW(h, 0), C.get_last_error()
    with open(path, "r+b") as f:
        f.seek(60)
        pe = struct.unpack("<I", f.read(4))[0]
        f.seek(pe)
        assert f.read(4) == b"PE\0\0"
        f.seek(pe + 24 + 68)
        f.write(struct.pack("<H", 2))  # Windows program, not a console one


if __name__ == "__main__":
    finish(sys.argv[1])
