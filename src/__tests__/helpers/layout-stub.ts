import {
	redefineUntilTestEnds,
	replaceUntilTestEnds,
} from "./replace-until-test-ends.js";

export interface LayoutBox {
	readonly width: number;
	readonly height: number;
	readonly top: number;
	readonly left: number;
}

interface LayoutStubOptions extends Partial<LayoutBox> {
	readonly measure?: (element: Element) => Partial<LayoutBox> | undefined;
}

const EMPTY: LayoutBox = { width: 0, height: 0, top: 0, left: 0 };

const overrides = new WeakMap<Element, Partial<LayoutBox>>();

/**
 * Lays every element out in one box until the running test ends, since jsdom lays
 * nothing out and a list that builds only the rows in view builds none there. What
 * `measure` says of an element goes over that box, and what `setLayout` says goes over
 * both. A second call in one test replaces the box.
 */
export function stubLayout({ measure, ...box }: LayoutStubOptions = {}): void {
	const boxOf = (element: Element): LayoutBox => ({
		...EMPTY,
		...box,
		...measure?.(element),
		...overrides.get(element),
	});

	readFrom(boxOf, "clientWidth", "width");
	readFrom(boxOf, "clientHeight", "height");
	readFrom(boxOf, "offsetWidth", "width");
	readFrom(boxOf, "offsetHeight", "height");
	readFrom(boxOf, "offsetTop", "top");
	replaceUntilTestEnds(
		Element.prototype,
		"getBoundingClientRect",
		function (this: Element) {
			const { left, top, width, height } = boxOf(this);

			return new DOMRect(left, top, width, height);
		},
	);
}

export function setLayout(element: Element, box: Partial<LayoutBox>): void {
	overrides.set(element, { ...overrides.get(element), ...box });
}

function readFrom(
	boxOf: (element: Element) => LayoutBox,
	property: string,
	side: keyof LayoutBox,
): void {
	redefineUntilTestEnds(HTMLElement.prototype, property, {
		get(this: HTMLElement) {
			return boxOf(this)[side];
		},
	});
}
