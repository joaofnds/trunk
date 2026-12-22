import { onTestFinished } from "vitest";

/** Lays `elements` out one under the other from the top of the page, each
 *  `height` tall, for the rest of the test, since jsdom lays nothing out. */
export function stackLines(elements: readonly Element[], height: number): void {
	const before = document.elementFromPoint;
	document.elementFromPoint = (_x, y) =>
		elements[Math.floor(y / height)] ?? null;
	onTestFinished(() => {
		document.elementFromPoint = before;
	});
}
