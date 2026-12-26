import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	chipOf,
	closedChipOf,
	laneOf,
	selectedTab,
	strip,
} from "../../src/__tests__/helpers/tab-strip-parts.js";
import { NO_MACHINES } from "../../src/lib/tabs/machine-groups.js";
import { openContextMenu } from "./drivers/dom.js";
import {
	deltaTabs,
	onDelta,
	openInNewTab,
	remembered,
} from "./drivers/machine-tabs.js";
import { launch } from "./drivers/saved-tabs.js";
import { closeGroup, openTabMenu } from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("a machine's tab group", () => {
	afterEach(teardown);

	it("makes the group of a machine for the first repository opened on it", async () => {
		const { app, tab, folder } = await onDelta(["First", "Second"]);
		await launch(app, { open: [tab("First")], machines: NO_MACHINES });

		await openInNewTab(app, tab("Second"), folder("Second"));

		expect(strip()).toEqual(["First", "[delta, 1 tab]", folder("Second")]);
	});

	it("puts a repository at the end of its machine's group and unfolds it", async () => {
		const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
		await launch(app, {
			open: [tab("Second"), tab("First")],
			groups: [{ ...deltaTabs, folded: true }],
			machines: remembered,
			active: "first",
		});

		await openInNewTab(app, tab("Third"), folder("Third"));

		expect(strip()).toEqual([
			"[delta, 2 tabs]",
			folder("Second"),
			folder("Third"),
			"First",
		]);
	});

	it("reopens a machine's closed group whole with the repository at its end", async () => {
		const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
		const { members: _, folded: __, ...closed } = deltaTabs;
		await launch(app, {
			open: [tab("First")],
			closed: [{ ...closed, after: "first", tabs: [tab("Second")] }],
			machines: remembered,
		});

		await openInNewTab(app, tab("Third"), folder("Third"));

		expect({ strip: strip(), selected: selectedTab() }).toEqual({
			strip: ["First", "[delta, 2 tabs]", folder("Second"), folder("Third")],
			selected: folder("Third"),
		});
	});

	it("makes a machine's group again in the color the user gave it", async () => {
		const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
		await launch(app, {
			open: [tab("First"), tab("Second")],
			groups: [deltaTabs],
			machines: remembered,
		});
		await fireEvent.contextMenu(chipOf("delta"));
		await fireEvent.click(screen.getByRole("button", { name: "Green" }));
		await closeGroup(app, "delta");
		await openContextMenu(
			closedChipOf("delta"),
			app.contextMenu,
			"the closed delta chip",
		);
		app.contextMenu.choose("Forget Group");
		await app.settled();

		await openInNewTab(app, tab("Third"), folder("Third"));

		expect(laneOf(chipOf("delta"))).toBe("var(--lane-4)");
	});

	it("gives a new group a color no machine keeps", async () => {
		const { app, tab } = await onDelta(["First"]);
		await launch(app, {
			open: [tab("First")],
			machines: {
				...NO_MACHINES,
				groups: [{ machine: "delta", group: "gone", color: 0 }],
			},
		});
		await openTabMenu(app, "First");

		app.contextMenu.choose("Add to New Group");
		await app.settled();

		expect(laneOf(chipOf("Unnamed group"))).toBe("var(--lane-1)");
	});
});
