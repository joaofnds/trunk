import { within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import {
	columnWidth,
	doubleClickColumn,
	dragColumn,
	headerCell,
	hideColumns,
	observeListAt,
	pressOnColumn,
	resizeHandle,
	SIZED_COLUMNS,
	sizedTotal,
} from "../../__tests__/helpers/graph-columns.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { INSTALLED_FAMILY } from "../../__tests__/helpers/text-canvas.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import { TABLE_INSET_X } from "../../lib/graph/graph-constants.js";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

async function openColumns() {
	const { container, unmount } = openGraph();
	await repliesShown();

	return { container, unmount };
}

describe("a column's fit", () => {
	it("comes back when the user double-clicks a column they sized", async () => {
		const { container } = await openColumns();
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

	/** What each sized column is laid out by, its header drawn as a word or as an
	 *  icon, and the branch labels as the pills cut them. */
	function layoutOf(container: HTMLElement) {
		return {
			columns: SIZED_COLUMNS.map((column) => ({
				column,
				width: columnWidth(container, column),
				floor: resizeHandle(container, column).getAttribute("aria-valuemin"),
				header: headerCell(container, column).textContent?.trim(),
			})),
			pills: container.querySelector(".overlay-pills")?.textContent,
		};
	}

	it("lays an open graph out as one opened in the new fonts", async () => {
		await drawPageIn(INSTALLED);
		const fresh = await openColumns();
		const expected = layoutOf(fresh.container);
		fresh.unmount();
		await drawPageIn({});
		const { container } = await openColumns();
		expect(layoutOf(container)).not.toEqual(expected);

		await drawPageIn(INSTALLED);

		expect(layoutOf(container)).toEqual(expected);
	});

	it("widens a column the user sized once it is under its new floor", async () => {
		const { container } = await openColumns();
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
		const { container } = await openColumns();
		await dragColumn(container, "sha", -300);
		const dragged = columnWidth(container, "sha");

		await drawPageIn(INSTALLED);

		expect(columnWidth(container, "sha")).toBe(dragged);
	});
});

describe("inside a list of known width", () => {
	/** What a list `width` wide leaves its sized columns beside Message's floor. */
	function roomIn(width: number): number {
		return width - 2 * TABLE_INSET_X - MESSAGE_FLOOR;
	}

	it("fits the sized columns into what Message's floor leaves of the row", async () => {
		observeListAt(528);

		const { container } = await openColumns();

		expect(sizedTotal(container)).toBe(roomIn(528));
	});

	// A user width sits outside the budget, so the fits yield to it rather than
	// pushing Message under its floor.
	it("narrows the fits to make room for a dragged column", async () => {
		observeListAt(648);
		const { container } = await openColumns();

		await dragColumn(container, "ref", 60);

		expect(sizedTotal(container)).toBe(roomIn(648));
	});

	// Message cannot shrink past its floor, so the leading edge of a column right of
	// it stops there rather than leaving the pointer.
	it("stops a right-hand column's drag where Message reaches its floor", async () => {
		observeListAt(1608);
		const { container } = await openColumns();

		await dragColumn(container, "diff", -3000);

		expect(sizedTotal(container)).toBe(roomIn(1608));
	});

	it("stops a key where Message reaches its floor", async () => {
		observeListAt(1608);
		const { container } = await openColumns();
		await dragColumn(container, "diff", -3000);

		await pressOnColumn(container, "diff", "ArrowLeft");

		expect(sizedTotal(container)).toBe(roomIn(1608));
	});

	it("tells assistive tech the widest Message's floor leaves a right-hand column", async () => {
		observeListAt(1608);

		const { container } = await openColumns();

		const others = sizedTotal(container) - columnWidth(container, "diff");
		expect(resizeHandle(container, "diff")).toHaveAttribute(
			"aria-valuemax",
			`${roomIn(1608) - others}`,
		);
	});

	it("leaves a hidden column out of the budget", async () => {
		observeListAt(1608);
		const wide = await openColumns();
		const fit = columnWidth(wide.container, "sha");
		wide.unmount();
		observeListAt(608);
		hideColumns(host, "ref");

		const { container } = await openColumns();

		expect(columnWidth(container, "sha")).toBe(fit);
	});

	it("gives the columns back their fits when the list widens", async () => {
		observeListAt(1608);
		const wide = await openColumns();
		const fits = sizedTotal(wide.container);
		wide.unmount();
		const list = observeListAt(448);
		const { container } = await openColumns();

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
		const { container } = await openColumns();

		await dragColumn(container, "author", 3000);

		expect(within(container).getByText("Grace Hopper")).not.toBeVisible();
	});

	it("shows the name again once a few letters fit", async () => {
		const { container } = await openColumns();
		await dragColumn(container, "author", 3000);

		await dragColumn(container, "author", -100);

		expect(within(container).getByText("Grace Hopper")).toBeVisible();
	});
});
