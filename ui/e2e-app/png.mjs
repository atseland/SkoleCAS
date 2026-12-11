// Minimal PNG-leser for skjermbildene fra WebDriver (8 bit, RGB eller RGBA, uten linjeflett).
// Bare brukt til å se om et område har innhold; ingen avhengighet utover node:zlib.
import { crc32, deflateSync, inflateSync } from "node:zlib";

/** Les en PNG og gi `{ width, height, channels, data }` (data = pakkede rader uten filterbyte). */
export function decodePng(buffer) {
  if (buffer.readUInt32BE(0) !== 0x89504e47) throw new Error("ikke en PNG");
  let width = 0;
  let height = 0;
  let channels = 0;
  const idat = [];
  for (let at = 8; at < buffer.length; ) {
    const length = buffer.readUInt32BE(at);
    const type = buffer.toString("latin1", at + 4, at + 8);
    const body = buffer.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const [depth, color, , , interlace] = body.subarray(8, 13);
      if (depth !== 8 || interlace !== 0 || (color !== 2 && color !== 6)) {
        throw new Error(
          `PNG-formatet støttes ikke (dybde ${depth}, farge ${color}, linjeflett ${interlace})`,
        );
      }
      channels = color === 6 ? 4 : 3;
    } else if (type === "IDAT") idat.push(body);
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const data = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x++) {
      const left = x >= channels ? data[y * stride + x - channels] : 0;
      const up = y > 0 ? data[(y - 1) * stride + x] : 0;
      const upLeft = y > 0 && x >= channels ? data[(y - 1) * stride + x - channels] : 0;
      let predicted = 0;
      if (filter === 1) predicted = left;
      else if (filter === 2) predicted = up;
      else if (filter === 3) predicted = (left + up) >> 1;
      else if (filter === 4) {
        const p = left + up - upLeft;
        const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - upLeft)];
        predicted = a <= b && a <= c ? left : b <= c ? up : upLeft;
      }
      data[y * stride + x] = (line[x] + predicted) & 255;
    }
  }
  return { width, height, channels, data };
}

/**
 * Hvor mye et utsnitt (`x`, `y`, `w`, `h` i bildepunkter) skiller seg fra bakgrunnen, som er den
 * hyppigste fargen i utsnittet: andelen avvikende piksler og antall ulike farger.
 */
export function contentIn(png, { x, y, w, h }) {
  const counts = new Map();
  for (let row = Math.max(0, y); row < Math.min(png.height, y + h); row++) {
    for (let col = Math.max(0, x); col < Math.min(png.width, x + w); col++) {
      const at = (row * png.width + col) * png.channels;
      const key = (png.data[at] << 16) | (png.data[at + 1] << 8) | png.data[at + 2];
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  const total = [...counts.values()].reduce((a, b) => a + b, 0);
  const background = Math.max(...counts.values());
  return { total, colors: counts.size, share: total ? (total - background) / total : 0 };
}

/** Utsnittet (`x`, `y`, `w`, `h` i bildepunkter) av et dekodet bilde, skrevet som PNG (RGB). */
export function cropToPng(png, { x, y, w, h }) {
  const left = Math.max(0, x);
  const top = Math.max(0, y);
  const width = Math.min(png.width, x + w) - left;
  const height = Math.min(png.height, y + h) - top;
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let row = 0; row < height; row++) {
    for (let col = 0; col < width; col++) {
      const from = ((top + row) * png.width + left + col) * png.channels;
      const to = row * (width * 3 + 1) + 1 + col * 3;
      raw[to] = png.data[from];
      raw[to + 1] = png.data[from + 1];
      raw[to + 2] = png.data[from + 2];
    }
  }
  const chunk = (type, body) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(body.length, 0);
    head.write(type, 4, "latin1");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), body])), 0);
    return Buffer.concat([head, body, crc]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
