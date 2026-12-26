import { describe, expect, it, onTestFinished } from "vitest";
import { stubVirtualListLayout } from "./virtual-list-layout.js";

describe(stubVirtualListLayout, () => {
	it("puts back the ResizeObserver it replaced when the test ends", () => {
		const original = globalThis.ResizeObserver;
		onTestFinished(() => expect(globalThis.ResizeObserver).toBe(original));

		stubVirtualListLayout({ viewportHeight: 200 });

		expect(globalThis.ResizeObserver).not.toBe(original);
	});

	it("measures a row and the viewport that holds it as different heights", () => {
		stubVirtualListLayout({ viewportHeight: 200, rowHeight: 28 });

		const row = document.createElement("div");
		row.setAttribute("data-original-index", "0");
		const viewport = document.createElement("div");
		viewport.className = "virtual-list-viewport";
		document.body.append(row, viewport);

		expect(row.clientHeight).toBe(28);
		expect(viewport.clientHeight).toBe(200);

		row.remove();
		viewport.remove();
	});
});
