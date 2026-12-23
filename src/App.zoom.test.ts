import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import {
	pressCommandWith,
	RestoredApp,
} from "./__tests__/helpers/restored-app.js";

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
});

describe("App zoom", () => {
	it("keeps the zoom a shortcut set before the saved level arrives", async () => {
		const read = app.holdPreferenceRead("zoom_level");
		app.start();
		await read.entered;

		await pressCommandWith("=");
		read.release(1.3);
		await repliesShown();

		expect(app.host.webview.zoom).toBe(1.1);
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
			expect(screen.getByText("Could not save the zoom level")).toBeVisible();
		});
	});

	it("reports a zoom the window refuses", async () => {
		app.host.webview.refuseZoom("webview not found");

		app.start();
		await repliesShown();

		expect(screen.getByText("Could not change the zoom")).toBeVisible();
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
			expect(screen.getByText("Could not load the zoom level")).toBeVisible();
		});
	});
});
