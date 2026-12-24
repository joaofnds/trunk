import { exactLabel } from "./relative-time.js";

/** The attributes that give a shortened date its exact one, in a tooltip and as
 *  its accessible name. */
export function exactDate(seconds: number) {
	const label = exactLabel(seconds);
	return label ? { "aria-label": label, "data-tooltip": label } : {};
}
