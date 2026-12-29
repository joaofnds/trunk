import { describe, expect, it } from "vitest";
import { textBox } from "../../__tests__/helpers/diff/text-box.js";
import { bandBoxes } from "./band-boxes.js";

const ONE_LINE = { left: 100, top: 50, height: 18, lineHeight: 18 };
const THREE_LINES = { ...ONE_LINE, height: 54 };

describe(bandBoxes, () => {
	it("fills the row's height behind the selected text", () => {
		const boxes = bandBoxes([textBox(120, 160)], ONE_LINE, { runsOn: false });

		expect(boxes).toEqual([{ x: 20, y: 0, width: 40, height: "row" }]);
	});

	it("draws one box behind tokens that touch, so no two overlap", () => {
		const boxes = bandBoxes(
			[textBox(120, 160), textBox(160.2, 190), textBox(190, 200)],
			ONE_LINE,
			{ runsOn: false },
		);

		expect(boxes).toEqual([{ x: 20, y: 0, width: 80, height: "row" }]);
	});

	it("leaves a gap in text that runs both ways where it is not selected", () => {
		const boxes = bandBoxes([textBox(180, 200), textBox(100, 120)], ONE_LINE, {
			runsOn: false,
		});

		expect(boxes).toEqual([
			{ x: 0, y: 0, width: 20, height: "row" },
			{ x: 80, y: 0, width: 20, height: "row" },
		]);
	});

	it("runs on to the row's edge when the line break is selected", () => {
		const boxes = bandBoxes([textBox(120, 160)], ONE_LINE, { runsOn: true });

		expect(boxes).toEqual([{ x: 20, y: 0, width: "edge", height: "row" }]);
	});

	describe("when the row wraps", () => {
		it("runs every line but the last on to the edge", () => {
			const boxes = bandBoxes(
				[textBox(120, 300), textBox(100, 298, 1), textBox(100, 130, 2)],
				THREE_LINES,
				{ runsOn: false },
			);

			expect(boxes).toEqual([
				{ x: 20, y: 0, width: "edge", height: 18 },
				{ x: 0, y: 18, width: "edge", height: 18 },
				{ x: 0, y: 36, width: 30, height: 18 },
			]);
		});

		it("draws on the one line the selected text is on", () => {
			const boxes = bandBoxes([textBox(110, 130, 1)], THREE_LINES, {
				runsOn: false,
			});

			expect(boxes).toEqual([{ x: 10, y: 18, width: 20, height: 18 }]);
		});
	});
});
