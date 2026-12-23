import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { historyOf, oidAt } from "../../__tests__/helpers/graph-pages.js";
import { listViewport } from "../../__tests__/helpers/graph-panning.js";
import { showingCommit } from "../../__tests__/helpers/graph-props.js";
import {
	drawFramesByHand,
	layOutWindow,
	WINDOW_HEIGHT,
} from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";

beforeEach(() => {
	layOutWindow();
	RepositoryReadHost.untilTestEnds().seedGraph(graphOf(historyOf(150)));
});

describe("ArrowDown", () => {
	it("brings the next commit back into view after the list was scrolled away", async () => {
		const nextFrame = drawFramesByHand();
		const { container } = openGraph(showingCommit(oidAt(0)));
		await screen.findByText("commit 0");
		await nextFrame();
		await fireEvent.scroll(listViewport(container), {
			target: { scrollTop: 70 * ROW_HEIGHT },
		});
		await nextFrame();
		const scrolls = recordScrolls();

		await fireEvent.keyDown(screen.getByRole("listbox"), { key: "ArrowDown" });
		await repliesShown();

		expect(scrolls.map(({ top }) => top)).toEqual([ROW_HEIGHT]);
	});
});

describe("the keys that move by more than a commit", () => {
	const PAGE_STEP = Math.floor(WINDOW_HEIGHT / ROW_HEIGHT) - 1;

	it.each([
		{ key: "PageDown", from: 40, to: 40 + PAGE_STEP },
		{ key: "PageUp", from: 40, to: 40 - PAGE_STEP },
		{ key: "Home", from: 40, to: 0 },
		{ key: "End", from: 40, to: 149 },
	])(
		"move the selection from row $from to row $to on $key",
		async ({ key, from, to }) => {
			const visited: string[] = [];
			openGraph({
				...showingCommit(oidAt(from)),
				oncommitnavigate: (oid) => visited.push(oid),
			});
			await screen.findByText("commit 0");

			await fireEvent.keyDown(screen.getByRole("listbox"), { key });

			expect(visited).toEqual([oidAt(to)]);
		},
	);
});
