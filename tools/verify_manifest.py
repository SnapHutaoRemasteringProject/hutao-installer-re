#!/usr/bin/env python3
"""检查 PE 中嵌入的 RT_MANIFEST 是否合法（Windows SxS 对格式很挑剔）。

    python tools/verify_manifest.py src-tauri/target/release/hutao-installer.exe

检查项：
  1. 存在 RT_MANIFEST 资源；
  2. 内容为纯 ASCII（含中文/乱码会触发 14001 "并行配置不正确"）；
  3. 去掉前导空白后以 `<assembly` 开头（`<?xml?>` 前有空格视为非法）；
  4. 含 requestedExecutionLevel=requireAdministrator（发布构建）。
退出码 0 表示通过。
"""
import struct
import sys


def parse(buf):
    e = struct.unpack_from("<I", buf, 0x3C)[0]
    coff = e + 4
    nsec = struct.unpack_from("<H", buf, coff + 2)[0]
    optsz = struct.unpack_from("<H", buf, coff + 16)[0]
    opt = coff + 20
    sec = opt + optsz
    sections = []
    for i in range(nsec):
        o = sec + i * 40
        name = buf[o:o + 8].rstrip(b"\0").decode(errors="replace")
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", buf, o + 8)
        sections.append((name, vaddr, vsize, raddr, rsize))
    return sections


def rva2off(sections, rva):
    for _, va, vs, ra, rs in sections:
        if va <= rva < va + max(vs, rs):
            return ra + (rva - va)
    return None


def manifest_bytes(buf, sections):
    rsrc = [s for s in sections if s[0] == ".rsrc"]
    if not rsrc:
        return None
    base = rsrc[0][3]

    def entries(off):
        named, ids = struct.unpack_from("<HH", buf, off + 12)
        out = []
        p = off + 16
        for _ in range(named + ids):
            nf, df = struct.unpack_from("<II", buf, p)
            out.append((nf, df))
            p += 8
        return out

    type_dir = None
    for nf, df in entries(base):
        if nf == 24:
            type_dir = base + (df & 0x7FFFFFFF)
    if type_dir is None:
        return None
    id_dir = base + (entries(type_dir)[0][1] & 0x7FFFFFFF)
    lang = entries(id_dir)[0]
    de = base + (lang[1] & 0x7FFFFFFF)
    rva, size = struct.unpack_from("<II", buf, de)
    off = rva2off(sections, rva)
    return buf[off:off + size]


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "src-tauri/target/release/hutao-installer.exe"
    buf = open(path, "rb").read()
    data = manifest_bytes(buf, parse(buf))
    ok = True
    if data is None:
        print("FAIL: RT_MANIFEST not found")
        return 1
    text = data.decode("utf-8", "replace")
    print(f"manifest: {len(data)} bytes")

    ascii_only = all(c < 0x80 for c in data)
    print(f"  ascii-only          : {'OK' if ascii_only else 'FAIL'}")
    ok &= ascii_only

    stripped = text.lstrip()
    starts_assembly = stripped.startswith("<assembly")
    print(f"  starts with <assembly: {'OK' if starts_assembly else 'FAIL'}  ({stripped[:24]!r})")
    ok &= starts_assembly

    has_admin = "requireAdministrator" in text
    print(f"  requireAdministrator : {'OK' if has_admin else 'MISSING'}")
    ok &= has_admin

    if not ascii_only:
        bad = [i for i, c in enumerate(data) if c >= 0x80][:5]
        print(f"  non-ascii bytes at   : {bad}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
