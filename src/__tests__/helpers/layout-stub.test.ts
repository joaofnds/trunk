import { describe, expect, it, onTestFinished } from "vitest";
import { wideSpans } from "./font-layout.js";
import { setLayout, stubLayout } from "./layout-stub.js";

describe(stubLayout, () => {
	it("gives an element the box", () => {
		stubLayout({ height: 4000 });

		expect(document.createElement("div").clientHeight).toBe(4000);
	});

	it("gives way to a later box in the same test", () => {
		stubLayout({ height: 400 });
		stubLayout({ height: 900 });

		expect(document.createElement("div").clientHeight).toBe(900);
	});

	it("measures an element over the box, and one laid out on its own over both", () => {
		const measured = document.createElement("span");
		const laidOut = document.createElement("span");
		stubLayout({ width: 400, measure: wideSpans(20) });
		setLayout(laidOut, { width: 7 });

		expect([
			document.body.clientWidth,
			measured.clientWidth,
			laidOut.clientWidth,
		]).toEqual([400, 20, 7]);
	});

	it("goes when the test ends, however often it was called", () => {
		onTestFinished(() =>
			expect(document.createElement("div").clientHeight).toBe(0),
		);

		stubLayout({ height: 400 });
		stubLayout({ height: 900 });
	});
});
