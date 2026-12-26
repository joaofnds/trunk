import { lineOf } from "./diff-lines.js";

export function markerOn(text: string): HTMLElement | null {
	return lineOf(text).querySelector<HTMLElement>(
		'[data-testid="thread-marker"]',
	);
}

export function markerColumnOn(text: string): HTMLElement | null {
	return lineOf(text).querySelector<HTMLElement>(
		'[data-testid="marker-column"]',
	);
}
