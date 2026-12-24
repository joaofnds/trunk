import { describe, expect, it } from "vitest";
import {
	compactLabel,
	dateTimeLabel,
	exactLabel,
	relativeLabel,
} from "./relative-time.js";
import CASES from "./relative-time-cases.json";

const nowMinute = 30_000_000;

describe("relativeLabel", () => {
	it.each(CASES.relative)(
		"renders $when as $label",
		({ secondsAgo, label }) => {
			expect(relativeLabel(nowMinute * 60 - secondsAgo, { nowMinute })).toBe(
				label,
			);
		},
	);

	it("renders an absent timestamp as an empty label", () => {
		expect(relativeLabel(0, { nowMinute })).toBe("");
	});
});

describe("compactLabel", () => {
	it.each([
		{ name: "the current minute", m: 0, expected: "now" },
		{ name: "one minute", m: 1, expected: "1m" },
		{ name: "the first whole hour", m: 60, expected: "1h" },
		{ name: "two days", m: 2880, expected: "2d" },
		{ name: "the first whole month", m: 43200, expected: "1mo" },
		{ name: "the first whole year", m: 525600, expected: "1y" },
	])("renders $name as $expected", ({ m, expected }) => {
		expect(compactLabel((nowMinute - m) * 60, { nowMinute })).toBe(expected);
	});

	it("renders an absent timestamp as an empty label", () => {
		expect(compactLabel(0, { nowMinute })).toBe("");
	});
});

describe("exactLabel", () => {
	// Locale and zone are pinned here so the assertion is deterministic across
	// machines; production callers pass neither and get the user's own.
	const pinned = { locale: "en-US", timeZone: "UTC" } as const;

	it("renders the full date and time with the zone", () => {
		const ts = Date.UTC(2026, 7, 30, 12, 34, 56) / 1000;
		expect(exactLabel(ts, pinned)).toBe("Aug 30, 2026, 12:34:56 PM UTC");
	});

	it("renders an absent timestamp as an empty label", () => {
		expect(exactLabel(0, pinned)).toBe("");
	});
});

describe("dateTimeLabel", () => {
	it.each(CASES.dateTime)("renders $when as $label", ({ timestamp, label }) => {
		expect(dateTimeLabel(timestamp, { locale: "en-US", timeZone: "UTC" })).toBe(
			label,
		);
	});
});
