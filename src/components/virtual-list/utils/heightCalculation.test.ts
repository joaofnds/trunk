import { describe, expect, it, vi } from "vitest";
import { calculateAverageHeightDebounced } from "./heightCalculation.js";

vi.mock("esm-env", () => ({ BROWSER: true, DEV: false }));

describe("a measurement asked for while one is pending", () => {
	it("keeps the pending one when nothing has changed since the last", () => {
		const pending = setTimeout(() => {}, 1000);

		const scheduled = calculateAverageHeightDebounced(
			pending,
			{ start: 3, end: 10 },
			[],
			{},
			3,
			40,
			() => {},
			100,
			new Set(),
		);
		clearTimeout(pending);

		expect(scheduled).toBe(pending);
	});
});
