import { describe, expect, it, onTestFinished } from "vitest";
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
		const [measured, laidOut] = [
			document.createElement("p"),
			document.createElement("p"),
		];
		stubLayout({
			height: 400,
			measure: (el) => (el.matches("p") ? { height: 20 } : undefined),
		});
		setLayout(laidOut, { height: 7 });

		expect([
			document.body.clientHeight,
			measured.clientHeight,
			laidOut.clientHeight,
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
