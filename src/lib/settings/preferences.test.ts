import { setImmediate } from "node:timers";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { setUpdateFrozen } from "../updates/updates-lifecycle.js";
import {
	flushPreferencesForUpdate,
	savedOption,
	savePreference,
} from "./preferences.js";
import {
	hiddenFoldersPreference,
	machineGroupingPreference,
} from "./shared-settings.js";

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("savedOption", () => {
	it("is the saved value when it is one of the options", () => {
		expect(savedOption("split", ["inline", "split"])).toBe("split");
	});

	it.each(["sideways", null, 1])("is nothing for %s", (saved) => {
		expect(savedOption(saved, ["inline", "split"])).toBeUndefined();
	});
});

describe("flushPreferencesForUpdate", () => {
	function freeze() {
		setUpdateFrozen(true);
		onTestFinished(() => setUpdateFrozen(false));
	}

	it("saves the latest value again when an older write landed after it", async () => {
		const older = preferences.holdNextWrite();
		const firstSave = savePreference("zoom_level", 1);
		await older.entered;
		await savePreference("zoom_level", 2);
		older.release();
		await firstSave;
		freeze();

		await flushPreferencesForUpdate("permit");

		expect(preferences.saved.get("zoom_level")).toBe(2);
	});

	it.each([
		{
			setting: "hidden folders",
			preference: hiddenFoldersPreference,
			key: "picker_hidden_folders",
			chosen: true,
		},
		{
			setting: "machine grouping",
			preference: machineGroupingPreference,
			key: "group_machine_tabs",
			chosen: false,
		},
	])(
		"saves the $setting choice made before the saved one was read",
		async ({ preference, key, chosen }) => {
			const releaseReads = preferences.holdReads();
			const unsubscribe = preference.subscribe(() => {});
			void preference.update(() => chosen).catch(() => {});
			freeze();

			const flushed = flushPreferencesForUpdate("permit");
			setImmediate(releaseReads);
			await flushed;
			unsubscribe();

			expect(preferences.saved.get(key)).toBe(chosen);
		},
	);
});
