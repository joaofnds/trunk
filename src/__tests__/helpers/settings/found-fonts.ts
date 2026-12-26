import type { FontFamily } from "../../../lib/command-replies.js";
import { createFontFinder } from "../../../lib/settings/font-finder.js";

export const INSTALLED: readonly FontFamily[] = [
	{ name: "Berkeley Mono", monospace: true },
	{ name: "Charter", monospace: false },
	{ name: "Inter", monospace: false },
	{ name: "Menlo", monospace: true },
	{ name: "PT Mono", monospace: true },
	{ name: "PT Serif", monospace: false },
];

export function fontLabels(
	role: Parameters<typeof createFontFinder>[0],
	current: string | undefined,
	query: string,
): string[] {
	return createFontFinder(
		role,
		current,
		INSTALLED,
	)(query).map(({ label }) => label);
}
