import { describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import { laneRefForRow } from "./lane-ref.js";

describe(laneRefForRow, () => {
	it("names the ref that claimed the row's lane", () => {
		const commits = [
			makeCommit({ oid: "A", lane_ref: makeRef({ short_name: "main" }) }),
		];

		expect(laneRefForRow(commits, 0)?.short_name).toBe("main");
	});

	it("names the lane's ref, not a nearer one the row happens to carry", () => {
		const commits = [
			makeCommit({
				oid: "A",
				refs: [makeRef({ short_name: "v1.0.0", ref_type: "Tag" })],
				lane_ref: makeRef({ short_name: "main" }),
			}),
		];

		expect(laneRefForRow(commits, 0)?.short_name).toBe("main");
	});

	it("is nothing when no ref claimed the row's lane", () => {
		const commits = [makeCommit({ oid: "A" })];

		expect(laneRefForRow(commits, 0)).toBeUndefined();
	});

	it("is nothing for a row that does not exist", () => {
		expect(laneRefForRow([], 3)).toBeUndefined();
	});
});
