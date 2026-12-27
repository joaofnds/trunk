import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { ComparedDrawings, type Dot } from "./compared-drawings.js";
import { pixelDifference } from "./pixel-difference.js";

const DIAGONAL: readonly Dot[] = [
	{ x: 10, y: 10, grey: 100 },
	{ x: 11, y: 11, grey: 100 },
	{ x: 12, y: 12, grey: 100 },
];

describe(pixelDifference, () => {
	let drawings: ComparedDrawings;

	beforeAll(async () => {
		drawings = await ComparedDrawings.open();
	});

	afterAll(() => drawings?.close());

	test("finds nothing between two drawings of the same thing", async () => {
		expect(await drawings.pixelsApart(DIAGONAL, DIAGONAL)).toBe(0);
	});

	test("counts every pixel of a fill painted one level lighter", async () => {
		const fill = { x: 10, y: 10, width: 20, height: 20 };

		const pixels = await drawings.pixelsApart(
			[{ ...fill, grey: 8 }],
			[{ ...fill, grey: 9 }],
		);

		expect(pixels).toBe(400);
	});

	test.each([
		{ way: "across", line: { x: 10, y: 10, width: 20 } },
		{ way: "down", line: { x: 10, y: 10, height: 20 } },
	])(
		"counts every pixel of a line drawn $way one level lighter",
		async ({ line }) => {
			const pixels = await drawings.pixelsApart(
				[{ ...line, grey: 26 }],
				[{ ...line, grey: 27 }],
			);

			expect(pixels).toBe(20);
		},
	);

	test("counts a fill that is gone", async () => {
		const pixels = await drawings.pixelsApart(
			[{ x: 10, y: 10, width: 20, height: 20, grey: 8 }],
			[],
		);

		expect(pixels).toBe(400);
	});

	test("lets the soft edge of a diagonal shift, as another Mac draws it", async () => {
		const shifted = DIAGONAL.map((dot) => ({ ...dot, grey: 124 }));

		expect(await drawings.pixelsApart(DIAGONAL, shifted)).toBe(0);
	});

	test("counts each pixel of a diagonal that shifts further than that", async () => {
		const redrawn = DIAGONAL.map((dot) => ({ ...dot, grey: 125 }));

		expect(await drawings.pixelsApart(DIAGONAL, redrawn)).toBe(3);
	});
});
