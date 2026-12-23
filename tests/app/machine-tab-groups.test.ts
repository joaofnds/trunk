import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { NO_MACHINES } from "../../src/lib/tabs/machine-groups.js";
import { openContextMenu } from "./drivers/dom.js";
import {
	closeTab,
	deltaTabs,
	machineGroupingSwitch,
	onDelta,
	openInNewTab,
	openShownTabMenu,
	remembered,
	turnOffMachineGrouping,
} from "./drivers/machine-tabs.js";
import { launch, relaunch } from "./drivers/saved-tabs.js";
import {
	chip,
	closedChip,
	closeGroup,
	laneOf,
	openTabMenu,
	selectedTab,
	strip,
} from "./drivers/tab-strip.js";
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
		await fireEvent.contextMenu(chip("delta"));
		await fireEvent.click(screen.getByRole("button", { name: "Green" }));
		await closeGroup(app, "delta");
		await openContextMenu(
			closedChip("delta"),
			app.contextMenu,
			"the closed delta chip",
		);
		app.contextMenu.choose("Forget Group");
		await app.settled();

		await openInNewTab(app, tab("Third"), folder("Third"));

		expect(laneOf(chip("delta"))).toBe("var(--lane-4)");
	});

	it("opens a repository moved out of its machine's group outside it again", async () => {
		const { app, tab, folder, alone } = await onDelta([
			"First",
			"Second",
			"Third",
		]);
		await launch(app, {
			open: [tab("Second"), tab("Third"), tab("First")],
			groups: [{ ...deltaTabs, members: ["second", "third"] }],
			machines: remembered,
			active: "first",
		});
		await openShownTabMenu(app, folder("Third"));
		app.contextMenu.choose("Move Right");
		await app.settled();
		await closeTab(app, alone("Third"));

		await openInNewTab(app, tab("Third"), alone("Third"));

		expect(strip()).toEqual([
			"[delta, 1 tab]",
			folder("Second"),
			"First",
			alone("Third"),
		]);
	});

	it("opens a repository moved back into its machine's group inside it again", async () => {
		const { app, tab, folder, alone } = await onDelta([
			"First",
			"Second",
			"Third",
		]);
		await launch(app, {
			open: [tab("Second"), tab("First"), tab("Third")],
			groups: [deltaTabs],
			machines: { ...remembered, placed: [tab("Third").repoPath ?? ""] },
			active: "first",
		});
		await openShownTabMenu(app, alone("Third"));
		app.contextMenu.choose('Add to Group "delta"');
		await app.settled();
		await closeTab(app, folder("Third"));

		await openInNewTab(app, tab("Third"), folder("Third"));

		expect(strip()).toEqual([
			"[delta, 2 tabs]",
			folder("Second"),
			folder("Third"),
			"First",
		]);
	});

	it("makes no group again for a machine whose group the user ungrouped", async () => {
		const { app, tab, alone } = await onDelta(["First", "Second", "Third"]);
		await launch(app, {
			open: [tab("Second"), tab("First")],
			groups: [deltaTabs],
			machines: remembered,
			active: "first",
		});
		await fireEvent.contextMenu(chip("delta"));
		await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));
		await app.settled();

		await openInNewTab(app, tab("Third"), alone("Third"));

		expect(strip()).toEqual([alone("Second"), "First", alone("Third")]);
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

		expect(laneOf(chip("Unnamed group"))).toBe("var(--lane-1)");
	});

	describe("with Group each machine's tabs off", () => {
		it("makes no group and leaves the machines' groups as they are", async () => {
			const { app, tab, folder, alone } = await onDelta([
				"First",
				"Second",
				"Third",
			]);
			await launch(app, {
				open: [tab("Second"), tab("First")],
				groups: [deltaTabs],
				machines: remembered,
				active: "first",
			});
			await turnOffMachineGrouping(app);

			await openInNewTab(app, tab("Third"), alone("Third"));

			expect(strip()).toEqual([
				"[delta, 1 tab]",
				folder("Second"),
				"First",
				alone("Third"),
			]);
		});

		it("stays off across a relaunch", async () => {
			const { app, tab } = await onDelta(["First"]);
			await launch(app, { open: [tab("First")], machines: NO_MACHINES });
			await turnOffMachineGrouping(app);

			await relaunch(app);
			const grouping = await machineGroupingSwitch(app);

			expect(grouping.getAttribute("aria-checked")).toBe("false");
		});

		it("gathers nothing at the first launch", async () => {
			const { app, tab, alone } = await onDelta(["First", "Second"]);
			await app.seedPref("group_machine_tabs", false);

			await launch(app, { open: [tab("First"), tab("Second")] });

			expect(strip()).toEqual(["First", alone("Second")]);
		});
	});

	it("gathers the tabs saved before machines had groups at the first launch", async () => {
		const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);

		await launch(app, { open: [tab("First"), tab("Second"), tab("Third")] });

		expect(strip()).toEqual([
			"First",
			"[delta, 2 tabs]",
			folder("Second"),
			folder("Third"),
		]);
	});

	it("leaves the tabs where they are once the machines' groups were saved", async () => {
		const { app, tab, alone } = await onDelta(["First", "Second"]);

		await launch(app, {
			open: [tab("First"), tab("Second")],
			machines: NO_MACHINES,
		});

		expect(strip()).toEqual(["First", alone("Second")]);
	});
});
