import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import { reopened } from "../../__tests__/helpers/graph/reopened-graph.js";
import { StoredColumnWidths } from "../../__tests__/helpers/graph/stored-column-widths.js";
import {
	columnWidth,
	doubleClickColumn,
	dragColumn,
	pressOnColumn,
} from "../../__tests__/helpers/graph-columns.js";
import { openReadGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import CommitGraph from "./CommitGraph.svelte";

let host: GraphHost;
let stored: StoredColumnWidths;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
	stored = new StoredColumnWidths(host);
});

describe(CommitGraph, () => {
	describe("a column's width once the graph opens again", () => {
		it("is the one the user dragged it to", async () => {
			const graph = await openReadGraph();
			await dragColumn(graph.container, "author", -60);
			const dragged = columnWidth(graph.container, "author");

			const again = await reopened(graph);

			expect(columnWidth(again, "author")).toBe(dragged);
		});

		it("is its fit once the user double-clicked it", async () => {
			const graph = await openReadGraph();
			const fit = columnWidth(graph.container, "author");
			await dragColumn(graph.container, "author", -60);
			await doubleClickColumn(graph.container, "author");

			const again = await reopened(graph);

			expect(columnWidth(again, "author")).toBe(fit);
		});

		it("is its fit once the user double-clicked a width from an earlier launch", async () => {
			const fresh = await openReadGraph();
			const fit = columnWidth(fresh.container, "ref");
			fresh.unmount();
			stored.set({ ref: 200 });
			const graph = await openReadGraph();
			await doubleClickColumn(graph.container, "ref");

			const again = await reopened(graph);

			expect(columnWidth(again, "ref")).toBe(fit);
		});

		it("outlives a double click on another column", async () => {
			const graph = await openReadGraph();
			await dragColumn(graph.container, "ref", 60);
			const dragged = columnWidth(graph.container, "ref");
			await dragColumn(graph.container, "author", -60);
			await doubleClickColumn(graph.container, "author");

			const again = await reopened(graph);

			expect(columnWidth(again, "ref")).toBe(dragged);
		});

		it("fits the new commits when its divider was only clicked", async () => {
			const graph = await openReadGraph();
			await dragColumn(graph.container, "author", 0);
			host.seedCommits([
				makeCommit({
					oid: "c".repeat(40),
					author_name: "Grace Brewster Hopper",
				}),
			]);

			const clicked = await reopened(graph);

			host.preferences.clear();
			const fresh = await openReadGraph();
			expect(columnWidth(clicked, "author")).toBe(
				columnWidth(fresh.container, "author"),
			);
		});
	});

	describe("a stored width narrower than the column's floor", () => {
		it("opens at the narrowest the user could drag the column to", async () => {
			const graph = await openReadGraph();
			await dragColumn(graph.container, "author", 500);
			const narrowest = columnWidth(graph.container, "author");
			stored.set({ author: 1 });

			const again = await reopened(graph);

			expect(columnWidth(again, "author")).toBe(narrowest);
		});
	});

	describe("a column's width in two repositories", () => {
		it("is the fit in one after a drag in the other", async () => {
			const graph = await openReadGraph({ repoPath: "/repo/a" });
			const fit = columnWidth(graph.container, "ref");
			await dragColumn(graph.container, "ref", 60);

			const other = await reopened(graph, "/repo/b");

			expect(columnWidth(other, "ref")).toBe(fit);
		});

		it("is kept in one after a drag in the other, both open", async () => {
			const first = await openReadGraph({ repoPath: "/repo/a" });
			const second = await openReadGraph({ repoPath: "/repo/b" });
			await dragColumn(second.container, "ref", 40);
			const dragged = columnWidth(second.container, "ref");

			await dragColumn(first.container, "ref", 60);

			const again = await reopened(second, "/repo/b");
			expect(columnWidth(again, "ref")).toBe(dragged);
		});
	});

	describe("commits that arrive before the stored widths are read", () => {
		it("wait for them, so they are never drawn at another width", async () => {
			const finishRead = stored.holdReads();
			await openReadGraph();
			const early = screen.queryAllByTestId("commit-row");

			finishRead();
			await repliesShown();

			expect(early).toEqual([]);
			expect(screen.getAllByTestId("commit-row")).toHaveLength(2);
		});

		it("show once that read has failed", async () => {
			stored.refuseReads();

			await openReadGraph();

			expect(screen.getAllByTestId("commit-row")).toHaveLength(2);
		});
	});

	describe("a width changed before the stored ones are read", () => {
		it("keeps the stored width of another column after a drag", async () => {
			stored.set({ ref: 180 });
			const finishRead = stored.holdReads();
			const graph = await openReadGraph();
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
			const graph = await openReadGraph();
			await doubleClickColumn(graph.container, "author");
			finishRead();
			await repliesShown();

			const again = await reopened(graph);

			expect(columnWidth(again, "ref")).toBe(200);
		});

		it("wins over the width stored for the same column", async () => {
			stored.set({ author: 150 });
			const finishRead = stored.holdReads();
			const { container } = await openReadGraph();
			await dragColumn(container, "author", -60);
			const dragged = columnWidth(container, "author");

			finishRead();
			await repliesShown();

			expect(columnWidth(container, "author")).toBe(dragged);
		});
	});

	describe("a width a key set", () => {
		it("is stored, as a dragged one is", async () => {
			const { container } = await openReadGraph();
			const before = columnWidth(container, "author");

			await pressOnColumn(container, "author", "ArrowLeft");

			expect(stored.get()).toEqual({ author: before + 8 });
		});

		it("stays on screen when it could not be saved, and the failure is reported", async () => {
			stored.refuseSaves();
			const { container } = await openReadGraph();
			const before = columnWidth(container, "author");

			await pressOnColumn(container, "author", "ArrowLeft");

			expect(errorsShown()).toEqual([
				"Could not save the graph's column widths: disk full",
			]);
			expect(columnWidth(container, "author")).toBe(before + 8);
		});
	});

	describe("stored widths that could not be read", () => {
		it("are reported", async () => {
			stored.refuseNextRead();

			await openReadGraph();

			expect(errorsShown()).toEqual([
				"Could not load the graph's column widths: disk full",
			]);
		});

		it("are read again for a key and kept beside the key's width", async () => {
			stored.set({ ref: 200 });
			stored.refuseNextRead();
			const { container } = await openReadGraph();

			await pressOnColumn(container, "author", "ArrowLeft");

			expect(stored.get()).toEqual({
				ref: 200,
				author: columnWidth(container, "author"),
			});
		});

		it("are left alone, and the save reported, while they still cannot be read", async () => {
			stored.set({ ref: 200 });
			stored.refuseReads();
			const { container } = await openReadGraph();

			await pressOnColumn(container, "author", "ArrowLeft");

			expect(stored.get()).toEqual({ ref: 200 });
			expect(errorsShown()).toContain(
				"Could not save the graph's column widths",
			);
		});
	});
});
