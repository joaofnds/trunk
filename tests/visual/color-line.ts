import type { Page } from "playwright";

export interface Clip {
	readonly x: number;
	readonly y: number;
	readonly width: number;
	readonly height: number;
}

/** The color of each CSS pixel in `clip`, row by row. */
export async function captureColorLine(
	page: Page,
	clip: Clip,
	signal: AbortSignal,
): Promise<string[]> {
	const capture = await page.screenshot({ clip, scale: "css", signal });

	return page.evaluate(async (png) => {
		const image = new Image();
		image.src = `data:image/png;base64,${png}`;
		await image.decode();

		const canvas = new OffscreenCanvas(image.width, image.height);
		const pixels = canvas.getContext("2d");
		if (!pixels) throw new Error("Cannot read the colors in the tab strip.");

		pixels.drawImage(image, 0, 0);
		const { data } = pixels.getImageData(0, 0, image.width, image.height);
		return Array.from({ length: data.length / 4 }, (_, i) =>
			data.subarray(i * 4, i * 4 + 4).join(","),
		);
	}, capture.toString("base64"));
}
