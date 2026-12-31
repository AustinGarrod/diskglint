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
