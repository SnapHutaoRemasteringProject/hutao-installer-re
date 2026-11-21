#!/usr/bin/env node
// 从原始 Snap.Hutao.Deployment.exe 提取内嵌资源（字体 / 离线 msix）。
//
//   node tools/extract_embedded.js --exe <exe> --out <dir> [--font] [--msix]
//
// 内嵌数据均为 brotli 流，紧跟在对应文件名字符串之后；脚本会在字符串后
// 逐字节尝试解压，并以数据头（TrueType `\0\1\0\0` / ZIP `PK\x03\x04`）判定成功。
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

const args = process.argv.slice(2);
function arg(name, def) {
  const i = args.indexOf('--' + name);
  return i >= 0 ? args[i + 1] : def;
}
const exe = arg('exe');
const outDir = arg('out', '.');
if (!exe) {
  console.error('usage: node extract_embedded.js --exe <exe> --out <dir>');
  process.exit(1);
}
const buf = fs.readFileSync(exe);
fs.mkdirSync(outDir, { recursive: true });

function tryBrotli(offset, maxLen) {
  try {
    const data = buf.subarray(offset);
    return zlib.brotliDecompressSync(data, { maxOutputLength: maxLen });
  } catch (e) {
    return null;
  }
}

function extract(markerText, isValid, outName, maxLen) {
  const marker = Buffer.from(markerText, 'ascii');
  let start = 0;
  for (;;) {
    const idx = buf.indexOf(marker, start);
    if (idx < 0) break;
    start = idx + 1;
    for (let delta = 0; delta < 128; delta++) {
      const off = idx + marker.length + delta;
      if (off >= buf.length) break;
      const out = tryBrotli(off, maxLen);
      if (out && out.length > 1024 && isValid(out)) {
        const dst = path.join(outDir, outName);
        fs.writeFileSync(dst, out);
        console.log(`${outName}: offset=0x${off.toString(16)} size=${out.length} -> ${dst}`);
        return true;
      }
    }
  }
  console.log(`${outName}: not found (this build may not embed it)`);
  return false;
}

const isTtf = (b) =>
  (b[0] === 0 && b[1] === 1 && b[2] === 0 && b[3] === 0) ||
  b.subarray(0, 4).toString('ascii') === 'OTTO' ||
  b.subarray(0, 4).toString('ascii') === 'ttcf';
const isZip = (b) => b[0] === 0x50 && b[1] === 0x4b && b[2] === 0x03 && b[3] === 0x04;

let ok = true;
if (!args.includes('--msix')) {
  ok = extract('SegoeIcons.ttf', isTtf, 'SegoeIcons.ttf', 64 * 1024 * 1024) && ok;
}
if (!args.includes('--font')) {
  ok = extract('Snap.Hutao.msix', isZip, 'Snap.Hutao.msix', 512 * 1024 * 1024) && ok;
}
process.exit(ok ? 0 : 1);
