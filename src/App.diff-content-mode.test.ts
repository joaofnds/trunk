import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { openDiffOf } from "./__tests__/helpers/app/one-file-commits.js";
import {
	openADiffInEachTab,
	REPO_A,
	REPO_B,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("diff content mode", () => {
		describe("while the saved mode is being read", () => {
			it("shows the repository as loading", async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				const read = app.holdPreferenceRead("diff_content_mode");

				app.start();
				await read.entered;
				await repliesShown();

				expect(screen.getByText("Loading repository…")).toBeVisible();
				expect(
					screen.queryByRole("button", { name: "Open Repository" }),
				).toBeNull();
			});

			it("shows the repository once the mode arrives", async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				const read = app.holdPreferenceRead("diff_content_mode");
				app.start();
				await read.entered;

				read.release("hunk");

				expect(await screen.findByTestId("commit-row")).toBeVisible();
			});
		});

		describe("when the mode cannot be saved", () => {
			beforeEach(async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				app.refusePreferenceWrite("diff_content_mode");
				app.start();
				await openDiffOf("a.ts");

				await fireEvent.click(
					screen.getByRole("button", { name: "Show full file" }),
				);
				await repliesShown();
			});

			it("shows the mode picked", () => {
				expect(screen.getByText(`FULL ${REPO_A}`)).toBeVisible();
			});

			it("reports the failure", () => {
				expect(
					screen.getByText(
						"Could not save diff content mode: could not write diff_content_mode",
					),
				).toBeVisible();
			});
		});

		describe("when the saved mode cannot be read", () => {
			beforeEach(async () => {
				const app = RestoredApp.withOneTab();
				app.commits.seed(REPO_A, "commit-a", "a.ts");
				app.refusePreferenceRead("diff_content_mode");

				app.start();
				await openDiffOf("a.ts");
			});

			it("shows hunks", () => {
				expect(screen.getByText(`HUNK ${REPO_A}`)).toBeVisible();
			});

			it("reports the failure", () => {
				expect(
					screen.getByText(
						"Could not load diff content mode: could not read diff_content_mode",
					),
				).toBeVisible();
			});
		});

		describe("when two tabs show full files and one switches to hunks", () => {
			let app: RestoredApp;

			beforeEach(async () => {
				app = RestoredApp.withTwoTabs();
				app.savePreferences({ diff_content_mode: "full" });
				app.commits.leaveHunksUnanswered();
				await openADiffInEachTab(app);
				await app.showTab("A");

				await fireEvent.click(
					screen.getAllByRole("button", { name: "Show hunks" })[0],
				);
				await repliesShown();
			});

			it("asks for the hunks of both open diffs", () => {
				expect(
					app.commits.repositoriesAskedFor((options) => !options.showFullFile),
				).toEqual([REPO_A, REPO_B]);
			});

			it("takes both full files down before the hunks arrive", () => {
				expect(screen.queryByText(/^FULL/)).toBeNull();
			});

			it("saves the mode", () => {
				expect(app.savedPreference("diff_content_mode")).toBe("hunk");
			});

			it("opens the next diff on its hunks", async () => {
				app.commits.answerEveryDiff();
				await fireEvent.click(screen.getAllByLabelText("Close diff")[0]);

				await fireEvent.click(await screen.findByText("a.ts"));

				expect(await screen.findByText(`HUNK ${REPO_A}`)).toBeVisible();
			});
		});

		describe("when two tabs show hunks and one switches to the full file", () => {
			let app: RestoredApp;

			beforeEach(async () => {
				app = RestoredApp.withTwoTabs();
				app.commits.leaveFullFilesUnanswered();
				await openADiffInEachTab(app);
				await app.showTab("A");

				await fireEvent.click(
					screen.getAllByRole("button", { name: "Show full file" })[0],
				);
				await repliesShown();
			});

			it("asks for the full file of both open diffs", () => {
				expect(
					app.commits.repositoriesAskedFor((options) => options.showFullFile),
				).toEqual([REPO_A, REPO_B]);
			});

			it("takes both diffs' hunks down before the full files arrive", () => {
				expect(screen.queryByText(/^HUNK/)).toBeNull();
			});
		});
	});
});
