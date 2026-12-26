import { extentOf } from "./measure-element.js";
import type { TabStripDriver } from "./tab-strip-driver.js";

export async function groupShiftOnceLifted(
	strip: TabStripDriver,
	x: number,
): Promise<number> {
	const { left } = await extentOf(strip.slot("work"));
	return Math.min(0, x - left);
}

export async function railOffset(
	strip: TabStripDriver,
	ids: readonly string[],
): Promise<number> {
	const rail = await extentOf(strip.railPreview);
	const places = await strip.places();
	const under = places.filter(({ id }) => ids.includes(id));
	const left = Math.min(...under.map((place) => place.left));
	const right = Math.max(...under.map((place) => place.right));

	return Math.max(Math.abs(rail.left - left), Math.abs(rail.right - right));
}
