import { describe, expect, it } from "vitest";
import { chooserOffset } from "./merge-chooser-offset.js";

describe("chooserOffset", () => {
	const pane = { inset: 4, height: 30, paneHeight: 200 };

	it("centers the choices on their seam", () => {
		expect(chooserOffset({ ...pane, seamTop: 100, scrollTop: 20 })).toBe(69);
	});

	it("keeps the choices inside the output when their seam scrolls out of it", () => {
		expect(chooserOffset({ ...pane, seamTop: 0, scrollTop: 40 })).toBe(0);
		expect(chooserOffset({ ...pane, seamTop: 900, scrollTop: 0 })).toBe(170);
	});
});
