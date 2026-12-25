import { describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { pagerAt } from "./commit-pager.js";

const HISTORY = [
	makeCommit({ oid: "c", parent_oids: ["b"] }),
	makeCommit({ oid: "b", parent_oids: ["a"] }),
	makeCommit({ oid: "a" }),
];

const MERGED = [
	makeCommit({ oid: "merge", parent_oids: ["main", "side"] }),
	makeCommit({ oid: "side", parent_oids: ["base"] }),
	makeCommit({ oid: "main", parent_oids: ["base"] }),
	makeCommit({ oid: "base" }),
];

describe(pagerAt, () => {
	it("counts the commit from the newest, between the ones beside it", () => {
		const pager = pagerAt("b", { commits: HISTORY, hasMore: false });

		expect(pager).toEqual({
			index: 2,
			total: 3,
			hasMore: false,
			newerOid: "c",
			olderOid: "a",
			childOids: ["c"],
		});
	});

	it("has none newer than the newest commit", () => {
		const pager = pagerAt("c", { commits: HISTORY, hasMore: false });

		expect(pager?.newerOid).toBeNull();
	});

	it("has none older than the last loaded commit, and says more may load", () => {
		const pager = pagerAt("a", { commits: HISTORY, hasMore: true });

		expect(pager).toMatchObject({ olderOid: null, hasMore: true });
	});

	it("steps past a merge to the row beside it, whatever its parents are", () => {
		const pager = pagerAt("side", { commits: MERGED, hasMore: false });

		expect(pager).toMatchObject({ newerOid: "merge", olderOid: "main" });
	});

	it("names every child of a commit two branches start from", () => {
		const pager = pagerAt("base", { commits: MERGED, hasMore: false });

		expect(pager?.childOids).toEqual(["side", "main"]);
	});

	it("has no place for a commit that is not loaded", () => {
		expect(pagerAt("unloaded", { commits: HISTORY, hasMore: true })).toBeNull();
	});
});
