// PNG read and write for the picture oracle: 8-bit RGB or RGBA (grey too), not interlaced, which is what the page's
// canvas and the comparer write. No outside package.
import { deflateSync, inflateSync } from "node:zlib";

const SIG = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
const CRC = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0; } return t; })();
const crc = (buf) => { let c = 0xffffffff; for (const b of buf) c = CRC[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };

/** { width, height, rgba: Uint8Array } */
export function readPng(bytes) {
	if (!Buffer.from(bytes.subarray(0, 8)).equals(SIG)) throw new Error("not a PNG");
	let at = 8, width = 0, height = 0, depth = 0, type = 0, interlace = 0; const idat = [];
	while (at < bytes.length) {
		const len = bytes.readUInt32BE(at), kind = bytes.toString("latin1", at + 4, at + 8), data = bytes.subarray(at + 8, at + 8 + len);
		if (kind === "IHDR") { width = data.readUInt32BE(0); height = data.readUInt32BE(4); depth = data[8]; type = data[9]; interlace = data[12]; }
		else if (kind === "IDAT") idat.push(data);
		else if (kind === "IEND") break;
		at += 12 + len;
	}
	if (depth !== 8 || interlace !== 0) throw new Error(`PNG of depth ${depth}, interlace ${interlace} is not read here`);
	const channels = { 0: 1, 2: 3, 4: 2, 6: 4 }[type];
	if (!channels) throw new Error(`PNG colour type ${type} is not read here`);
	const raw = inflateSync(Buffer.concat(idat)), stride = width * channels, rows = new Uint8Array(stride * height);
	let prev = new Uint8Array(stride);
	for (let y = 0; y < height; y++) {
		const f = raw[y * (stride + 1)], line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)), out = rows.subarray(y * stride, (y + 1) * stride);
		for (let x = 0; x < stride; x++) {
			const a = x >= channels ? out[x - channels] : 0, b = prev[x], c = x >= channels ? prev[x - channels] : 0;
			let v = line[x];
			if (f === 1) v += a; else if (f === 2) v += b; else if (f === 3) v += (a + b) >> 1;
			else if (f === 4) { const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
			out[x] = v & 255;
		}
		prev = out;
	}
	const rgba = new Uint8Array(width * height * 4);
	for (let i = 0; i < width * height; i++) {
		const s = i * channels;
		if (channels === 4) { rgba[i * 4] = rows[s]; rgba[i * 4 + 1] = rows[s + 1]; rgba[i * 4 + 2] = rows[s + 2]; rgba[i * 4 + 3] = rows[s + 3]; }
		else if (channels === 3) { rgba[i * 4] = rows[s]; rgba[i * 4 + 1] = rows[s + 1]; rgba[i * 4 + 2] = rows[s + 2]; rgba[i * 4 + 3] = 255; }
		else { const g = rows[s]; rgba[i * 4] = rgba[i * 4 + 1] = rgba[i * 4 + 2] = g; rgba[i * 4 + 3] = channels === 2 ? rows[s + 1] : 255; }
	}
	return { width, height, rgba };
}

export function writePng({ width, height, rgba }) {
	const stride = width * 4, raw = Buffer.alloc((stride + 1) * height);
	for (let y = 0; y < height; y++) { raw[y * (stride + 1)] = 0; Buffer.from(rgba.buffer, rgba.byteOffset + y * stride, stride).copy(raw, y * (stride + 1) + 1); }
	const chunk = (kind, data) => { const head = Buffer.alloc(8); head.writeUInt32BE(data.length, 0); head.write(kind, 4, "latin1"); const tail = Buffer.alloc(4); tail.writeUInt32BE(crc(Buffer.concat([head.subarray(4), data])), 0); return Buffer.concat([head, data, tail]); };
	const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4); ihdr[8] = 8; ihdr[9] = 6;
	return Buffer.concat([SIG, chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 6 })), chunk("IEND", Buffer.alloc(0))]);
}

/** Box filter to `w` x `h` (each output pixel the mean of the source pixels whose centres fall in it). */
export function shrink({ width, height, rgba }, w, h) {
	const sum = new Float64Array(w * h * 4), n = new Float64Array(w * h), out = new Uint8Array(w * h * 4);
	for (let y = 0; y < height; y++) {
		const ty = Math.min(h - 1, Math.floor(((y + 0.5) * h) / height));
		for (let x = 0; x < width; x++) {
			const tx = Math.min(w - 1, Math.floor(((x + 0.5) * w) / width)), t = ty * w + tx, s = (y * width + x) * 4;
			for (let c = 0; c < 4; c++) sum[t * 4 + c] += rgba[s + c];
			n[t]++;
		}
	}
	for (let i = 0; i < w * h; i++) for (let c = 0; c < 4; c++) out[i * 4 + c] = n[i] ? Math.round(sum[i * 4 + c] / n[i]) : 0;
	return { width: w, height: h, rgba: out };
}
