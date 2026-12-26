import { fireEvent } from "@testing-library/svelte";
import { assert, beforeEach, describe, expect, it } from "vitest";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import { jumpTo } from "../../__tests__/helpers/graph/graph-jump.js";
import { TWO_COMMITS } from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";

// The app keeps every open repository's graph mounted in one document, the hidden
// ones too, so a query over the document finds the first graph rather than this one.

beforeEach(() => {
	GraphHost.untilTestEnds();
});

describe("a graph beside one in a background tab", () => {
	async function openPair() {
		const background = openGraph({ repoPath: "/repo/a", tabActive: false });
		const shown = openGraph({ repoPath: "/repo/b" });
		await repliesShown();

		return { background, shown };
	}

	it("focuses its own search field, with its text selected", async () => {
		const { background, shown } = await openPair();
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
		const { background } = await openPair();

		background.component.openFind();
		await repliesShown();

		expect(background.queryByPlaceholderText("Search commits…")).toBeNull();
	});

	it("centers a row in its own list", async () => {
		const { shown } = await openPair();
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
	function declaredIn(container: HTMLElement): string[] {
		return Array.from(container.querySelectorAll("clipPath")).map(
			({ id }) => id,
		);
	}

	function namedIn(container: HTMLElement): string[] {
		return Array.from(container.querySelectorAll("[clip-path]")).map(
			(node) => node.getAttribute("clip-path")?.slice(5, -1) ?? "",
		);
	}

	it("share no id with another graph's", async () => {
		const first = openGraph({ repoPath: "/first" });
		const second = openGraph({ repoPath: "/second" });
		await repliesShown();

		const ids = declaredIn(first.container);

		expect(ids).not.toEqual([]);
		expect(declaredIn(second.container)).not.toEqual(
			expect.arrayContaining(ids),
		);
	});

	it("are the only ones it names", async () => {
		const { container } = openGraph();
		await repliesShown();

		const named = namedIn(container);

		expect(named).not.toEqual([]);
		expect(declaredIn(container)).toEqual(expect.arrayContaining(named));
	});
});
