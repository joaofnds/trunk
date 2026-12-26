import { describe, expect, it } from "vitest";
import { MESSAGE_FLOOR, tableMinWidth } from "./column-widths.js";

describe(tableMinWidth, () => {
	const shown = {
		ref: true,
		graph: true,
		message: true,
		diff: true,
		author: true,
		date: true,
		sha: true,
	};
	const widths = {
		ref: 100,
		graph: 40,
		diff: 90,
		author: 120,
		date: 60,
		sha: 50,
	};

	it("is every shown sized column at its width, and Message at its floor", () => {
		expect(tableMinWidth(widths, shown)).toBe(460 + MESSAGE_FLOOR);
	});

	it("leaves a hidden column out", () => {
		expect(tableMinWidth(widths, { ...shown, author: false })).toBe(
			340 + MESSAGE_FLOOR,
		);
	});

	it("keeps no floor for a Message that is hidden", () => {
		expect(tableMinWidth(widths, { ...shown, message: false })).toBe(460);
	});
});
