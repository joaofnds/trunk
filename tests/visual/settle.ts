import type { Page } from "playwright";

/** Captures that differ this many times running mean the page never settled. */
const SETTLE_ATTEMPTS = 5;

/** `capture` taken again until two in a row are identical. */
export async function settled(capture: () => Promise<Buffer>): Promise<Buffer> {
	let previous: Buffer | null = null;

	for (let attempt = 0; attempt < SETTLE_ATTEMPTS; attempt++) {
		const current = await capture();
		if (previous?.equals(current)) return current;
		previous = current;
	}

	throw new Error(
		`the page kept changing across ${SETTLE_ATTEMPTS} captures; it never settled`,
	);
}

/** Resolves once two frames have painted, so what the page last applied is on screen. */
export function painted(page: Page): Promise<void> {
	return page.evaluate(
		() =>
			new Promise<void>((frame) =>
				requestAnimationFrame(() => requestAnimationFrame(() => frame())),
			),
	);
}
