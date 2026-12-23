import { describe, expect, it } from "vitest";
import { listedFile } from "../../__tests__/helpers/listed-file.js";
import { pathKey } from "../files/file-status.js";
import {
	type LoadedDiff,
	loadedDiffFor,
	loadedModeFor,
	noLoadedDiffs,
	shownDiff,
	withLoadedDiff,
} from "./loaded-diffs.js";

function loadedFor(path: string, showFullFile = false): LoadedDiff {
	return {
		diff: {
			...listedFile(path),
			hunks: [
				{
					header: "@@ -1 +1 @@",
					old_start: 1,
					old_lines: 1,
					new_start: 1,
					new_lines: 1,
					lines: [],
				},
			],
		},
		options: { contextLines: 3, ignoreWhitespace: false, showFullFile },
	};
}

describe("loadedDiffFor", () => {
	it("finds the diff loaded at the same source and path", () => {
		const diff = loadedFor("a.ts");

		const loaded = withLoadedDiff(
			noLoadedDiffs<string>(),
			{ source: "c1", path: pathKey("a.ts") },
			diff,
		);

		expect(loadedDiffFor(loaded, { source: "c1", path: pathKey("a.ts") })).toBe(
			diff,
		);
	});

	it("finds nothing for another source", () => {
		const loaded = withLoadedDiff(
			noLoadedDiffs<string>(),
			{ source: "c1", path: pathKey("a.ts") },
			loadedFor("a.ts"),
		);

		expect(
			loadedDiffFor(loaded, { source: "c2", path: pathKey("a.ts") }),
		).toBeUndefined();
	});
});

describe("withLoadedDiff", () => {
	it("keeps the diffs of other paths loaded for the same source", () => {
		const first = loadedFor("a.ts");

		const loaded = withLoadedDiff(
			withLoadedDiff(
				noLoadedDiffs<string>(),
				{ source: "c1", path: pathKey("a.ts") },
				first,
			),
			{ source: "c1", path: pathKey("b.ts") },
			loadedFor("b.ts"),
		);

		expect(loadedDiffFor(loaded, { source: "c1", path: pathKey("a.ts") })).toBe(
			first,
		);
	});

	it("forgets the previous source's diffs when one loads for another", () => {
		const loaded = withLoadedDiff(
			withLoadedDiff(
				noLoadedDiffs<string>(),
				{ source: "c1", path: pathKey("a.ts") },
				loadedFor("a.ts"),
			),
			{ source: "c2", path: pathKey("b.ts") },
			loadedFor("b.ts"),
		);

		expect(
			loadedDiffFor(loaded, { source: "c1", path: pathKey("a.ts") }),
		).toBeUndefined();
	});
});

describe("loadedModeFor", () => {
	it("names the mode the loaded diff was read in", () => {
		const loaded = withLoadedDiff(
			noLoadedDiffs<string>(),
			{ source: "c1", path: pathKey("a.ts") },
			loadedFor("a.ts", true),
		);

		expect(loadedModeFor(loaded, { source: "c1", path: pathKey("a.ts") })).toBe(
			"full",
		);
	});

	it("is null while nothing is loaded at the slot", () => {
		expect(
			loadedModeFor(noLoadedDiffs<string>(), {
				source: "c1",
				path: pathKey("a.ts"),
			}),
		).toBeNull();
	});
});

describe("shownDiff", () => {
	it("keeps an empty response in the requested mode over the listed file", () => {
		const slot = { source: "c1", path: pathKey("a.ts") };
		const options = {
			contextLines: 3,
			ignoreWhitespace: true,
			showFullFile: true,
		};

		const loaded = withLoadedDiff(noLoadedDiffs<string>(), slot, {
			diff: undefined,
			options,
		});

		expect(loadedModeFor(loaded, slot)).toBe("full");
		expect(shownDiff([listedFile("a.ts")], loaded, slot)).toEqual([]);
	});

	it("shows the loaded diff over the list's entry for that path", () => {
		const diff = loadedFor("a.ts");
		const loaded = withLoadedDiff(
			noLoadedDiffs<string>(),
			{ source: "c1", path: pathKey("a.ts") },
			diff,
		);

		expect(
			shownDiff([listedFile("a.ts")], loaded, {
				source: "c1",
				path: pathKey("a.ts"),
			}),
		).toEqual([diff.diff]);
	});

	it("shows the list's entry while nothing is loaded for the path", () => {
		const entry = listedFile("a.ts");

		expect(
			shownDiff([entry, listedFile("b.ts")], noLoadedDiffs(), {
				source: "c1",
				path: pathKey("a.ts"),
			}),
		).toEqual([entry]);
	});

	it("shows the list's entry rather than a diff loaded for another source", () => {
		const entry = listedFile("a.ts");
		const loaded = withLoadedDiff(
			noLoadedDiffs<string>(),
			{ source: "c1", path: pathKey("a.ts") },
			loadedFor("a.ts"),
		);

		expect(
			shownDiff([entry], loaded, { source: "c2", path: pathKey("a.ts") }),
		).toEqual([entry]);
	});
});
