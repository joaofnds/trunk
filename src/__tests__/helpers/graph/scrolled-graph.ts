import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import { mountScrolledGraph, tallFixture } from "./graph-render.js";

// Well past VirtualList's 20-row buffer plus the ~8 rows a 200px viewport
// holds, so a scrolled window is a strict subset of the fixture.
export const FIXTURE_ROWS = 200;

const VIEWPORT_HEIGHT = 200;

export async function scrolledToRow(
	row: number,
	{ stashRows = [], rowHeight = ROW_HEIGHT } = {} as {
		stashRows?: readonly number[];
		rowHeight?: number;
	},
) {
	const graph = await mountScrolledGraph(tallFixture(FIXTURE_ROWS, stashRows), {
		viewportHeight: VIEWPORT_HEIGHT,
		rowHeight,
	});

	await graph.scrollTo(row * rowHeight);

	return graph;
}
