import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

const LINE_HEIGHT = 15;

/** Says how wide the text of `el` is, as a Range over it reports, and how wide the box
 *  that shows it is, since jsdom lays out neither. `clientWidth` rounds to a whole pixel,
 *  as a browser's does. The text's width goes when the running test ends. */
export function layOutText(
	element: HTMLElement,
	textWidth: number,
	boxWidth: number,
): void {
	replaceUntilTestEnds(
		Range.prototype,
		"getBoundingClientRect",
		() => new DOMRect(0, 0, textWidth, LINE_HEIGHT),
	);
	element.getBoundingClientRect = () =>
		new DOMRect(0, 0, boxWidth, LINE_HEIGHT);
	Object.defineProperty(element, "clientWidth", {
		value: Math.round(boxWidth),
		configurable: true,
	});
}

/** A range that reaches over no element `selector` matches is drawn nowhere. */
export function onlyOver(selector: string, box: TextBox) {
	return (range: Range): readonly TextBox[] => {
		const covered = Array.from(document.querySelectorAll(selector)).some(
			(element) => range.intersectsNode(element),
		);

		return covered ? [box] : [];
	};
}

type TextBox = Pick<DOMRect, "left" | "right" | "top" | "bottom">;

/** jsdom has no `Range.getClientRects`, so a test says where the text of every range is
 *  drawn until it ends: at `boxes`, or, when `boxes` is a function, where it puts that
 *  range. */
export function drawTextAt(
	boxes: readonly TextBox[] | ((range: Range) => readonly TextBox[]),
): void {
	replaceUntilTestEnds(
		Range.prototype,
		"getClientRects",
		function (this: Range) {
			const drawn = typeof boxes === "function" ? boxes(this) : boxes;

			return drawn as unknown as DOMRectList;
		},
	);
}
