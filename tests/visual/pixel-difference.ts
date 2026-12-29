import type { Browser } from "playwright";
import type { Difference } from "./baseline.js";

/** How many levels of 255 a channel of an antialiased pixel may move before the
 *  pixel differs. GitHub's macOS runner draws a diagonal and a curve up to 12
 *  levels away from this Mac, and an erased rail moves at least 96 pixels per
 *  capture by more than 64. */
const CHANNEL_TOLERANCE = 24;

/** A pixel in a straight run of this many equal ones is a fill or a straight
 *  line, which the runner draws exactly as this Mac does, so it differs at one
 *  level. Without this a surface could lose its fill unseen, since the dark
 *  theme's surfaces are fewer than 24 levels apart. */
const FLAT_RUN = 5;

export async function pixelDifference(
	browser: Browser,
	baseline: Buffer,
	capture: Buffer,
): Promise<Difference> {
	const page = await browser.newPage();
	try {
		const { pixels, image } = await page.evaluate(comparePixels, [
			baseline.toString("base64"),
			capture.toString("base64"),
			CHANNEL_TOLERANCE,
			FLAT_RUN,
		] as const);
		return { pixels, image: Buffer.from(image, "base64") };
	} finally {
		await page.close();
	}
}

async function comparePixels([baseline, capture, tolerance, flatRun]: readonly [
	string,
	string,
	number,
	number,
]): Promise<{
	pixels: number;
	image: string;
}> {
	const decode = async (png: string) => {
		const image = new Image();
		image.src = `data:image/png;base64,${png}`;
		await image.decode();

		return image;
	};
	const [expected, actual] = await Promise.all([
		decode(baseline),
		decode(capture),
	]);
	const width = Math.max(expected.width, actual.width);
	const height = Math.max(expected.height, actual.height);
	const pixelsOf = (image: HTMLImageElement) => {
		const canvas = new OffscreenCanvas(width, height);
		const context = canvas.getContext(
			"2d",
		) as OffscreenCanvasRenderingContext2D;
		context.drawImage(image, 0, 0);

		return context.getImageData(0, 0, width, height).data;
	};
	const before = pixelsOf(expected);
	const after = pixelsOf(actual);
	const moved = (at: number) =>
		Math.max(
			Math.abs(before[at] - after[at]),
			Math.abs(before[at + 1] - after[at + 1]),
			Math.abs(before[at + 2] - after[at + 2]),
			Math.abs(before[at + 3] - after[at + 3]),
		);
	const holds = (image: Uint8ClampedArray, at: number, other: number) =>
		image[at] === image[other] &&
		image[at + 1] === image[other + 1] &&
		image[at + 2] === image[other + 2] &&
		image[at + 3] === image[other + 3];
	const holdsInBoth = (at: number, other: number) =>
		holds(before, at, other) && holds(after, at, other);
	const reach = (at: number, step: number, room: number) => {
		const limit = Math.min(room, flatRun);
		let length = 0;
		while (length < limit && holdsInBoth(at, at + (length + 1) * step)) {
			length++;
		}

		return length;
	};
	const flat = (at: number) => {
		const x = (at / 4) % width;
		const y = Math.floor(at / 4 / width);
		const row = width * 4;
		const across = reach(at, -4, x) + 1 + reach(at, 4, width - 1 - x);
		const down = reach(at, -row, y) + 1 + reach(at, row, height - 1 - y);

		return Math.max(across, down) >= flatRun;
	};

	const canvas = new OffscreenCanvas(width, height);
	const context = canvas.getContext("2d") as OffscreenCanvasRenderingContext2D;
	const out = context.createImageData(width, height);
	let pixels = 0;
	for (let index = 0; index < before.length; index += 4) {
		const levels = moved(index);
		const differs = levels > tolerance || (levels > 0 && flat(index));
		if (differs) pixels++;
		const grey =
			(before[index] + before[index + 1] + before[index + 2]) / 12 + 191;
		out.data[index] = differs ? 255 : grey;
		out.data[index + 1] = differs ? 0 : grey;
		out.data[index + 2] = differs ? 0 : grey;
		out.data[index + 3] = 255;
	}
	context.putImageData(out, 0, 0);

	const blob = await canvas.convertToBlob({ type: "image/png" });
	const bytes = new Uint8Array(await blob.arrayBuffer());
	let binary = "";
	for (const byte of bytes) binary += String.fromCharCode(byte);

	return { pixels, image: btoa(binary) };
}
