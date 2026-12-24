import { describe, expect, it } from "vitest";
import { exactDate } from "./exact-date.js";
import { exactLabel } from "./relative-time.js";

describe(exactDate, () => {
	it("names the exact date and shows it in the tooltip", () => {
		const seconds = Date.UTC(2026, 7, 30, 12, 34, 56) / 1000;

		expect(exactDate(seconds)).toEqual({
			"aria-label": exactLabel(seconds),
			"data-tooltip": exactLabel(seconds),
		});
	});

	it("leaves a date nobody recorded unnamed", () => {
		expect(exactDate(0)).toEqual({});
	});
});
