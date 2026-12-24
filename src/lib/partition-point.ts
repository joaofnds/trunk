/** How many entries of a list pass, by index, where every entry that passes
 *  comes before every one that does not. */
export function partitionPoint(
	length: number,
	passes: (index: number) => boolean,
): number {
	let start = 0;
	let end = length;
	while (start < end) {
		const middle = (start + end) >>> 1;
		if (passes(middle)) start = middle + 1;
		else end = middle;
	}

	return start;
}
