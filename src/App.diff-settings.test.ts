import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	openADiffInEachTab,
	REPO_A,
	REPO_B,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import {
	ignoreWhitespaceInTheSecondDiff,
	whitespaceIgnoredInEachDiff,
} from "./__tests__/helpers/more-view-options.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("diff settings", () => {
		describe("while the saved settings are being read", () => {
			it("shows the repository as loading in its own tab", async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				const read = app.holdPreferenceRead("diff_ignore_whitespace");

				app.start();
				await read.entered;
				await repliesShown();

				expect(screen.getByRole("tab", { name: "A" })).toBeInTheDocument();
				expect(screen.getByText("Loading repository…")).toBeVisible();
				expect(
					screen.queryByRole("button", { name: "Open Repository" }),
				).toBeNull();
			});

			it("shows the repository once they arrive", async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				const read = app.holdPreferenceRead("diff_ignore_whitespace");
				app.start();
				await read.entered;

				read.release(false);

				expect(await screen.findByTestId("commit-row")).toBeVisible();
			});
		});

		it("opens the repository and reports settings it could not read", async () => {
			const app = RestoredApp.withOneTab();
			app.commits.seed(REPO_A, "commit-a", "a.ts");
			app.refusePreferenceRead("diff_word_wrap");

			app.start();

			expect(await screen.findByTestId("commit-row")).toBeVisible();
			expect(
				await screen.findByText(
					"Could not load diff settings: could not read diff_word_wrap",
				),
			).toBeVisible();
		});

		describe("when one of two open diffs ignores whitespace", () => {
			let app: RestoredApp;

			beforeEach(async () => {
				app = RestoredApp.withTwoTabs();
				await openADiffInEachTab(app);

				await ignoreWhitespaceInTheSecondDiff(app.host);
			});

			it("asks for both diffs again", () => {
				expect(
					app.commits
						.repositoriesAskedFor((options) => options.ignoreWhitespace)
						.toSorted(),
				).toEqual([REPO_A, REPO_B]);
			});

			it("shows it ignored in both", async () => {
				expect(await whitespaceIgnoredInEachDiff(app.host)).toEqual([
					true,
					true,
				]);
			});

			it("saves it for the next launch", () => {
				expect(app.savedPreference("diff_ignore_whitespace")).toBe(true);
			});
		});

		describe("when a changed setting cannot be saved", () => {
			let app: RestoredApp;

			beforeEach(async () => {
				app = RestoredApp.withTwoTabs();
				app.refusePreferenceWrite("diff_ignore_whitespace");
				await openADiffInEachTab(app);

				await ignoreWhitespaceInTheSecondDiff(app.host);
			});

			it("reports the failure", () => {
				expect(
					screen.getByText(
						"Could not save diff settings: could not write diff_ignore_whitespace",
					),
				).toBeVisible();
			});

			it("keeps the setting in both diffs", async () => {
				expect(await whitespaceIgnoredInEachDiff(app.host)).toEqual([
					true,
					true,
				]);
			});
		});
	});
});
