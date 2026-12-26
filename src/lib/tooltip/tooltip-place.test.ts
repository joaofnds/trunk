import { describe, expect, it } from "vitest";
import { tooltipPlace } from "./tooltip-place.js";

const viewport = { width: 1000, height: 600 };

describe(tooltipPlace, () => {
	it("centers the tooltip under its trigger", () => {
		const place = tooltipPlace(new DOMRect(100, 40, 26, 20), {
			tooltip: { width: 80, height: 24 },
			viewport,
		});

		expect(place).toEqual({ left: 73, top: 66, maxHeight: null });
	});

	it("keeps the tooltip inside the right edge of the window", () => {
		const { left } = tooltipPlace(new DOMRect(950, 40, 26, 20), {
			tooltip: { width: 180, height: 24 },
			viewport,
		});

		expect(left).toBe(1000 - 180 - 6);
	});

	it("keeps the tooltip inside the left edge of the window", () => {
		const { left } = tooltipPlace(new DOMRect(0, 40, 26, 20), {
			tooltip: { width: 180, height: 24 },
			viewport,
		});

		expect(left).toBe(6);
	});

	it("opens above a trigger with too little room below", () => {
		const { top } = tooltipPlace(new DOMRect(100, 560, 26, 20), {
			tooltip: { width: 80, height: 24 },
			viewport,
		});

		expect(top).toBe(560 - 6 - 24);
	});

	it("scrolls a tooltip that fits neither way in the taller space, touching its trigger", () => {
		const place = tooltipPlace(new DOMRect(100, 400, 26, 20), {
			tooltip: { width: 80, height: 900 },
			viewport,
		});

		expect(place).toMatchObject({ top: 6, maxHeight: 394 });
	});
});
