// Usage: node scripts/cutout-icon.mjs <in.png> <out.png>
// Flood-fills near-black pixels (each channel <= 3, below the outline colour) from the four corners to transparent,
// so an enclosed dark outline survives, then crops to the subject on a padded square canvas.
import { readFileSync, writeFileSync } from "node:fs";
import { PNG } from "pngjs";

const [, , input, output] = process.argv;
if (!input || !output) {
  console.error("usage: node scripts/cutout-icon.mjs <in.png> <out.png>");
  process.exit(1);
}

const LIMIT = 3;
const PAD = 0.06;
const src = PNG.sync.read(readFileSync(input));
const { width: w, height: h, data } = src;

const isDark = (i) => data[i] <= LIMIT && data[i + 1] <= LIMIT && data[i + 2] <= LIMIT;
const seen = new Uint8Array(w * h);
const stack = [];
for (const [x, y] of [[0, 0], [w - 1, 0], [0, h - 1], [w - 1, h - 1]]) stack.push(y * w + x);
while (stack.length) {
  const p = stack.pop();
  if (seen[p]) continue;
  if (!isDark(p * 4)) continue;
  seen[p] = 1;
  const x = p % w;
  const y = (p - x) / w;
  if (x > 0) stack.push(p - 1);
  if (x < w - 1) stack.push(p + 1);
  if (y > 0) stack.push(p - w);
  if (y < h - 1) stack.push(p + w);
}

let minX = w, minY = h, maxX = -1, maxY = -1;
for (let p = 0; p < w * h; p++) {
  if (seen[p]) {
    data[p * 4 + 3] = 0;
  } else if (data[p * 4 + 3] > 0) {
    const x = p % w;
    const y = (p - x) / w;
    if (x < minX) minX = x;
    if (x > maxX) maxX = x;
    if (y < minY) minY = y;
    if (y > maxY) maxY = y;
  }
}
if (maxX < 0) throw new Error("nothing left after cutting out the background");

const bw = maxX - minX + 1;
const bh = maxY - minY + 1;
const side = Math.ceil(Math.max(bw, bh) * (1 + 2 * PAD));
const out = new PNG({ width: side, height: side });
out.data.fill(0);
const ox = Math.floor((side - bw) / 2);
const oy = Math.floor((side - bh) / 2);
for (let y = 0; y < bh; y++) {
  for (let x = 0; x < bw; x++) {
    const s = ((minY + y) * w + (minX + x)) * 4;
    const d = ((oy + y) * side + (ox + x)) * 4;
    out.data[d] = data[s];
    out.data[d + 1] = data[s + 1];
    out.data[d + 2] = data[s + 2];
    out.data[d + 3] = data[s + 3];
  }
}
writeFileSync(output, PNG.sync.write(out));
console.log(`wrote ${output} (${side}x${side})`);
