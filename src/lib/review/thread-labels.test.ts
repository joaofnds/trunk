import { describe, expect, it } from "vitest";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type { Anchor } from "../command-replies.js";
import { diffLabel, splitPath } from "./thread-labels.js";

function aThreadOn(anchor: Partial<Anchor>) {
	return aThread({
		anchor: {
			commit_oid: "abc123",
			file_path: "src/foo.ts",
			source: "Diff",
			side: "New",
			start_line: 10,
			end_line: 11,
			...anchor,
		},
	});
}

describe("diffLabel", () => {
	it("is null for a note on a whole commit", () => {
		expect(diffLabel(aThread(), { split: true })).toBeNull();
	});

	it("shortens a single line", () => {
		expect(diffLabel(aThreadOn({ end_line: 10 }), { split: true })).toBe("L10");
	});

	it("names the old side in any diff", () => {
		const old = aThreadOn({ side: "Old" });

		expect(diffLabel(old, { split: false })).toBe(
			"Comment on before lines 10–11",
		);
	});

	it("names the new side only in a split diff, which shows both", () => {
		const fresh = aThreadOn({ side: "New" });

		expect(diffLabel(fresh, { split: false })).toBe("Comment on lines 10–11");
		expect(diffLabel(fresh, { split: true })).toBe(
			"Comment on after lines 10–11",
		);
	});
});

describe("splitPath", () => {
	it("keeps the slash with the directory", () => {
		expect(splitPath("src/lib/a.ts")).toEqual({
			directory: "src/lib/",
			name: "a.ts",
		});
	});

	it("leaves a file at the root without a directory", () => {
		expect(splitPath("a.ts")).toEqual({ directory: "", name: "a.ts" });
	});
});
