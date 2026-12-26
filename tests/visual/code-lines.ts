import type { Locator } from "playwright";

export function codeLine(
	viewport: Locator,
	text: string,
	side?: string,
): Locator {
	const cell =
		side === undefined ? "[data-code-line]" : `[data-code-line="${side}"]`;
	return viewport.locator(cell).filter({ hasText: text }).first();
}

export function gripOf(
	line: Locator,
	signal: AbortSignal,
): Promise<{ x: number; y: number }> {
	return line.evaluate(
		(cell) => {
			const rect = cell
				.closest("[data-diff-line]")
				?.querySelector("[data-gutter-grip]")
				?.getBoundingClientRect();
			if (!rect) throw new Error("The line has no line-number grip.");

			return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
		},
		undefined,
		{ signal },
	);
}
