import { describe, expect, it } from "vitest";
import { comparedSides, sidesOf } from "./diff-sides.js";

describe("sidesOf", () => {
	it("compares the working tree with the index", () => {
		expect(sidesOf({ kind: "unstaged", commit: null })).toEqual({
			before: { type: "index" },
			after: { type: "workingTree" },
		});
	});

	it("compares the index with HEAD", () => {
		expect(sidesOf({ kind: "staged", commit: null })).toEqual({
			before: { type: "head" },
			after: { type: "index" },
		});
	});

	it("shows a file opened whole from the working tree on both sides", () => {
		expect(sidesOf({ kind: "current_file", commit: null })).toEqual({
			before: { type: "workingTree" },
			after: { type: "workingTree" },
		});
	});

	describe("when a commit is shown", () => {
		const commit = { oid: "commit", parent_oids: ["parent", "merged"] };

		it("compares it with its first parent", () => {
			expect(sidesOf({ kind: "commit", commit })).toEqual({
				before: { type: "commit", oid: "parent" },
				after: { type: "commit", oid: "commit" },
			});
		});

		it("compares a root commit with nothing", () => {
			const root = { oid: "root", parent_oids: [] };

			expect(sidesOf({ kind: "commit", commit: root }).before).toEqual({
				type: "empty",
			});
		});
	});

	it("shows nothing on either side of a commit still being read", () => {
		expect(sidesOf({ kind: "commit", commit: null })).toEqual({
			before: { type: "empty" },
			after: { type: "empty" },
		});
	});
});

describe(comparedSides, () => {
	it("goes from the base to the target", () => {
		expect(comparedSides({ baseOid: "base", targetOid: "target" })).toEqual({
			before: { type: "commit", oid: "base" },
			after: { type: "commit", oid: "target" },
		});
	});

	it("starts a range that includes the root from nothing", () => {
		expect(comparedSides({ baseOid: null, targetOid: "target" })).toEqual({
			before: { type: "empty" },
			after: { type: "commit", oid: "target" },
		});
	});
});
