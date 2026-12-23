import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { mismatch } from "./baseline.js";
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

		const reason = await mismatch("catalog", capture, (baseline, actual) =>
			harness.difference(baseline, actual),
		);
		expect(reason).toBeNull();
	});

	test("masks every label it draws, since the runner draws glyphs differently", async (context) => {
		const unmasked = await harness.unmaskedText(context);

		expect(unmasked).toEqual([]);
	});

	test("frames a field the keyboard reaches one step brighter, rings every other control with the accent, and nothing with the browser's ring", async (context) => {
		const misdrawn = await harness.misdrawnFocus(context);

		expect(misdrawn).toEqual([]);
	});
});
