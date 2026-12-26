import { screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { pressMenuKey } from "./drivers/dom.js";
import type { AppDriver } from "./drivers/index.js";
import { offeredMenu } from "./drivers/offered-menu.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const TOPIC: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "1" },
		{ step: "commit", message: "first" },
		{ step: "branch", name: "topic" },
		{ step: "file", path: "a.txt", content: "2" },
		{ step: "commit", message: "second" },
	],
};

describe("the menu key", () => {
	let app: AppDriver;

	beforeEach(async () => {
		app = await setup({ repo: TOPIC });
		await app.repo.open();
	});
	afterEach(teardown);

	it("opens a branch's menu on its row", async () => {
		const sidebar = await screen.findByRole("complementary");
		const row = await within(sidebar).findByRole("button", { name: "topic" });

		pressMenuKey(row, "Shift+F10");

		await expect(offeredMenu(app)).resolves.toContain("Checkout topic");
	});

	it("opens the selected commit's menu on the graph", async () => {
		await app.repo.selectCommit("first");
		const graph = screen.getByRole("listbox", { name: "Commits" });

		pressMenuKey(graph, "Shift+F10");

		await expect(offeredMenu(app)).resolves.toContain("Cherry-pick");
	});

	it("opens a tab's menu on the tab", async () => {
		const tabs = screen.getByRole("tablist", { name: "Repository tabs" });

		pressMenuKey(within(tabs).getByRole("tab"), "ContextMenu");

		await expect(offeredMenu(app)).resolves.toContain("Close Others");
	});

	it("leaves a text field its own menu", () => {
		const field = screen.getByRole("textbox", { name: /Filter branches/ });

		expect(pressMenuKey(field, "Shift+F10")).toBe(false);
	});
});
