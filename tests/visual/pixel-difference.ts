import type { Browser } from "playwright";
import type { Difference } from "./baseline.js";

/** How many levels of 255 a pixel's channel may move before the pixel differs.
 *  GitHub's macOS runner draws a diagonal rail up to 12 levels away from this
 *  Mac, and an erased rail moves at least 96 pixels per capture by more than 64. */
const CHANNEL_TOLERANCE = 24;

/** Decodes both images in the browser and counts the pixels with a channel
 *  more than `CHANNEL_TOLERANCE` levels from the baseline's. */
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
		] as const);
		return { pixels, image: Buffer.from(image, "base64") };
	} finally {
		await page.close();
	}
}

async function comparePixels([baseline, capture, tolerance]: readonly [
	string,
	string,
	number,
]): Promise<{ pixels: number; image: string }> {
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

	const canvas = new OffscreenCanvas(width, height);
	const context = canvas.getContext("2d") as OffscreenCanvasRenderingContext2D;
	const out = context.createImageData(width, height);
	let pixels = 0;
	for (let i = 0; i < before.length; i += 4) {
		const differs =
			Math.abs(before[i] - after[i]) > tolerance ||
			Math.abs(before[i + 1] - after[i + 1]) > tolerance ||
			Math.abs(before[i + 2] - after[i + 2]) > tolerance ||
			Math.abs(before[i + 3] - after[i + 3]) > tolerance;
		if (differs) pixels++;
		const grey = (before[i] + before[i + 1] + before[i + 2]) / 12 + 191;
		out.data[i] = differs ? 255 : grey;
		out.data[i + 1] = differs ? 0 : grey;
		out.data[i + 2] = differs ? 0 : grey;
		out.data[i + 3] = 255;
	}
	context.putImageData(out, 0, 0);

	const blob = await canvas.convertToBlob({ type: "image/png" });
	const bytes = new Uint8Array(await blob.arrayBuffer());
	let binary = "";
	for (const byte of bytes) binary += String.fromCharCode(byte);
	return { pixels, image: btoa(binary) };
}
