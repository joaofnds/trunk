import { describe, expect, it } from "vitest";
import { loadedFor } from "../../__tests__/helpers/diff/loaded-for.js";
import { pathKey } from "../files/file-status.js";
import {
	loadedDiffFor,
	noLoadedDiffs,
	withLoadedDiff,
} from "./loaded-diffs.js";

describe(loadedDiffFor, () => {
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

describe(withLoadedDiff, () => {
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
