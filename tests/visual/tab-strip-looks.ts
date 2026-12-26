import type { Place } from "./tab-strip-driver.js";

export function labelLook(label: {
	width: number;
	opacity: number;
	textOverflow: string;
}) {
	const { width, opacity, textOverflow } = label;
	return { visible: width > 0, opacity, textOverflow };
}

export function furthest(offsets: readonly number[]): number {
	return Math.max(...offsets.map(Math.abs));
}

export function castsShadow(boxShadow: string): boolean {
	return boxShadow
		.replace(/\([^)]*\)/g, "")
		.split(",")
		.some((layer) => layer !== "none" && !layer.includes("inset"));
}

export function overlaps(places: readonly Place[]): string[] {
	return places
		.filter(({ left }, index) => index > 0 && left < places[index - 1].right)
		.map(({ id }) => id);
}
