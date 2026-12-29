import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	pressCommandWith,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
});

describe(App, () => {
	describe("zoom", () => {
		it("keeps the zoom a shortcut set before the saved level arrives", async () => {
			const read = app.holdPreferenceRead("zoom_level");
			app.start();
			await read.entered;

			await pressCommandWith("=");
			read.release(1.3);
			await repliesShown();

			expect(app.host.webview.zoom).toBe(1.1);
		});

		it.each([
			["shrinks the page", { saved: 1, key: "-", zoom: 0.9 }],
			["draws it no larger than three times", { saved: 3, key: "=", zoom: 3 }],
			["draws it no smaller than half", { saved: 0.5, key: "-", zoom: 0.5 }],
			["draws it at its own size again", { saved: 1.4, key: "0", zoom: 1 }],
		])("%s", async (_, { saved, key, zoom }) => {
			app.savePreferences({ zoom_level: saved });
			app.start();
			await repliesShown();

			await pressCommandWith(key);
			await repliesShown();

			expect(app.host.webview.zoom).toBe(zoom);
			expect(app.savedPreference("zoom_level")).toBe(zoom);
		});

		it("centers the window's traffic lights in a top bar the zoom made taller", async () => {
			app.start();
			await repliesShown();

			await pressCommandWith("=");
			await repliesShown();

			expect(app.host.sent("set_traffic_light_zoom").at(-1)).toEqual({
				zoom: 1.1,
			});
		});

		describe("when the level cannot be saved", () => {
			beforeEach(async () => {
				app.refusePreferenceWrite("zoom_level");
				app.start();
				await repliesShown();

				await pressCommandWith("=");
				await repliesShown();
			});

			it("zooms in", () => {
				expect(app.host.webview.zoom).toBe(1.1);
			});

			it("reports the failure", () => {
				expect(
					screen.getByText(
						"Could not save the zoom level: could not write zoom_level",
					),
				).toBeVisible();
			});
		});

		it("reports a zoom the window refuses", async () => {
			app.host.webview.refuseZoom("webview not found");

			app.start();
			await repliesShown();

			expect(
				screen.getByText("Could not change the zoom: webview not found"),
			).toBeVisible();
		});

		describe("when the saved level cannot be read", () => {
			beforeEach(async () => {
				app.refusePreferenceRead("zoom_level");

				app.start();
				await repliesShown();
			});

			it("stays at the default zoom", () => {
				expect(app.host.webview.zoom).toBe(1);
			});

			it("reports the failure", () => {
				expect(
					screen.getByText(
						"Could not load the zoom level: could not read zoom_level",
					),
				).toBeVisible();
			});
		});
	});
});
