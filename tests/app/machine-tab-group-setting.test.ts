import { afterEach, describe, expect, it } from "vitest";
import { strip } from "../../src/__tests__/helpers/tab-strip-parts.js";
import { NO_MACHINES } from "../../src/lib/tabs/machine-groups.js";
import {
	deltaTabs,
	machineGroupingSwitch,
	onDelta,
	openInNewTab,
	remembered,
	turnOffMachineGrouping,
} from "./drivers/machine-tabs.js";
import { launch, relaunch } from "./drivers/saved-tabs.js";
import { teardown } from "./harness/index.js";

describe("grouping each machine's tabs", () => {
	afterEach(teardown);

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
