import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { REPO_A, RestoredApp } from "./__tests__/helpers/app/restored-app.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
	app.commits.seed(REPO_A, "commit-a", "a.ts");
});

describe(App, () => {
	describe("fonts", () => {
		it("draws a repository in the saved font from its first row", async () => {
			app.savePreferences({ interface_font: "Inter" });

			app.start();
			await screen.findByTestId("commit-row");

			expect(
				document.documentElement.style.getPropertyValue("--font-sans"),
			).toBe('"Inter", var(--default-sans)');
		});

		it("shows no repository before the fonts it is drawn in are known", async () => {
			const read = app.holdPreferenceRead("interface_font");

			app.start();
			await read.entered;
			await repliesShown();

			expect(screen.queryByTestId("commit-row")).toBeNull();
		});

		it("shows the repository once the fonts arrive", async () => {
			const read = app.holdPreferenceRead("interface_font");
			app.start();
			await read.entered;

			read.release(null);

			expect(await screen.findByTestId("commit-row")).toBeVisible();
		});

		it("opens the repository and reports fonts it could not read", async () => {
			app.refusePreferenceRead("text_font");

			app.start();

			expect(await screen.findByTestId("commit-row")).toBeVisible();
			expect(
				await screen.findByText(
					"Could not load your fonts: could not read text_font",
				),
			).toBeVisible();
		});
	});
});
