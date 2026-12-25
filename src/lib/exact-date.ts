import { exactLabel } from "./relative-time.js";

export function exactDate(seconds: number) {
	const label = exactLabel(seconds);
	return label ? { "aria-label": label, "data-tooltip": label } : {};
}
