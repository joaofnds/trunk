import { setImmediate } from "node:timers";
import { setImmediate as nextTurn } from "node:timers/promises";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { anUpdatePermit } from "../../__tests__/helpers/update-permit.js";
import { setUpdateFrozen } from "../update-freeze.js";
import {
	flushPreferencesForUpdate,
	savePreference,
	updatePreference,
} from "./preferences.js";
import { savedStrings } from "./saved-values.js";
import {
	hiddenFoldersPreference,
	machineGroupingPreference,
} from "./shared-settings.js";

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("updatePreference", () => {
	const add = (name: string) => (saved: unknown) => [
		...savedStrings(saved),
		name,
	];

	it("keeps both of two changes made together", async () => {
		await Promise.all([
			updatePreference("names", add("one")),
			updatePreference("names", add("two")),
		]);

		expect(preferences.saved.get("names")).toEqual(["one", "two"]);
	});

	it("saves nothing when the saved value cannot be read", async () => {
		await updatePreference("names", add("one"));
		preferences.failNextRead();

		const refused = updatePreference("names", add("two"));

		await expect(refused).rejects.toMatchObject({ message: "unreadable" });
		expect(preferences.saved.get("names")).toEqual(["one"]);
	});
});

describe("savePreference", () => {
	it("keeps the later of two saves when the earlier one is slow to land", async () => {
		const slow = preferences.holdNextWrite();
		const earlier = savePreference("zoom_level", 1);
		await slow.entered;
		const later = savePreference("zoom_level", 2);

		slow.release();
		await Promise.all([earlier, later]);

		expect(preferences.saved.get("zoom_level")).toBe(2);
	});

	it("writes only the newest of the saves that waited for their turn", async () => {
		const slow = preferences.holdNextWrite();
		const first = savePreference("pane_width", 200);
		await slow.entered;
		const waiting = [208, 216, 224].map((width) =>
			savePreference("pane_width", width),
		);

		slow.release();
		await Promise.all([first, ...waiting]);

		expect(preferences.written).toEqual([200, 224]);
	});

	it("does not hold one preference back for another", async () => {
		const slow = preferences.holdNextWrite();
		const held = savePreference("zoom_level", 1);
		await slow.entered;

		await savePreference("diff_word_wrap", true);

		expect(preferences.saved.get("diff_word_wrap")).toBe(true);
		slow.release();
		await held;
	});

	it("saves a preference again after a save of it fails", async () => {
		preferences.failNextWriteTo("zoom_level");
		const failed = savePreference("zoom_level", 1);
		await expect(failed).rejects.toMatchObject({ message: "disk full" });

		await savePreference("zoom_level", 2);

		expect(preferences.saved.get("zoom_level")).toBe(2);
	});
});

describe("flushPreferencesForUpdate", () => {
	function freeze() {
		setUpdateFrozen(true);
		onTestFinished(() => setUpdateFrozen(false));
	}

	it("saves the value whose turn to be written came after the update began", async () => {
		const older = preferences.holdNextWrite();
		const earlier = savePreference("zoom_level", 1);
		await older.entered;
		const later = Promise.allSettled([savePreference("zoom_level", 2)]);
		freeze();
		older.release();

		await flushPreferencesForUpdate(anUpdatePermit("permit"));

		await Promise.all([earlier, later]);
		expect(preferences.saved.get("zoom_level")).toBe(2);
	});

	it("saves a change whose saved value was still being read as the update began", async () => {
		const releaseReads = preferences.holdReads();
		const changing = Promise.allSettled([
			updatePreference("recent_repos", () => ["/atlas"]),
		]);
		await nextTurn();
		freeze();
		releaseReads();

		await flushPreferencesForUpdate(anUpdatePermit("permit"));

		await changing;
		expect(preferences.saved.get("recent_repos")).toEqual(["/atlas"]);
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

			const flushed = flushPreferencesForUpdate(anUpdatePermit("permit"));
			setImmediate(releaseReads);
			await flushed;
			unsubscribe();

			expect(preferences.saved.get(key)).toBe(chosen);
		},
	);
});
