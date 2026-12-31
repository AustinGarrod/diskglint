// Run npm ci and npm run generate here only when the vector source changes.
// ICO and ICNS both accept lossless PNG representations at these sizes.
import { readFileSync, writeFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
const asset = ext => new URL("../../assets/diskglint." + ext, import.meta.url);
const source = readFileSync(asset("svg"));
const draw = width => new Resvg(source, { fitTo: {mode: "width", value: width} }).render().asPng();
writeFileSync(asset("png"), draw(256));
const sizes = [16,20,24,32,40,48,64,96,128,256];
const head = Buffer.alloc(6 + sizes.length * 16);
head.writeUInt16LE(1,2);
head.writeUInt16LE(sizes.length,4);
let cursor = head.length;
const images = sizes.map((size, i) => {
  const offset = 6 + i * 16;
  head[offset] = head[offset + 1] = size % 256;
  head.writeUInt16LE(1,offset+4);
  head.writeUInt16LE(32,offset+6);
  const image = draw(size);
  head.writeUInt32LE(image.length,offset+8);
  head.writeUInt32LE(cursor,offset+12);
  cursor += image.length;
  return image;
});
writeFileSync(asset("ico"), Buffer.concat([head,...images]));
function chunk(tag, bytes) {
  const header = Buffer.alloc(8);
  header.write(tag);
  header.writeUInt32BE(8 + bytes.length,4);
  return Buffer.concat([header,bytes]);
}
const reps = {icp4:16,icp5:32,icp6:64,ic07:128,ic08:256,ic09:512,ic10:1024,
              ic11:32,ic12:64,ic13:256,ic14:512};
const mac = Object.entries(reps).map(([tag,size]) => chunk(tag, draw(size)));
writeFileSync(asset("icns"),chunk("icns",Buffer.concat(mac)));


// NSIS uses an opaque bitmap. Render a 2x sidebar, then write bottom-up BGR rows.
const mark = source.toString().replace('width="256" height="256"', 'x="37" y="43" width="90" height="90"');
const sidebar = new Resvg(`<svg xmlns="http://www.w3.org/2000/svg" width="328" height="628" viewBox="0 0 164 314">
  <defs>
    <linearGradient id="sky" x2="0" y2="1">
      <stop stop-color="#1f3a67"/><stop offset="1" stop-color="#0e1c39"/>
    </linearGradient>
  </defs>
  <rect width="164" height="314" fill="url(#sky)"/>
  ${mark}
  <g opacity=".92">
    <rect x="-5" y="167" width="66" height="65" rx="3" fill="#254575"/>
    <rect x="64" y="167" width="40" height="37" rx="3" fill="#28507a"/>
    <rect x="107" y="167" width="62" height="37" rx="3" fill="#223f68"/>
    <rect x="64" y="207" width="40" height="25" rx="3" fill="#3564ad"/>
    <rect x="107" y="207" width="62" height="78" rx="3" fill="url(#blue)"/>
    <rect x="-5" y="235" width="42" height="58" rx="3" fill="#266c8f"/>
    <rect x="40" y="235" width="64" height="83" rx="3" fill="url(#ice)"/>
    <rect x="-5" y="296" width="42" height="22" rx="3" fill="#4e99bd"/>
    <rect x="107" y="288" width="62" height="30" rx="3" fill="url(#indigo)"/>
  </g>
</svg>`).render();
const { width, height, pixels } = sidebar;
const stride = (width * 3 + 3) & ~3;
const bmp = Buffer.alloc(54 + stride * height);
bmp.write("BM");
bmp.writeUInt32LE(bmp.length, 2);
bmp.writeUInt32LE(54, 10);
bmp.writeUInt32LE(40, 14);
bmp.writeInt32LE(width, 18);
bmp.writeInt32LE(height, 22);
bmp.writeUInt16LE(1, 26);
bmp.writeUInt16LE(24, 28);
bmp.writeUInt32LE(stride * height, 34);
for (let y = 0; y < height; y++) {
  for (let x = 0; x < width; x++) {
    const i = (y * width + x) * 4;
    const out = 54 + (height - y - 1) * stride + x * 3;
    bmp[out] = pixels[i + 2];
    bmp[out + 1] = pixels[i + 1];
    bmp[out + 2] = pixels[i];
  }
}
writeFileSync(new URL("../../packaging/windows/sidebar.bmp", import.meta.url), bmp);
