import { fireEvent } from "@testing-library/svelte";
import { assert, beforeEach, describe, expect, it } from "vitest";
import {
	clipPathsDeclaredIn,
	clipPathsNamedIn,
	openGraphPair,
} from "../../__tests__/helpers/graph/clip-paths.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import { jumpTo } from "../../__tests__/helpers/graph/graph-jump.js";
import { TWO_COMMITS } from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import CommitGraph from "./CommitGraph.svelte";

// The app keeps every open repository's graph mounted in one document, the hidden
// ones too, so a query over the document finds the first graph rather than this one.

beforeEach(() => {
	GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	describe("a graph beside one in a background tab", () => {
		it("focuses its own search field, with its text selected", async () => {
			const { background, shown } = await openGraphPair();
			shown.component.openFind();
			await repliesShown();
			const field = shown.getByPlaceholderText("Search commits…");
			assert(field instanceof HTMLInputElement);
			await fireEvent.input(field, { target: { value: "change" } });
			field.blur();

			shown.component.openFind();
			await repliesShown();

			expect(field).toHaveFocus();
			expect(field.selectionStart).toBe(0);
			expect(field.selectionEnd).toBe("change".length);
			expect(background.container).not.toContainElement(
				document.activeElement as HTMLElement,
			);
		});

		it("leaves the background tab's search closed", async () => {
			const { background } = await openGraphPair();

			background.component.openFind();
			await repliesShown();

			expect(background.queryByPlaceholderText("Search commits…")).toBeNull();
		});

		it("centers a row in its own list", async () => {
			const { shown } = await openGraphPair();
			const scrolls = recordScrolls();

			await jumpTo(shown.component, TWO_COMMITS[1].oid);
			await repliesShown();

			expect(scrolls).not.toEqual([]);
			expect(
				scrolls.filter(({ target }) => !shown.container.contains(target)),
			).toEqual([]);
		});
	});

	// Two graphs declaring the same clip-path id put that id in the document twice, and
	// a reference resolves to whichever came first. Collapsing the graph in one tab then
	// clips away another tab's rails, and no amount of scrolling brings them back.
	describe("a graph's clip paths", () => {
		it("share no id with another graph's", async () => {
			const first = openGraph({ repoPath: "/first" });
			const second = openGraph({ repoPath: "/second" });
			await repliesShown();

			const ids = clipPathsDeclaredIn(first.container);

			expect(ids).not.toEqual([]);
			expect(clipPathsDeclaredIn(second.container)).not.toEqual(
				expect.arrayContaining(ids),
			);
		});

		it("are the only ones it names", async () => {
			const { container } = openGraph();
			await repliesShown();

			const named = clipPathsNamedIn(container);

			expect(named).not.toEqual([]);
			expect(clipPathsDeclaredIn(container)).toEqual(
				expect.arrayContaining(named),
			);
		});
	});
});
