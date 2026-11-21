#!/usr/bin/env python3
"""从原始 Snap.Hutao.Deployment.exe 中提取内嵌资源。

用法:
    python tools/extract_embedded.py --exe <原始exe> --font        # 提取 SegoeIcons.ttf
    python tools/extract_embedded.py --exe <原始exe> --assets DIR  # 提取前端 dist 资源表
    python tools/extract_embedded.py --exe <原始exe> --icon        # 提取 icon.ico

说明:
    * 字体：`.rdata` 中 `SegoeIcons.ttf` 字符串之后紧跟 TrueType 数据，按 sfnt 表目录计算长度。
    * 前端资源：`tauri-codegen` 的 32 字节描述符数组（默认文件偏移 0x555038），
      数据为 brotli 流；需要 Node 的 zlib 解压，见 tools/extract_assets.js。
    * 离线 msix：仅 offline 构建包含，需按 05-resources.md 的描述定位。
"""
import argparse
import os
import struct
import sys


def sections(buf):
    e = struct.unpack_from("<I", buf, 0x3C)[0]
    coff = e + 4
    nsec = struct.unpack_from("<H", buf, coff + 2)[0]
    optsz = struct.unpack_from("<H", buf, coff + 16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", buf, opt)[0]
    base = struct.unpack_from("<Q", buf, opt + 24)[0] if magic == 0x20B else struct.unpack_from("<I", buf, opt + 28)[0]
    sec = opt + optsz
    out = []
    for i in range(nsec):
        o = sec + i * 40
        name = buf[o:o + 8].rstrip(b"\0").decode(errors="replace")
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", buf, o + 8)
        out.append((name, vaddr, vsize, raddr, rsize))
    return base, out


def rva2off(secs, rva):
    for _, va, vs, ra, rs in secs:
        if va <= rva < va + max(vs, rs):
            return ra + (rva - va)
    return None


def ttf_length(buf, off):
    """按 sfnt 表目录计算字体文件长度。"""
    if buf[off:off + 4] != b"\x00\x01\x00\x00":
        return None
    num_tables = struct.unpack_from(">H", buf, off + 4)[0]
    if not (1 <= num_tables <= 64):
        return None
    end = 12 + num_tables * 16
    for i in range(num_tables):
        rec = off + 12 + i * 16
        if rec + 16 > len(buf):
            return None
        _, _, toff, tlen = struct.unpack_from(">4sIII", buf, rec)
        end = max(end, toff + tlen)
    if 1024 <= end <= 32 * 1024 * 1024:
        return end
    return None


def extract_font(buf, secs, out_dir):
    marker = b"SegoeIcons.ttf"
    found = []
    start = 0
    while True:
        idx = buf.find(marker, start)
        if idx < 0:
            break
        found.append(idx)
        start = idx + 1
    for idx in found:
        # 字体数据位于字符串之后（可能存在少量对齐填充）
        for delta in range(0, 64):
            off = idx + len(marker) + delta
            size = ttf_length(buf, off)
            if size:
                data = buf[off:off + size]
                dst = os.path.join(out_dir, "SegoeIcons.ttf")
                with open(dst, "wb") as f:
                    f.write(data)
                print("font: offset=0x%x size=%d -> %s" % (off, size, dst))
                return True
    print("font: not found (this build may not embed the font)")
    return False


def extract_assets(buf, secs, out_dir):
    # 描述符数组：连续 32 字节项，path 指针指向 .rdata 字符串
    base, _ = sections(buf)
    hits = 0
    for table_off in range(0x500000, 0x700000, 8):
        try:
            pptr, plen = struct.unpack_from("<QQ", buf, table_off)
            dptr, dlen = struct.unpack_from("<QQ", buf, table_off + 16)
        except struct.error:
            break
        if not (base <= pptr < base + 0x800000):
            continue
        if not (3 <= plen <= 200 and 0 < dlen <= 0x1000000):
            continue
        off = rva2off(secs, pptr - base)
        if off is None:
            continue
        path = buf[off:off + plen]
        if not all(32 <= c < 127 for c in path):
            continue
        if b"/" not in path:
            continue
        hits += 1
        if hits == 1:
            print("asset table at file offset 0x%x" % table_off)
        print("  %-45s data_rva=0x%x len=%d" % (path.decode(), dptr - base, dlen))
    if hits == 0:
        print("assets: not found")
    else:
        print("提示: 使用 tools/extract_assets.js --table 0x%x 解压 brotli 数据" % (table_off))
    return hits > 0


def extract_icon(buf, secs, out_dir):
    # 委托给 tools/extract_icon.py（独立脚本，逻辑较完整）
    print("icon: 请运行 python tools/extract_icon.py --exe <exe> --out <dir>")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--font", action="store_true")
    ap.add_argument("--assets", metavar="DIR")
    ap.add_argument("--icon", action="store_true")
    args = ap.parse_args()

    buf = open(args.exe, "rb").read()
    base, secs = sections(buf)
    ok = True
    if args.font or not (args.assets or args.icon):
        ok &= extract_font(buf, secs, os.path.dirname(os.path.abspath(args.exe)))
    if args.assets:
        extract_assets(buf, secs, args.assets)
    if args.icon:
        extract_icon(buf, secs, os.path.dirname(os.path.abspath(args.exe)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
