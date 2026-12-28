import { within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import {
	columnLayoutOf,
	columnRoomIn,
} from "../../__tests__/helpers/graph/column-layout.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	columnsHiding,
	columnWidth,
	doubleClickColumn,
	dragColumn,
	observeListAt,
	pressOnColumn,
	resizeHandle,
	sizedTotal,
} from "../../__tests__/helpers/graph-columns.js";
import { openReadGraph } from "../../__tests__/helpers/open-graph.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { INSTALLED_FAMILY } from "../../__tests__/helpers/text-canvas.js";
import { MESSAGE_FIT } from "../../lib/graph/column-budget.js";
import { TABLE_INSET_X } from "../../lib/graph/graph-constants.js";
import CommitGraph from "./CommitGraph.svelte";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	describe("a column's fit", () => {
		it("comes back when the user double-clicks a column they sized", async () => {
			const { container } = await openReadGraph();
			const fit = columnWidth(container, "author");
			await dragColumn(container, "author", -60);

			await doubleClickColumn(container, "author");

			expect(columnWidth(container, "author")).toBe(fit);
		});
	});

	describe("when the fonts change", () => {
		const INSTALLED = {
			interface: INSTALLED_FAMILY,
			monospace: INSTALLED_FAMILY,
		};

		it("lays an open graph out as one opened in the new fonts", async () => {
			await drawPageIn(INSTALLED);
			const fresh = await openReadGraph();
			const expected = columnLayoutOf(fresh.container);
			fresh.unmount();
			await drawPageIn({});
			const { container } = await openReadGraph();
			expect(columnLayoutOf(container)).not.toEqual(expected);

			await drawPageIn(INSTALLED);

			expect(columnLayoutOf(container)).toEqual(expected);
		});

		it("widens a column the user sized once it is under its new floor", async () => {
			const { container } = await openReadGraph();
			await dragColumn(container, "sha", 500);
			const handle = resizeHandle(container, "sha");
			const before = handle.getAttribute("aria-valuemin");
			expect(handle).toHaveAttribute("aria-valuenow", before ?? "");

			await drawPageIn(INSTALLED);

			const floor = handle.getAttribute("aria-valuemin");
			expect(floor).not.toBe(before);
			expect(handle).toHaveAttribute("aria-valuenow", floor ?? "");
		});

		it("keeps the width of a column the user sized above its new floor", async () => {
			const { container } = await openReadGraph();
			await dragColumn(container, "sha", -300);
			const dragged = columnWidth(container, "sha");

			await drawPageIn(INSTALLED);

			expect(columnWidth(container, "sha")).toBe(dragged);
		});
	});

	describe("inside a list of known width", () => {
		it("fits the sized columns into what Message's floor leaves of the row", async () => {
			observeListAt(528);

			const { container } = await openReadGraph();

			expect(sizedTotal(container)).toBe(columnRoomIn(528));
		});

		describe("too narrow for Message's fit beside the other columns' fits", () => {
			const SHORT_BY = 100;
			let fits: number;

			beforeEach(async () => {
				observeListAt(1608);
				const wide = await openReadGraph();
				fits = sizedTotal(wide.container);
				wide.unmount();
				observeListAt(fits + 2 * TABLE_INSET_X + MESSAGE_FIT - SHORT_BY);
			});

			it("leaves the fits alone while every summary shows whole", async () => {
				const { container } = await openReadGraph();

				expect(sizedTotal(container)).toBe(fits);
			});

			it("narrows them for a summary that would be cut", async () => {
				host.seedCommits([
					makeCommit({ oid: "c".repeat(40), summary: "long ".repeat(40) }),
				]);

				const { container } = await openReadGraph();

				expect(sizedTotal(container)).toBeLessThan(fits);
			});
		});

		it("narrows the fits to make room for a dragged column", async () => {
			observeListAt(648);
			const { container } = await openReadGraph();

			await dragColumn(container, "ref", 60);

			expect(sizedTotal(container)).toBe(columnRoomIn(648));
		});

		it("stops a right-hand column's drag where Message reaches its floor", async () => {
			observeListAt(1608);
			const { container } = await openReadGraph();

			await dragColumn(container, "diff", -3000);

			expect(sizedTotal(container)).toBe(columnRoomIn(1608));
		});

		it("stops a key where Message reaches its floor", async () => {
			observeListAt(1608);
			const { container } = await openReadGraph();
			await dragColumn(container, "diff", -3000);

			await pressOnColumn(container, "diff", "ArrowLeft");

			expect(sizedTotal(container)).toBe(columnRoomIn(1608));
		});

		it("tells assistive tech the widest Message's floor leaves a right-hand column", async () => {
			observeListAt(1608);

			const { container } = await openReadGraph();

			const others = sizedTotal(container) - columnWidth(container, "diff");
			expect(resizeHandle(container, "diff")).toHaveAttribute(
				"aria-valuemax",
				`${columnRoomIn(1608) - others}`,
			);
		});

		it("leaves a hidden column out of the budget", async () => {
			observeListAt(1608);
			const wide = await openReadGraph();
			const fit = columnWidth(wide.container, "sha");
			wide.unmount();
			observeListAt(608);

			const { container } = await openReadGraph({
				columnVisibility: columnsHiding("ref"),
			});

			expect(columnWidth(container, "sha")).toBe(fit);
		});

		it("gives the columns back their fits when the list widens", async () => {
			observeListAt(1608);
			const wide = await openReadGraph();
			const fits = sizedTotal(wide.container);
			wide.unmount();
			const list = observeListAt(448);
			const { container } = await openReadGraph();

			await list.resize(1608);

			expect(sizedTotal(container)).toBe(fits);
		});
	});

	describe("when Author is too narrow for a few letters of a name", () => {
		beforeEach(() => {
			host.seedCommits([
				makeCommit({ oid: "c".repeat(40), author_name: "Grace Hopper" }),
			]);
		});

		it("shows the avatar alone", async () => {
			const { container } = await openReadGraph();

			await dragColumn(container, "author", 3000);

			expect(within(container).getByText("Grace Hopper")).not.toBeVisible();
		});

		it("shows the name again once a few letters fit", async () => {
			const { container } = await openReadGraph();
			await dragColumn(container, "author", 3000);

			await dragColumn(container, "author", -100);

			expect(within(container).getByText("Grace Hopper")).toBeVisible();
		});
	});
});
