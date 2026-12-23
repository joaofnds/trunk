import { describe, expect, it } from "vitest";
import { PATH } from "../../__tests__/helpers/changed-file.js";
import {
	pairable,
	rowOptions,
	shapesOf,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import type { ComposerPlace } from "../review/composer-place.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";

const onNewTwo: ComposerPlace = {
	path: PATH,
	side: "New",
	startLine: 1,
	endLine: 2,
	wholeFile: false,
};

describe("a composer on lines", () => {
	it("sits under the last line the comment covers", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ composer: onNewTwo }),
		);

		expect(shapesOf(model)).toEqual(["line", "line", "composer", "line"]);
	});

	it("sits under the threads already hanging on that line", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({
				comments: [threadOn("t1", "New", 2)],
				composer: onNewTwo,
			}),
		);

		expect(shapesOf(model)).toEqual([
			"line",
			"line",
			["t1"],
			"composer",
			"line",
		]);
	});

	it("matches the line on the side the comment is on", () => {
		const model = buildInlineRows(
			[pairable],
			rowOptions({ composer: { ...onNewTwo, side: "Old" } }),
		);

		expect(shapesOf(model)).toEqual([
			"line",
			"line",
			"composer",
			"line",
			"line",
		]);
	});

	it("sits under the pair holding that line on its side", () => {
		const model = buildSplitRows(
			[pairable],
			rowOptions({ composer: { ...onNewTwo, side: "Old", endLine: 3 } }),
		);

		expect(shapesOf(model)).toEqual(["pair", "pair", "pair", "composer"]);
	});

	it("stays out of another file's diff", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ composer: { ...onNewTwo, path: "src/other.ts" } }),
		);

		expect(shapesOf(model)).toEqual(["line", "line", "line"]);
	});
});

describe("a composer on the whole file", () => {
	const onTheFile: ComposerPlace = { ...onNewTwo, wholeFile: true };

	it.each([
		{ name: "inline", build: buildInlineRows, code: "line" },
		{ name: "side by side", build: buildSplitRows, code: "pair" },
	])("opens above the file's first line, $name", ({ build, code }) => {
		const model = build(
			[twoHunks],
			rowOptions({ fileHeaders: true, composer: onTheFile }),
		);

		expect(shapesOf(model)).toEqual([
			"file-header",
			"composer",
			code,
			code,
			code,
		]);
	});

	it("opens under the threads already on the file", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({
				comments: [{ ...threadOn("w1", "New", 1, 9), whole_file: true }],
				composer: onTheFile,
			}),
		);

		expect(shapesOf(model).slice(0, 2)).toEqual([["w1"], "composer"]);
	});
});
