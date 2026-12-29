import { setImmediate as nextTurn } from "node:timers/promises";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { anUpdatePermit } from "../../__tests__/helpers/update-permit.js";
import { clearErrorToasts } from "../toast.svelte.js";
import { setUpdateFrozen } from "../update-freeze.js";
import { LoadedPreference } from "./loaded-preference.svelte.js";
import { flushPreferencesForUpdate, preference } from "./preferences.js";
import { savedNumber, savedRecord } from "./saved-values.js";

const zoomLevel = preference("zoom_level", (saved) => savedNumber(saved, 1));
const columnWidths = preference("column_widths", (saved) => {
	const widths = savedRecord(saved);

	return {
		sha: savedNumber(widths.sha, 80),
		author: savedNumber(widths.author, 120),
	};
});

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
	clearErrorToasts();
});

describe(LoadedPreference, () => {
	it("shows what an unsaved preference is until the saved one is read, then the saved one", async () => {
		preferences.saved.set("zoom_level", 1.3);
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		const beforeRead = zoom.value;

		await zoom.load();

		expect([beforeRead, zoom.value]).toEqual([1, 1.3]);
	});

	it("keeps a value chosen before the saved one is read", async () => {
		preferences.saved.set("zoom_level", 1.3);
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		const loaded = zoom.load();

		zoom.choose(1.1);
		await loaded;

		expect(zoom.value).toBe(1.1);
	});

	it("saves a chosen value", async () => {
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		await zoom.load();

		zoom.choose(1.1);
		await nextTurn();

		expect(preferences.saved.get("zoom_level")).toBe(1.1);
	});

	it("saves a change only once it is kept", async () => {
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		await zoom.load();
		zoom.changeWithoutSaving((level) => level + 1);
		await nextTurn();
		const savedBefore = preferences.saved.get("zoom_level");

		await zoom.save();

		expect([savedBefore, preferences.saved.get("zoom_level")]).toEqual([
			undefined,
			2,
		]);
	});

	it("replays a change made before the saved value is read over that value", async () => {
		preferences.saved.set("column_widths", { sha: 100, author: 200 });
		const widths = new LoadedPreference(columnWidths, "the columns");
		const loaded = widths.load();

		widths.changeWithoutSaving((current) => ({ ...current, author: 140 }));
		await loaded;

		expect(widths.value).toEqual({ sha: 100, author: 140 });
	});

	it("reads nothing again to keep a value once the saved one was read", async () => {
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		await zoom.load();

		await zoom.save();

		expect(preferences.calls.map(({ command }) => command)).toEqual([
			"prefs_get",
			"prefs_set",
		]);
	});

	it("says so when a value cannot be saved", async () => {
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		await zoom.load();
		preferences.failNextWriteTo("zoom_level");

		await zoom.save();

		expect(errorsShown()).toEqual(["Could not save the zoom level: disk full"]);
	});

	it("keeps a choice made before the saved value was read through an update", async () => {
		const releaseReads = preferences.holdReads();
		const zoom = new LoadedPreference(zoomLevel, "the zoom level");
		void zoom.load();
		zoom.choose(1.1);
		setUpdateFrozen(true);
		onTestFinished(() => setUpdateFrozen(false));

		const flushed = flushPreferencesForUpdate(anUpdatePermit("permit"));
		await nextTurn();
		releaseReads();
		await flushed;

		expect(preferences.saved.get("zoom_level")).toBe(1.1);
	});

	describe("when its saved value cannot be read", () => {
		it("keeps showing what an unsaved preference is and says so", async () => {
			preferences.saved.set("zoom_level", 1.3);
			preferences.failNextRead();
			const zoom = new LoadedPreference(zoomLevel, "the zoom level");

			await zoom.load();

			expect([zoom.value, errorsShown()]).toEqual([
				1,
				["Could not load the zoom level: unreadable"],
			]);
		});

		it("reads it again to save, and saves the changes made since over it", async () => {
			preferences.saved.set("column_widths", { sha: 100, author: 200 });
			preferences.failNextRead();
			const widths = new LoadedPreference(columnWidths, "the columns");
			await widths.load();
			widths.changeWithoutSaving((current) => ({ ...current, author: 140 }));

			await widths.save();

			expect(preferences.saved.get("column_widths")).toEqual({
				sha: 100,
				author: 140,
			});
		});

		it("saves nothing and says so when the second read fails too", async () => {
			preferences.saved.set("column_widths", { sha: 100, author: 200 });
			preferences.failNextRead();
			const widths = new LoadedPreference(columnWidths, "the columns");
			await widths.load();
			widths.changeWithoutSaving((current) => ({ ...current, author: 140 }));
			preferences.failNextRead();

			await widths.save();

			expect(preferences.written).toEqual([]);
			expect(errorsShown()).toContain("Could not save the columns");
		});
	});
});
