import { stubLayout } from "../layout-stub.js";
import { replaceUntilTestEnds } from "../replace-until-test-ends.js";

/** Gives the elements each selector matches a box as `[left, top, width,
 *  height]`, and has the page find the element drawn last at a point, neither of
 *  which jsdom does. */
export function drawAt(
	boxes: Record<string, [number, number, number, number]>,
): void {
	stubLayout({
		measure: (element) => {
			const selector = Object.keys(boxes).find((s) => element.matches(s));
			if (!selector) return undefined;

			const [left, top, width, height] = boxes[selector];

			return { left, top, width, height };
		},
	});
	replaceUntilTestEnds(
		document,
		"elementFromPoint",
		(x, y) =>
			Array.from(document.body.querySelectorAll("*"))
				.filter((element) => {
					const box = element.getBoundingClientRect();
					return (
						x >= box.left && x < box.right && y >= box.top && y < box.bottom
					);
				})
				.at(-1) ?? null,
	);
	replaceUntilTestEnds(Element.prototype, "scrollIntoView", () => {});
}
