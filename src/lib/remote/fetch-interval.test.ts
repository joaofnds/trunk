import { describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import {
	DEFAULT_FETCH_INTERVAL_MS,
	fetchIntervalPreference,
} from "./fetch-interval.js";

describe("the fetch interval preference", () => {
	it.each([
		{ saved: null, interval: DEFAULT_FETCH_INTERVAL_MS },
		{ saved: "60000", interval: DEFAULT_FETCH_INTERVAL_MS },
		{ saved: Number.NaN, interval: DEFAULT_FETCH_INTERVAL_MS },
		{ saved: Number.POSITIVE_INFINITY, interval: DEFAULT_FETCH_INTERVAL_MS },
		{ saved: -1, interval: 0 },
		{ saved: 0, interval: 0 },
		{ saved: 60000.9, interval: 60000 },
	])("reads $saved as $interval", async ({ saved, interval }) => {
		FakePreferences.install().saved.set("fetch_interval_ms", saved);

		expect(await fetchIntervalPreference.read()).toBe(interval);
	});
});
