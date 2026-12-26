import { replaceUntilTestEnds } from "../replace-until-test-ends.js";

export function stackLines(elements: readonly Element[], height: number): void {
	replaceUntilTestEnds(
		document,
		"elementFromPoint",
		(_x, y) => elements[Math.floor(y / height)] ?? null,
	);
}
