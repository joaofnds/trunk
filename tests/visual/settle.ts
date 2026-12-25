import type { Page } from "playwright";

const SETTLE_ATTEMPTS = 5;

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

export function painted(page: Page): Promise<void> {
	return page.evaluate(
		() =>
			new Promise<void>((frame) =>
				requestAnimationFrame(() => requestAnimationFrame(() => frame())),
			),
	);
}
