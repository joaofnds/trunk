import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeGraphSelection } from "../../__tests__/helpers/fake-graph-selection.svelte.js";
import { historyOf, oidAt } from "../../__tests__/helpers/graph/graph-pages.js";
import { listViewport } from "../../__tests__/helpers/graph/graph-panning.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import {
	layOutWindow,
	WINDOW_HEIGHT,
} from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import CommitGraph from "./CommitGraph.svelte";

beforeEach(() => {
	layOutWindow();
	RepositoryReadHost.untilTestEnds().seedGraph(graphOf(historyOf(150)));
});

describe(CommitGraph, () => {
	describe("ArrowDown", () => {
		it("brings the next commit back into view after the list was scrolled away", async () => {
			const { container } = openGraph({
				selection: FakeGraphSelection.of(oidAt(0)),
			});
			await screen.findByText("commit 0");
			await fireEvent.scroll(listViewport(container), {
				target: { scrollTop: 70 * ROW_HEIGHT },
			});
			const scrolls = recordScrolls();

			await fireEvent.keyDown(screen.getByRole("listbox"), {
				key: "ArrowDown",
			});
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
				const selection = FakeGraphSelection.of(oidAt(from));
				openGraph({ selection });
				await screen.findByText("commit 0");

				await fireEvent.keyDown(screen.getByRole("listbox"), { key });

				expect(selection.asked).toEqual([oidAt(to)]);
			},
		);
	});
});
