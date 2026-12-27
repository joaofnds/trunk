import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	pressCommandWith,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import { makeCommit } from "./__tests__/helpers/factories.js";
import { graphOf } from "./__tests__/helpers/graph-commits.js";
import { paneWidth } from "./__tests__/helpers/pane-divider.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { runOnPlatform } from "./__tests__/helpers/run-on-platform.js";
import App from "./App.svelte";

let app: RestoredApp;

beforeEach(async () => {
	app = RestoredApp.withOneTab();
	app.host.seedGraph(
		graphOf([
			makeCommit({ oid: "child", summary: "child of the history" }),
			makeCommit({ oid: "history", summary: "restored history" }),
			makeCommit({ oid: "parent", summary: "parent of the history" }),
		]),
	);
	await app.launch();
});

describe(App, () => {
	describe("a pane shortcut", () => {
		it.each([
			{ key: "j", pane: "sidebar" },
			{ key: "k", pane: "detail pane" },
		] as const)(
			"collapses the $pane on Cmd+$key and leaves the selection where it is",
			async ({ key, pane }) => {
				await app.selectedHistoryRow();
				await repliesShown();

				await pressCommandWith(key);
				await repliesShown();

				expect(paneWidth(pane)).toBe(0);
				expect(app.host.sent("get_commit_detail")).toEqual([
					expect.objectContaining({ oid: "history" }),
				]);
			},
		);

		it("collapses the detail pane on Ctrl+K outside a text field on macOS", async () => {
			runOnPlatform("MacIntel");

			await fireEvent.keyDown(window, { key: "k", ctrlKey: true });

			expect(paneWidth("detail pane")).toBe(0);
		});

		describe("in a text field", () => {
			let field: HTMLElement;

			beforeEach(() => {
				field = screen.getByRole("textbox", { name: "Summary" });
				field.focus();
			});

			it.each(["j", "k"])(
				"leaves Ctrl+%s to the field on macOS",
				async (key) => {
					runOnPlatform("MacIntel");

					const typed = await fireEvent.keyDown(field, { key, ctrlKey: true });

					expect(typed).toBe(true);
				},
			);

			it.each([
				{ keys: "Cmd+K", platform: "MacIntel", modifier: { metaKey: true } },
				{ keys: "Ctrl+K", platform: "Win32", modifier: { ctrlKey: true } },
			])(
				"collapses the detail pane on $keys on $platform",
				async ({ platform, modifier }) => {
					runOnPlatform(platform);

					await fireEvent.keyDown(field, { key: "k", ...modifier });

					expect(paneWidth("detail pane")).toBe(0);
				},
			);
		});
	});
});
