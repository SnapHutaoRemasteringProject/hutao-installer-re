#!/usr/bin/env node
// 提取 tauri 内嵌的前端资源（brotli）。
//
//   node tools/extract_assets.cjs --exe <exe> --out <dir> [--table 0x555038]
//
// 资源表为连续的 32 字节描述符：
//   { const char *path; size_t path_len; const uint8_t *data; size_t data_len; }
// 指针为 VA（imagebase 0x140000000）。
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

const args = process.argv.slice(2);
function arg(name, def) {
  const i = args.indexOf('--' + name);
  return i >= 0 ? args[i + 1] : def;
}
const exe = arg('exe');
const outDir = arg('out', 'dist');
if (!exe) {
  console.error('usage: node extract_assets.cjs --exe <exe> --out <dir> [--table 0x555038]');
  process.exit(1);
}
const B = fs.readFileSync(exe);

// --- 最小 PE 解析 ---
const peOff = B.readUInt32LE(0x3c);
const coff = peOff + 4;
const nsec = B.readUInt16LE(coff + 2);
const optSz = B.readUInt16LE(coff + 16);
const opt = coff + 20;
const magic = B.readUInt16LE(opt);
const imageBase = magic === 0x20b ? Number(B.readBigUInt64LE(opt + 24)) : B.readUInt32LE(opt + 28);
const secTab = opt + optSz;
const sections = [];
for (let i = 0; i < nsec; i++) {
  const o = secTab + i * 40;
  const name = B.subarray(o, o + 8).toString('ascii').replace(/\0+$/, '');
  const vsize = B.readUInt32LE(o + 8);
  const vaddr = B.readUInt32LE(o + 12);
  const rsize = B.readUInt32LE(o + 16);
  const raddr = B.readUInt32LE(o + 20);
  sections.push({ name, vaddr, vsize, rsize, raddr });
}
function rva2off(rva) {
  for (const s of sections) {
    if (rva >= s.vaddr && rva < s.vaddr + Math.max(s.vsize, s.rsize)) {
      return s.raddr + (rva - s.vaddr);
    }
  }
  return -1;
}

let table = arg('table');
if (!table) {
  // 自动定位：连续 32 字节项，第一项路径以 '/' 开头
  for (let o = 0x400000; o < B.length - 32; o += 8) {
    const pptr = Number(B.readBigUInt64LE(o));
    const plen = Number(B.readBigUInt64LE(o + 8));
    const dptr = Number(B.readBigUInt64LE(o + 16));
    const dlen = Number(B.readBigUInt64LE(o + 24));
    if (pptr < imageBase || pptr > imageBase + 0x800000) continue;
    if (plen < 3 || plen > 200 || dlen < 1 || dlen > 0x2000000) continue;
    const off = rva2off(pptr - imageBase);
    if (off < 0) continue;
    const s = B.subarray(off, off + plen).toString('ascii');
    if (!s.startsWith('/')) continue;
    const off2 = rva2off(dptr - imageBase);
    if (off2 < 0) continue;
    table = '0x' + o.toString(16);
    console.log('auto-detected asset table at', table);
    break;
  }
}
if (!table) {
  console.error('asset table not found; pass --table');
  process.exit(1);
}

const tableOff = Number(table);
fs.mkdirSync(outDir, { recursive: true });
let count = 0;
for (let i = 0; ; i++) {
  const o = tableOff + i * 32;
  if (o + 32 > B.length) break;
  const pptr = Number(B.readBigUInt64LE(o));
  const plen = Number(B.readBigUInt64LE(o + 8));
  const dptr = Number(B.readBigUInt64LE(o + 16));
  const dlen = Number(B.readBigUInt64LE(o + 24));
  if (pptr < imageBase || pptr > imageBase + 0x800000) break;
  if (plen < 2 || plen > 300 || dlen < 1 || dlen > 0x2000000) break;
  const poff = rva2off(pptr - imageBase);
  const doff = rva2off(dptr - imageBase);
  if (poff < 0 || doff < 0) break;
  const rel = B.subarray(poff, poff + plen).toString('ascii');
  if (!rel.startsWith('/')) break;
  const data = B.subarray(doff, doff + dlen);
  let out;
  let kind;
  try {
    out = zlib.brotliDecompressSync(data, { maxOutputLength: 128 * 1024 * 1024 });
    kind = 'brotli';
  } catch (e) {
    out = data;
    kind = 'raw';
  }
  const dst = path.join(outDir, rel.replace(/^\/+/, '') || 'index');
  fs.mkdirSync(path.dirname(dst), { recursive: true });
  fs.writeFileSync(dst, out);
  console.log(`${rel.padEnd(45)} ${String(dlen).padStart(9)} -> ${String(out.length).padStart(9)} ${kind}`);
  count++;
}
console.log('extracted', count, 'assets to', outDir);
