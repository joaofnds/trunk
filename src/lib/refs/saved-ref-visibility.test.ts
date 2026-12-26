import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import type { RefVisibility } from "../command-arguments.js";
import { EVERYTHING_VISIBLE } from "./ref-visibility.js";
import { getRefVisibility, setRefVisibility } from "./saved-ref-visibility.js";

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("ref visibility", () => {
	it("a repository with nothing stored has everything visible", async () => {
		expect(await getRefVisibility("/repo")).toEqual(EVERYTHING_VISIBLE);
	});

	it("returns what was stored for that repository", async () => {
		const hidden = {
			...EVERYTHING_VISIBLE,
			hiddenRefs: ["refs/remotes/origin/topic"],
		};

		await setRefVisibility("/repo", hidden);

		expect(await getRefVisibility("/repo")).toEqual(hidden);
	});

	it("keys the hidden set per repository", async () => {
		const hidden = { ...EVERYTHING_VISIBLE, hiddenStashes: ["abc123"] };
		await setRefVisibility("/one", hidden);

		expect(await getRefVisibility("/two")).toEqual(EVERYTHING_VISIBLE);
		expect(await getRefVisibility("/one")).toEqual(hidden);
	});

	it("keeps both repositories' hidden sets when saves overlap", async () => {
		const first = { ...EVERYTHING_VISIBLE, hiddenStashes: ["abc123"] };
		const second = { ...EVERYTHING_VISIBLE, hiddenStashes: ["def456"] };

		await Promise.all([
			setRefVisibility("/one", first),
			setRefVisibility("/two", second),
		]);

		expect(await getRefVisibility("/one")).toEqual(first);
		expect(await getRefVisibility("/two")).toEqual(second);
	});

	it("waits for the same repository's pending save before returning its visibility", async () => {
		const hidden = { ...EVERYTHING_VISIBLE, hiddenStashes: ["abc123"] };
		const write = preferences.holdNextWrite();
		const saving = setRefVisibility("/one", hidden);
		let restored: RefVisibility | undefined;
		const reading = getRefVisibility("/one").then((value) => {
			restored = value;
		});

		await setImmediate();
		const restoredWhileSaving = restored;
		write.release();
		await saving;
		await reading;

		expect(restoredWhileSaving).toBeUndefined();
		expect(restored).toEqual(hidden);
	});

	it("fills a missing field from older settings and preserves that repository on save", async () => {
		const legacy = { hiddenRefs: ["refs/heads/legacy"] };
		preferences.saved.set("ref_visibility", { "/legacy": legacy });

		await setRefVisibility("/new", {
			...EVERYTHING_VISIBLE,
			hiddenStashes: ["abc123"],
		});

		expect(await getRefVisibility("/legacy")).toEqual({
			...legacy,
			hiddenStashes: [],
		});
	});

	it("reads a hidden list that is not one, or holds more than names, as the names in it", async () => {
		preferences.saved.set("ref_visibility", {
			"/repo": { hiddenRefs: 5, hiddenStashes: ["abc123", 7] },
		});

		expect(await getRefVisibility("/repo")).toEqual({
			hiddenRefs: [],
			hiddenStashes: ["abc123"],
		});
	});

	it("allows a later visibility save after a write fails", async () => {
		const hidden = { ...EVERYTHING_VISIBLE, hiddenStashes: ["abc123"] };
		preferences.failNextWriteTo("ref_visibility");

		await expect(setRefVisibility("/one", hidden)).rejects.toMatchObject({
			message: "disk full",
		});
		await setRefVisibility("/one", hidden);

		expect(await getRefVisibility("/one")).toEqual(hidden);
	});
});
