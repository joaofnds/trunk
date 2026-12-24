import type { Locator } from "playwright";

export interface Point {
	readonly x: number;
	readonly y: number;
}

/** Where `item` starts and ends, in CSS pixels. */
export function extentOf(item: Locator) {
	return item.evaluate((element) => {
		const { top, bottom, left, right, width, height } =
			element.getBoundingClientRect();
		return { top, bottom, left, right, width, height };
	});
}

export async function leftOf(item: Locator): Promise<number> {
	const extent = await extentOf(item);
	return extent.left;
}

export async function rightOf(item: Locator): Promise<number> {
	const extent = await extentOf(item);
	return extent.right;
}

export async function widthOf(item: Locator): Promise<number> {
	const extent = await extentOf(item);
	return extent.width;
}

export async function centerOf(item: Locator): Promise<Point> {
	const { left, top, width, height } = await extentOf(item);
	return { x: left + width / 2, y: top + height / 2 };
}

/** How far the middle of `item` is from `x`. */
export async function distanceFromCenter(
	item: Locator,
	x: number,
): Promise<number> {
	const center = await centerOf(item);
	return Math.abs(center.x - x);
}

/** How the background of `item`, and the group rail it may hold, is painted. */
export function paintOf(item: Locator) {
	return item.evaluate((element) => {
		const {
			backgroundColor,
			backgroundImage,
			backgroundPosition,
			backgroundSize,
		} = getComputedStyle(element);
		return {
			fill: backgroundColor,
			rail: {
				image: backgroundImage,
				position: backgroundPosition,
				size: backgroundSize,
			},
		};
	});
}

/** The image of the group rail `item` holds, "none" where it holds no rail. */
export async function railImageOf(item: Locator): Promise<string> {
	const paint = await paintOf(item);
	return paint.rail.image;
}

export function styleOf(item: Locator, property: string): Promise<string> {
	return item.evaluate(
		(element, property) => getComputedStyle(element).getPropertyValue(property),
		property,
	);
}

/** Whether `item` has less room than its text asks for. */
export function isCutShort(item: Locator): Promise<boolean> {
	return item.evaluate(
		({ scrollWidth, clientWidth }) => scrollWidth > clientWidth,
	);
}

/** How wide `text` is in the font of `item`. */
export function widthOfText(item: Locator, text: string): Promise<number> {
	return item.evaluate((element, text) => {
		const sample = document.createElement("span");
		sample.textContent = text;
		sample.style.font = getComputedStyle(element).font;
		document.body.append(sample);
		const { width } = sample.getBoundingClientRect();
		sample.remove();

		return width;
	}, text);
}

/** How far the letters of `item` run past its right edge, in CSS pixels. */
export function overrunOf(item: Locator): Promise<number> {
	return item.evaluate((element) => {
		const range = document.createRange();
		range.selectNodeContents(element);
		return (
			range.getBoundingClientRect().right -
			element.getBoundingClientRect().right
		);
	});
}
