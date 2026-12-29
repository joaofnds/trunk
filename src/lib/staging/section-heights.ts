import { ROW_HEIGHT } from "../chrome-heights.js";

export interface MeasuredSection {
	readonly height: number;
	readonly heightWithoutScroll: number;
}

export interface PointedSection {
	readonly index: number;
	readonly pointerOffset: number;
}

/** Equal heights, less what a list that overflows can use of one that does not.
 *  Hidden sections have no height, and a share of none would keep them at none once
 *  they show again. An edge never crosses the pointer, or a second click on the row
 *  a list ends with would land on the header that came up under it. */
export function divideHeight(
	sections: readonly MeasuredSection[],
	pointed: PointedSection | null,
): readonly number[] {
	const whole = total(sections);
	if (whole === 0) return sections.map(() => 1);

	if (pointed === null) return shares(sections, whole);

	const above = sections.slice(0, pointed.index);
	const rest = sections.slice(pointed.index);
	const room = total(rest);
	const divided = shares(rest, room);
	const held = rest[0];
	const reached = divided[0];
	if (held === undefined || reached === undefined) return heights(sections);

	const reach = Math.min(held.height, pointed.pointerOffset + ROW_HEIGHT);
	const below =
		reached < reach && rest.length > 1
			? [reach, ...shares(rest.slice(1), room - reach)]
			: divided;

	return [...heights(above), ...below];
}

function shares(
	sections: readonly MeasuredSection[],
	room: number,
): readonly number[] {
	const equal = room / sections.length;
	const lacked = sum(
		sections.map(({ heightWithoutScroll }) =>
			Math.max(0, heightWithoutScroll - equal),
		),
	);
	const spared = sum(
		sections.map(({ heightWithoutScroll }) =>
			Math.max(0, equal - heightWithoutScroll),
		),
	);
	const moved = Math.min(lacked, spared);
	if (moved === 0) return sections.map(() => equal);

	return sections.map(({ heightWithoutScroll }) =>
		heightWithoutScroll > equal
			? equal + (moved * (heightWithoutScroll - equal)) / lacked
			: equal - (moved * (equal - heightWithoutScroll)) / spared,
	);
}

function heights(sections: readonly MeasuredSection[]): readonly number[] {
	return sections.map((section) => section.height);
}

function total(sections: readonly MeasuredSection[]): number {
	return sum(heights(sections));
}

function sum(values: readonly number[]): number {
	return values.reduce((reached, value) => reached + value, 0);
}
