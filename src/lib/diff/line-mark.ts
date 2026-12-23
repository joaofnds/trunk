/** Where a line stands in a run of selected lines. */
export interface LineMark {
	readonly selected: boolean;
	readonly first: boolean;
	readonly last: boolean;
}

export function lineMark(
	index: number,
	isSelected: (index: number) => boolean,
): LineMark {
	const selected = isSelected(index);

	return {
		selected,
		first: selected && !isSelected(index - 1),
		last: selected && !isSelected(index + 1),
	};
}
