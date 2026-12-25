import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import type { Change } from "../command-replies.js";
import { type WipStats, wipStatsOf } from "./wip-badges.js";

const NOTHING: WipStats = {
	modified: 0,
	new: 0,
	deleted: 0,
	renamed: 0,
	typechange: 0,
	conflicted: 0,
};

describe("wipStatsOf", () => {
	it("counts nothing in a clean working tree", () => {
		expect(wipStatsOf([])).toEqual(NOTHING);
	});

	it.each<[Change, keyof WipStats]>([
		["Modified", "modified"],
		["New", "new"],
		["Deleted", "deleted"],
		["Renamed", "renamed"],
		["Typechange", "typechange"],
		["Conflicted", "conflicted"],
	])("counts a %s file under its own badge", (change, badge) => {
		expect(wipStatsOf([makeFile("a", change)])).toEqual({
			...NOTHING,
			[badge]: 1,
		});
	});

	it("counts a file staged and then changed again once", () => {
		const files = [makeFile("a"), makeFile("b"), makeFile("a")];

		expect(wipStatsOf(files)).toEqual({ ...NOTHING, modified: 2 });
	});

	it.each<{ sides: [Change, Change]; badge: keyof WipStats }>([
		{ sides: ["Modified", "Conflicted"], badge: "conflicted" },
		{ sides: ["New", "Modified"], badge: "new" },
		{ sides: ["New", "Deleted"], badge: "new" },
		{ sides: ["Renamed", "Deleted"], badge: "deleted" },
		{ sides: ["Renamed", "Modified"], badge: "renamed" },
		{ sides: ["Typechange", "Modified"], badge: "typechange" },
	])(
		"counts a file that is $sides on its two sides as $badge",
		({ sides, badge }) => {
			const [staged, unstaged] = sides;

			expect(
				wipStatsOf([makeFile("a", staged), makeFile("a", unstaged)]),
			).toEqual({ ...NOTHING, [badge]: 1 });
		},
	);

	it("tells apart two names that read the same in different bytes", () => {
		const twin = makeFile(String.raw`n-\xff`, "New");

		expect(wipStatsOf([twin, { ...twin, path_bytes: [110, 45, 255] }])).toEqual(
			{ ...NOTHING, new: 2 },
		);
	});
});
