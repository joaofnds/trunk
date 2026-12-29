type TextBox = Pick<DOMRect, "left" | "right" | "top" | "height">;

interface RowBox {
	readonly left: number;
	readonly top: number;
	readonly height: number;
	readonly lineHeight: number;
}

/** In pixels from the row's top left. */
export interface BandBox {
	readonly x: number;
	readonly y: number;
	readonly width: number | "edge";
	readonly height: number | "row";
}

interface Run {
	readonly left: number;
	readonly right: number;
}

/** Two tokens side by side end and start a rounding error apart. */
const TOUCHING = 0.5;

/** The boxes to fill behind the text a selection holds of one row, each a whole
 *  line tall where the text is only as tall as its font. No two overlap, since
 *  the fill is translucent and would show the overlap. */
export function bandBoxes(
	text: readonly TextBox[],
	row: RowBox,
	{ runsOn }: { readonly runsOn: boolean },
): BandBox[] {
	const lines = new Map<number, TextBox[]>();
	for (const box of text) {
		const middle = box.top + box.height / 2 - row.top;
		const line = Math.floor(middle / row.lineHeight);
		lines.set(line, [...(lines.get(line) ?? []), box]);
	}

	const last = Math.max(...lines.keys());
	const wraps = Math.round(row.height / row.lineHeight) > 1;

	return Array.from(lines).flatMap(([line, boxes]) => {
		const runs = joined(boxes);
		const toEdge = line < last || runsOn;

		return runs.map(({ left, right }, index): BandBox => {
			const reachesEdge = toEdge && index === runs.length - 1;
			return {
				x: left - row.left,
				y: wraps ? line * row.lineHeight : 0,
				width: reachesEdge ? "edge" : right - left,
				height: wraps ? row.lineHeight : "row",
			};
		});
	});
}

function joined(boxes: readonly TextBox[]): Run[] {
	const runs: Run[] = [];
	for (const { left, right } of boxes.toSorted((a, b) => a.left - b.left)) {
		const run = runs.at(-1);
		if (run && left <= run.right + TOUCHING) {
			runs.pop();
			runs.push({ left: run.left, right: Math.max(run.right, right) });
		} else {
			runs.push({ left, right });
		}
	}

	return runs;
}
