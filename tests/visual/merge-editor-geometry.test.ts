import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { CONFLICT_HEADER_HEIGHT } from "../../src/lib/merge/merge-side-rows.js";

import { SuiteHarness, type VisualHarness } from "./harness.js";
import { centerOf, extentOf, leftOf } from "./measure-element.js";
import {
	measureMergeLayout,
	mergeEditor,
	wordsDrawnOverOthers,
} from "./merge-editor-driver.js";
import { SMALLEST_WINDOW } from "./smallest-window.js";

describe("merge editor at the minimum window size", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: ["10-nested-conflict"], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("fits the file controls above aligned sources and leaves Output visible", async (context) => {
		const geometry = await harness.open(
			context,
			mergeEditor(
				"nested-conflict",
				"src/services/auth/permissions.ts",
				SMALLEST_WINDOW,
			),
			(editor) => editor.evaluate(measureMergeLayout),
		);

		expect(geometry.controls).toEqual([
			"Path actions for src/services/auth/permissions.ts",
			"Show conflicts with context",
			"Show invisible characters",
			"Toggle word wrap",
		]);
		expect(geometry.clippedOrOverlappingControls).toEqual([]);
		expect(geometry.controlsBottom).toBeLessThanOrEqual(geometry.sourcesTop);
		expect(geometry.currentRow).toEqual(geometry.incomingRow);
		expect(geometry.currentRow.top).toBeGreaterThanOrEqual(geometry.sourcesTop);
		expect(geometry.currentRow.bottom).toBeLessThanOrEqual(
			geometry.sourcesBottom,
		);
		expect(geometry.outputTop).toBeGreaterThanOrEqual(geometry.sourcesBottom);
		expect(geometry.visibleOutputHeight).toBeGreaterThan(0);
	});

	test("starts a conflict's lines where the virtual list places them, under its header", async (context) => {
		const headerHeight = await harness.open(
			context,
			mergeEditor(
				"nested-conflict",
				"src/services/auth/permissions.ts",
				SMALLEST_WINDOW,
			),
			async (editor) => {
				const pane = editor.getByLabel("Current (Ours)", { exact: true });
				const header = await extentOf(
					pane.locator("[data-conflict-header]").first(),
				);
				const line = await extentOf(pane.locator("[data-conflict]").first());

				return line.top - header.top;
			},
		);

		expect(headerHeight).toBe(CONFLICT_HEADER_HEIGHT);
	});

	test("starts a conflict's name under the name of the side it is on", async (context) => {
		const [side, conflict] = await harness.open(
			context,
			mergeEditor(
				"nested-conflict",
				"src/services/auth/permissions.ts",
				SMALLEST_WINDOW,
			),
			(editor) =>
				Promise.all([
					leftOf(editor.getByText("Current", { exact: true }).first()),
					leftOf(
						editor
							.getByLabel("Current (Ours)", { exact: true })
							.getByText("Conflict 1", { exact: true }),
					),
				]),
		);

		expect(conflict).toBe(side);
	});

	test.for([
		{ window: "the smallest window", size: SMALLEST_WINDOW },
		{ window: "half a laptop's screen", size: { width: 756, height: 900 } },
		{ window: "a small window", size: { width: 1000, height: 660 } },
	])(
		"draws no words of a conflict's header over others in $window",
		async ({ size }, context) => {
			const overlaps = await harness.open(
				context,
				mergeEditor(
					"nested-conflict",
					"src/services/auth/permissions.ts",
					size,
				),
				wordsDrawnOverOthers,
			);

			expect(overlaps).toEqual([]);
		},
	);

	test("sets a taken line's check level with its number", async (context) => {
		const [check, number] = await harness.open(
			context,
			mergeEditor(
				"nested-conflict",
				"src/services/auth/permissions.ts",
				SMALLEST_WINDOW,
			),
			async (editor) => {
				await editor.getByRole("button", { name: "Take All Current" }).click();
				const line = editor
					.getByLabel("Current (Ours)", { exact: true })
					.locator("[data-taken]")
					.first();

				return Promise.all([
					centerOf(line.locator("svg").first()),
					centerOf(line.getByText(/^\d+$/)),
				]);
			},
		);

		expect(check.y).toBe(number.y);
	});
});
