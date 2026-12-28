import { fireEvent } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	closedChipOf,
	strip,
} from "../../src/__tests__/helpers/tab-strip-parts.js";
import { closedWork } from "../../src/__tests__/helpers/work-group.js";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/reconnect-wait.js";
import { NO_MACHINES } from "../../src/lib/tabs/machine-groups.js";
import { launchedWithDeltaAway, onDelta } from "./drivers/machine-tabs.js";
import { launch } from "./drivers/saved-tabs.js";
import { teardown } from "./harness/index.js";

describe("a launch while the machine of its tabs is away", () => {
	afterEach(teardown);

	it("keeps the tabs, and says the machine is not connected, with why", async () => {
		const { app, alone } = await launchedWithDeltaAway();

		await expect(app.connectionBand.saysWhyNotConnected()).resolves.toEqual({
			says: "Not connected to delta.",
			reason: "It could not be reached.",
			next: "Trunk tries again by itself.",
			offers: ["Retry"],
		});
		expect(strip()).toEqual([alone("Second"), alone("Third"), "First"]);
	});

	it("shows the commits with no gesture once the machine answers", async () => {
		const { app } = await launchedWithDeltaAway();
		await app.connectionBand.saysWhyNotConnected();

		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil(
			"the commits of the repository on delta",
			() => app.repo.commitRows().length > 0,
		);
		expect(app.connectionBand.notConnected()).toBeNull();
	});

	it("closes the tab of a repository that is gone once the machine answers", async () => {
		const { app, tab } = await onDelta(["First", "Second"]);
		await app.machines.deltaStopsAnswering();
		await launch(app, {
			open: [
				{ ...tab("Second"), repoPath: "tailnet://delta/gone" },
				tab("First"),
			],
			machines: NO_MACHINES,
		});
		await app.connectionBand.saysWhyNotConnected();

		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await expect(
			app.elapseUntil("why the tab closed", () => app.toasts().at(0)),
		).resolves.toBe(
			"Closed the tab for Second because it could not be opened: There is no folder at /gone",
		);
		expect(strip()).toEqual(["First"]);
	});

	it("keeps the tabs of a group reopened before the machine answers", async () => {
		const { app, tab, alone } = await onDelta(["First", "Second", "Third"]);
		await app.machines.deltaStopsAnswering();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(tab("Second"), tab("Third"))],
			machines: NO_MACHINES,
		});

		await fireEvent.click(closedChipOf("work"));
		await app.connectionBand.saysWhyNotConnected();

		expect(strip()).toEqual([
			"First",
			"[work, 2 tabs]",
			alone("Second"),
			alone("Third"),
		]);
	});
});
