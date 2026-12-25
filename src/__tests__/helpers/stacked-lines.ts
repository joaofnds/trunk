import { onTestFinished } from "vitest";

export function stackLines(elements: readonly Element[], height: number): void {
	const before = document.elementFromPoint;
	document.elementFromPoint = (_x, y) =>
		elements[Math.floor(y / height)] ?? null;
	onTestFinished(() => {
		document.elementFromPoint = before;
	});
}
