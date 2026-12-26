import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { REPO_A, RestoredApp } from "./__tests__/helpers/app/restored-app.js";
import { listedFile } from "./__tests__/helpers/listed-file.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import { COMMIT_READ_MOMENT_MS } from "./lib/repo/commit-selection.svelte.js";

const FILE = "src/a.ts";

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
	app.commits.seed(REPO_A, "commit-a", FILE);
});

describe(App, () => {
	describe("view settings", () => {
		it.each([
			{ setting: "file view", key: "tree_view_enabled" },
			{ setting: "column choice", key: "column_visibility" },
		])(
			"shows no repository before the saved $setting is read",
			async ({ key }) => {
				const read = app.holdPreferenceRead(key);

				app.start();
				await read.entered;
				await repliesShown();

				expect(screen.queryByTestId("commit-row")).toBeNull();
			},
		);

		it("shows a commit's files in the saved view when they arrive late", async () => {
			app.savePreferences({ tree_view_enabled: true });
			app.start();
			const row = await screen.findByTestId("commit-row");
			const files = app.host.holdNextReply("list_commit_files");
			await fireEvent.click(row);
			await files.entered;
			app.clock.advanceBy(COMMIT_READ_MOMENT_MS);
			await repliesShown();
			app.holdPreferenceRead("tree_view_enabled");

			files.release([listedFile(FILE)]);
			const commit = await screen.findByTestId("commit-detail");
			await repliesShown();

			expect(within(commit).getByRole("tree")).toBeVisible();
		});

		it("counts no changed lines for a Diff column the user hid", async () => {
			app.savePreferences({ column_visibility: { diff: false } });

			app.start();
			await screen.findByTestId("commit-row");
			await repliesShown();

			expect(app.paths("get_commit_stats")).toEqual([]);
			expect(app.paths("get_wip_diff_stats")).toEqual([]);
		});
	});
});
