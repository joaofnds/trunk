import type { Browser, Page } from "playwright";
import { newPage, openBrowser } from "./browser.js";
import { closeAfterFailure, Opened } from "./opened.js";
import { pixelDifference } from "./pixel-difference.js";

export interface Dot {
	readonly x: number;
	readonly y: number;
	readonly width?: number;
	readonly height?: number;
	/** The level of its red, green and blue. */
	readonly grey: number;
}

const PAPER = { width: 40, height: 40 };

/** Counts the pixels in which two drawings on black paper differ. */
export class ComparedDrawings {
	private constructor(
		private readonly browser: Browser,
		private readonly page: Page,
		private readonly opened: Opened,
	) {}

	static async open(): Promise<ComparedDrawings> {
		const opened = new Opened();
		try {
			const { browser } = await openBrowser(opened);
			const page = await newPage(browser);
			return new ComparedDrawings(browser, page, opened);
		} catch (error) {
			return closeAfterFailure(opened, error);
		}
	}

	async pixelsApart(
		baseline: readonly Dot[],
		capture: readonly Dot[],
	): Promise<number> {
		const { pixels } = await pixelDifference(
			this.browser,
			await this.drawn(baseline),
			await this.drawn(capture),
		);

		return pixels;
	}

	close(): Promise<void> {
		return this.opened.close();
	}

	private async drawn(dots: readonly Dot[]): Promise<Buffer> {
		const boxes = dots.map(
			({ x, y, width = 1, height = 1, grey }) =>
				`<div style="position: absolute; left: ${x}px; top: ${y}px; width: ${width}px; height: ${height}px; background: rgb(${grey} ${grey} ${grey})"></div>`,
		);
		await this.page.setContent(
			`<body style="margin: 0; background: black">${boxes.join("")}</body>`,
		);

		return this.page.screenshot({ clip: { x: 0, y: 0, ...PAPER } });
	}
}
