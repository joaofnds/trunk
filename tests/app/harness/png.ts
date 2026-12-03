import { inflateSync } from "node:zlib";

const SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const HEADER = "IHDR";
const PIXELS = "IDAT";
const EIGHT_BIT_GREYSCALE = "8,0";

export interface Size {
	width: number;
	height: number;
}

/**
 * The size of the 8-bit greyscale PNG `bytes` hold, found by decoding its pixels
 * as a webview does before it draws them. jsdom loads no image, so this is how a
 * test tells a picture from bytes an `<img>` would show as broken. Throws for
 * anything else, a PNG in another pixel format included.
 */
export function decodedSize(bytes: Uint8Array): Size {
	const file = Buffer.from(bytes);
	if (!SIGNATURE.every((byte, at) => file[at] === byte))
		throw new Error(`not a PNG: ${file.length} bytes without its signature`);

	const chunks = chunksOf(file);
	const header = chunks.find(({ type }) => type === HEADER)?.data;
	if (!header) throw new Error("not a PNG: it has no header");
	const format = `${header.readUInt8(8)},${header.readUInt8(9)}`;
	if (format !== EIGHT_BIT_GREYSCALE)
		throw new Error(`a PNG this cannot decode: depth and colour ${format}`);

	const size = {
		width: header.readUInt32BE(0),
		height: header.readUInt32BE(4),
	};
	const pixels = inflateSync(
		Buffer.concat(
			chunks.filter(({ type }) => type === PIXELS).map(({ data }) => data),
		),
	);
	if (pixels.length !== size.height * (size.width + 1))
		throw new Error(
			`a PNG whose pixels do not fill it: ${pixels.length} bytes for ${size.width} by ${size.height}`,
		);

	return size;
}

function chunksOf(file: Buffer): { type: string; data: Buffer }[] {
	const chunks = [];
	let at = SIGNATURE.length;

	while (at + 8 <= file.length) {
		const length = file.readUInt32BE(at);
		const data = file.subarray(at + 8, at + 8 + length);
		chunks.push({ type: file.toString("latin1", at + 4, at + 8), data });
		at += 12 + length;
	}

	return chunks;
}
