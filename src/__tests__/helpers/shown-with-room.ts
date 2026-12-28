import { flushSync } from "svelte";
import { reportSizes } from "./fake-resize-observer.js";

/** Runs `show` in a page where every element whose size is followed is `room` pixels
 *  wide. */
export function showWithRoom(room: number, show: () => void): void {
	const sizes = reportSizes(() => ({ width: room, height: 0 }));
	show();

	sizes.report();
	flushSync();
}
