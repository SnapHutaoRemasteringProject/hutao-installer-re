#!/usr/bin/env python3
"""从 PE 资源中提取应用图标（RT_GROUP_ICON + RT_ICON）并重建为标准 .ico。

    python tools/extract_icon.py --exe <exe> --out <dir>
"""
import argparse
import os
import struct
import sys


def parse_pe(buf):
    e = struct.unpack_from("<I", buf, 0x3C)[0]
    coff = e + 4
    nsec = struct.unpack_from("<H", buf, coff + 2)[0]
    optsz = struct.unpack_from("<H", buf, coff + 16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", buf, opt)[0]
    base = struct.unpack_from("<Q", buf, opt + 24)[0] if magic == 0x20B else struct.unpack_from("<I", buf, opt + 28)[0]
    sec = opt + optsz
    sections = []
    for i in range(nsec):
        o = sec + i * 40
        name = buf[o:o + 8].rstrip(b"\0").decode(errors="replace")
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", buf, o + 8)
        sections.append((name, vaddr, vsize, raddr, rsize))
    return base, sections


def rva2off(sections, rva):
    for _, va, vs, ra, rs in sections:
        if va <= rva < va + max(vs, rs):
            return ra + (rva - va)
    return None


def extract(buf, out_path):
    base, sections = parse_pe(buf)
    rsrc = [s for s in sections if s[0] == ".rsrc"]
    if not rsrc:
        print("no .rsrc section")
        return False
    rsrc_off = rsrc[0][3]

    def entries(off):
        named, ids = struct.unpack_from("<HH", buf, off + 12)
        out = []
        p = off + 16
        for _ in range(named + ids):
            name_field, data_field = struct.unpack_from("<II", buf, p)
            out.append((name_field, data_field))
            p += 8
        return out

    def type_dir(type_id):
        for name_field, data_field in entries(rsrc_off):
            if name_field == type_id and (data_field & 0x80000000):
                return rsrc_off + (data_field & 0x7FFFFFFF)
        return None

    def data_entry(diroff, index=None):
        ents = entries(diroff)
        if not ents:
            return None
        e = ents[0] if index is None else next(x for x in ents if x[0] == index)
        sub = rsrc_off + (e[1] & 0x7FFFFFFF)
        lang = entries(sub)[0]
        de = rsrc_off + (lang[1] & 0x7FFFFFFF)
        rva, size = struct.unpack_from("<II", buf, de)
        return rva, size

    group = type_dir(14)
    icons = type_dir(3)
    if not group or not icons:
        print("no icon resources")
        return False

    grp_rva, grp_size = data_entry(group)
    off = rva2off(sections, grp_rva)
    g = buf[off:off + grp_size]
    _, _, count = struct.unpack_from("<HHH", g, 0)
    members = []
    for i in range(count):
        w, h, colors, res, planes, bpp, size, idx = struct.unpack_from("<BBBBHHIH", g, 6 + i * 14)
        members.append((w, h, bpp, size, idx))

    blobs = []
    for w, h, bpp, size, idx in members:
        rva, real_size = data_entry(icons, idx)
        o = rva2off(sections, rva)
        blobs.append(buf[o:o + real_size])

    out = bytearray()
    out += struct.pack("<HHH", 0, 1, len(members))
    offset = 6 + 16 * len(members)
    for (w, h, bpp, size, _), blob in zip(members, blobs):
        out += struct.pack(
            "<BBBBHHII",
            0 if w >= 256 else w,
            0 if h >= 256 else h,
            0, 0, 1, bpp, len(blob), offset,
        )
        offset += len(blob)
    for blob in blobs:
        out += blob

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(out)
    print("wrote %s (%d bytes, %d sizes)" % (out_path, len(out), len(members)))
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--out", default="icons")
    args = ap.parse_args()
    buf = open(args.exe, "rb").read()
    ok = extract(buf, os.path.join(args.out, "icon.ico"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
