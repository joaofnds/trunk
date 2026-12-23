import { describe, expect, it } from "vitest";
import { lineEndTabStop } from "./line-end.js";

describe("lineEndTabStop", () => {
	it("reaches past a window wider than every line of short code", () => {
		expect(lineEndTabStop(80)).toBe(2000);
	});

	it("reaches one column past code wider than any window", () => {
		expect(lineEndTabStop(3016)).toBe(3017);
	});
});
