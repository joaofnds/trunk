import { describe, expect, it } from "vitest";
import { ROW_HEIGHT } from "../chrome-heights.js";

const SEGMENT_INVERSION_FLOOR = 18;

describe("a row of the graph", () => {
	it("is tall enough that two rails stopping short of their dots stay apart", () => {
		expect(ROW_HEIGHT).toBeGreaterThanOrEqual(SEGMENT_INVERSION_FLOOR);
	});
});
