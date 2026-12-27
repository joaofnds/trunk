import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { CatalogHarness } from "./catalog-harness.js";

describe("design catalog", () => {
	let harness: CatalogHarness;

	beforeAll(async () => {
		harness = await CatalogHarness.setup();
		await harness.warmUp();
	});

	afterAll(async () => {
		await harness?.teardown();
	});

	test("draws every token and primitive as its baseline shows", async (context) => {
		const capture = await harness.capture(context);

		expect(await harness.mismatch("catalog", capture)).toBeNull();
	});

	test("masks every label it draws, since the runner draws glyphs differently", async (context) => {
		const unmasked = await harness.unmaskedText(context);

		expect(unmasked).toEqual([]);
	});

	test("frames a field the keyboard reaches one step brighter, rings every other control with the accent, and nothing with the browser's ring", async (context) => {
		const misdrawn = await harness.misdrawnFocus(context);

		expect(misdrawn).toEqual([]);
	});

	test("goes round a set of colors with the arrow keys, keeping its ring", async (context) => {
		const swatch = await harness.swatchAfter("ArrowLeft", context);

		expect(swatch).toEqual({ name: "Green", ringed: true });
	});
});
