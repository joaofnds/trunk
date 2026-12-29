import type { Locator } from "playwright";

export interface Point {
	readonly x: number;
	readonly y: number;
}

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

export function startOfWords(item: Locator): Promise<number> {
	return item.evaluate((element) => {
		const range = document.createRange();
		range.selectNodeContents(element);

		return range.getBoundingClientRect().left;
	});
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

export async function distanceFromCenter(
	item: Locator,
	x: number,
): Promise<number> {
	const center = await centerOf(item);
	return Math.abs(center.x - x);
}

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

export function isCutShort(item: Locator): Promise<boolean> {
	return item.evaluate(
		({ scrollWidth, clientWidth }) => scrollWidth > clientWidth,
	);
}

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

export function wholenessOf(items: Locator) {
	return items.evaluateAll((elements) =>
		elements.map((element) => {
			const { left, right, top, bottom } = element.getBoundingClientRect();
			const across = (left + right) / 2;
			const down = (top + bottom) / 2;
			const edges = [
				[left + 2, down],
				[right - 2, down],
				[across, top + 2],
				[across, bottom - 2],
			];

			return {
				name: element.ariaLabel ?? element.textContent?.trim(),
				whole: edges.every(([x, y]) =>
					element.contains(document.elementFromPoint(x, y)),
				),
			};
		}),
	);
}
