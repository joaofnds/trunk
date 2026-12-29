import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { lineCountsOf, linesChangedIn } from "./line-counts.js";

const main = makeFile("src/main.ts");
const guide = makeFile("docs/guide.md");

describe(linesChangedIn, () => {
	it("adds up the lines of the files it is given, and of no other", () => {
		const counts = lineCountsOf([
			{ path: "src/main.ts", insertions: 14, deletions: 3 },
			{ path: "docs/guide.md", insertions: 1, deletions: 20 },
			{ path: "docs/other.md", insertions: 500, deletions: 500 },
		]);

		expect(linesChangedIn([main, guide], counts)).toEqual({
			insertions: 15,
			deletions: 23,
		});
	});

	it("is no lines while none are counted", () => {
		expect(linesChangedIn([main], lineCountsOf([]))).toEqual({
			insertions: 0,
			deletions: 0,
		});
	});

	it("tells apart two files whose names read the same", () => {
		const counts = lineCountsOf([
			{ path: "\\xff", insertions: 1, deletions: 0 },
			{ path: "\\xff", path_bytes: [255], insertions: 7, deletions: 0 },
		]);

		expect(
			linesChangedIn([{ ...makeFile("\\xff"), path_bytes: [255] }], counts),
		).toEqual({ insertions: 7, deletions: 0 });
	});
});
