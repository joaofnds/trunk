import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupWithDeltaAway } from "./__tests__/helpers/app/startup-with-delta-away.js";
import { inShownTab } from "./__tests__/helpers/in-shown-tab.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("a tab whose machine is away at the launch", () => {
		let app: StartupWithDeltaAway;

		beforeEach(() => {
			app = new StartupWithDeltaAway();
		});

		it("says its repository opens once the machine is connected", async () => {
			await app.launchAway();

			const says = screen.getAllByText(
				"This repository opens once delta is connected.",
			);
			expect(inShownTab(says)).toBeVisible();
		});

		it("is not let go of, so its machine is still tried", async () => {
			await app.launchAway();

			expect(app.paths("close_repo")).toEqual([]);
		});

		it("offers nothing to do in the repository", async () => {
			await app.launchAway();

			expect(
				screen.queryByRole("button", { name: "Push" }),
			).not.toBeInTheDocument();
		});

		it("lets the repositories of this Mac open behind it", async () => {
			await app.launchAway();

			await app.prepareNextRepository();

			expect(app.paths("open_repo")).toEqual([app.onScreen, "/here"]);
		});

		it("does not keep an update from being verified", async () => {
			await app.launchAway();

			expect(app.host.count("updates_ready")).toBe(1);
		});

		it("opens every one of them once the machine is connected", async () => {
			await app.launchAway();
			await app.prepareNextRepository();
			app.deltaComesBack();

			await app.connected();
			await app.historyShown();
			await app.prepareNextRepository();

			expect(app.paths("open_repo").slice(2)).toEqual([
				app.onScreen,
				app.behind,
			]);
		});

		it("opens though the machine was said to be connected before the refusal came", async () => {
			const opening = app.host.holdNextReply("open_repo");
			app.start();
			await opening.entered;
			await app.connected();
			opening.reject(app.refusal);
			await repliesShown();
			app.deltaComesBack();

			await app.waitForTheNextTry();
			await app.connected();
			await app.historyShown();

			expect(app.paths("open_repo")).toEqual([
				app.onScreen,
				"/here",
				app.onScreen,
			]);
		});
	});
});
