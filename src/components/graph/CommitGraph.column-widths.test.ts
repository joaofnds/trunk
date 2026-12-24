import { beforeEach, describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import {
	columnWidth,
	doubleClickColumn,
	dragColumn,
	pressOnColumn,
} from "../../__tests__/helpers/graph-columns.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredColumnWidths } from "../../__tests__/helpers/stored-column-widths.js";

let host: GraphHost;
let stored: StoredColumnWidths;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
	stored = new StoredColumnWidths(host);
});

async function openColumns(repoPath = "/test/repo") {
	const { container, unmount } = openGraph({ repoPath });
	await repliesShown();

	return { container, unmount };
}

/** Closes the graph and opens it again, as closing a diff does. */
async function reopened(
	graph: { unmount: () => void },
	repoPath?: string,
): Promise<HTMLElement> {
	graph.unmount();

	const again = await openColumns(repoPath);
	return again.container;
}

describe("a column's width once the graph opens again", () => {
	it("is the one the user dragged it to", async () => {
		const graph = await openColumns();
		await dragColumn(graph.container, "author", -60);
		const dragged = columnWidth(graph.container, "author");

		const again = await reopened(graph);

		expect(columnWidth(again, "author")).toBe(dragged);
	});

	it("is its fit when the user never dragged it, whatever width an old version stored", async () => {
		const graph = await openColumns();
		const fit = columnWidth(graph.container, "author");
		host.preferences.set("column_widths", { author: 281 });

		const again = await reopened(graph);

		expect(columnWidth(again, "author")).toBe(fit);
	});

	it("is its fit once the user double-clicked it", async () => {
		const graph = await openColumns();
		const fit = columnWidth(graph.container, "author");
		await dragColumn(graph.container, "author", -60);
		await doubleClickColumn(graph.container, "author");

		const again = await reopened(graph);

		expect(columnWidth(again, "author")).toBe(fit);
	});

	it("is its fit once the user double-clicked a width from an earlier launch", async () => {
		const fresh = await openColumns();
		const fit = columnWidth(fresh.container, "ref");
		fresh.unmount();
		stored.set({ ref: 200 });
		const graph = await openColumns();
		await doubleClickColumn(graph.container, "ref");

		const again = await reopened(graph);

		expect(columnWidth(again, "ref")).toBe(fit);
	});

	it("outlives a double click on another column", async () => {
		const graph = await openColumns();
		await dragColumn(graph.container, "ref", 60);
		const dragged = columnWidth(graph.container, "ref");
		await dragColumn(graph.container, "author", -60);
		await doubleClickColumn(graph.container, "author");

		const again = await reopened(graph);

		expect(columnWidth(again, "ref")).toBe(dragged);
	});

	// A click on a divider is not a drag, so the column goes on fitting what the
	// next repository shows.
	it("fits the new commits when its divider was only clicked", async () => {
		const graph = await openColumns();
		await dragColumn(graph.container, "author", 0);
		host.seedCommits([
			makeCommit({
				oid: "c".repeat(40),
				author_name: "Grace Brewster Hopper",
			}),
		]);

		const clicked = await reopened(graph);

		host.preferences.clear();
		const fresh = await openColumns();
		expect(columnWidth(clicked, "author")).toBe(
			columnWidth(fresh.container, "author"),
		);
	});
});

describe("a column's width in two repositories", () => {
	it("is the fit in one after a drag in the other", async () => {
		const graph = await openColumns("/repo/a");
		const fit = columnWidth(graph.container, "ref");
		await dragColumn(graph.container, "ref", 60);

		const other = await reopened(graph, "/repo/b");

		expect(columnWidth(other, "ref")).toBe(fit);
	});

	it("is kept in one after a drag in the other, both open", async () => {
		const a = await openColumns("/repo/a");
		const b = await openColumns("/repo/b");
		await dragColumn(b.container, "ref", 40);
		const dragged = columnWidth(b.container, "ref");

		await dragColumn(a.container, "ref", 60);

		const again = await reopened(b, "/repo/b");
		expect(columnWidth(again, "ref")).toBe(dragged);
	});
});

// The graph remounts when a diff closes, so the user can reach a divider before
// the graph has read what to restore.
describe("a width changed before the stored ones are read", () => {
	it("keeps the stored width of another column after a drag", async () => {
		stored.set({ ref: 180 });
		const finishRead = stored.holdReads();
		const graph = await openColumns();
		await dragColumn(graph.container, "author", -60);
		const dragged = columnWidth(graph.container, "author");
		finishRead();
		await repliesShown();

		const again = await reopened(graph);

		expect(columnWidth(again, "ref")).toBe(180);
		expect(columnWidth(again, "author")).toBe(dragged);
	});

	it("keeps the stored width of another column after a double click", async () => {
		stored.set({ ref: 200 });
		const finishRead = stored.holdReads();
		const graph = await openColumns();
		await doubleClickColumn(graph.container, "author");
		finishRead();
		await repliesShown();

		const again = await reopened(graph);

		expect(columnWidth(again, "ref")).toBe(200);
	});

	it("wins over the width stored for the same column", async () => {
		stored.set({ author: 150 });
		const finishRead = stored.holdReads();
		const { container } = await openColumns();
		await dragColumn(container, "author", -60);
		const dragged = columnWidth(container, "author");

		finishRead();
		await repliesShown();

		expect(columnWidth(container, "author")).toBe(dragged);
	});
});

describe("a width a key set", () => {
	it("is stored, as a dragged one is", async () => {
		const { container } = await openColumns();
		const before = columnWidth(container, "author");

		await pressOnColumn(container, "author", "ArrowLeft");

		expect(stored.get()).toEqual({ author: before + 8 });
	});

	it("stays on screen when it could not be saved, and the failure is reported", async () => {
		stored.refuseSaves();
		const { container } = await openColumns();
		const before = columnWidth(container, "author");

		await pressOnColumn(container, "author", "ArrowLeft");

		expect(errorsShown()).toEqual(["Could not save the graph's column widths"]);
		expect(columnWidth(container, "author")).toBe(before + 8);
	});
});

describe("stored widths that could not be read", () => {
	it("are reported", async () => {
		stored.refuseNextRead();

		await openColumns();

		expect(errorsShown()).toEqual(["Could not load the graph's column widths"]);
	});

	it("are read again for a key and kept beside the key's width", async () => {
		stored.set({ ref: 200 });
		stored.refuseNextRead();
		const { container } = await openColumns();

		await pressOnColumn(container, "author", "ArrowLeft");

		expect(stored.get()).toEqual({
			ref: 200,
			author: columnWidth(container, "author"),
		});
	});

	it("are left alone, and the save reported, while they still cannot be read", async () => {
		stored.set({ ref: 200 });
		stored.refuseReads();
		const { container } = await openColumns();

		await pressOnColumn(container, "author", "ArrowLeft");

		expect(stored.get()).toEqual({ ref: 200 });
		expect(errorsShown()).toContain("Could not save the graph's column widths");
	});
});
