import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { chipOf, strip } from "../../src/__tests__/helpers/tab-strip-parts.js";
import {
	deltaTabs,
	onDelta,
	openInNewTab,
	openShownTabMenu,
	remembered,
} from "./drivers/machine-tabs.js";
import { launch } from "./drivers/saved-tabs.js";
import { closeTab } from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("a repository moved between machine groups", () => {
	afterEach(teardown);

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
		await fireEvent.contextMenu(chipOf("delta"));
		await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));
		await app.settled();

		await openInNewTab(app, tab("Third"), alone("Third"));

		expect(strip()).toEqual([alone("Second"), "First", alone("Third")]);
	});
});
