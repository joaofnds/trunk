import { describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import {
	measureByFont,
	measureGlyphs,
	pillLabels,
} from "../../__tests__/helpers/graph/pill-labels.js";
import { DETACHED_HEAD } from "../../__tests__/helpers/graph-commits.js";
import { relativeLabel } from "../relative-time.js";
import {
	AUTHOR_AVATAR_WIDTH,
	authorContentWidth,
	authorShowsName,
	columnFloors,
	dateContentWidth,
	graphTargetWidth,
	headerMinWidths,
	messageContentWidth,
	refContentWidth,
	refFloor,
	shaContentWidth,
} from "./column-content.js";
import { COLUMN_PADDING_X, LANE_WIDTH } from "./graph-constants.js";

const PADDING = 2 * COLUMN_PADDING_X;

describe(authorContentWidth, () => {
	it("fits the longest author name, with room for the avatar", () => {
		const commits = [
			makeCommit({ oid: "a".repeat(40), author_name: "Ada" }),
			makeCommit({ oid: "b".repeat(40), author_name: "Grace Hopper" }),
		];

		expect(authorContentWidth(commits, measureGlyphs)).toBe(
			measureGlyphs("Grace Hopper") + PADDING + AUTHOR_AVATAR_WIDTH,
		);
	});

	it("ignores stash rows", () => {
		const commits = [
			makeCommit({
				oid: "a".repeat(40),
				author_name: "a very long stash author",
				is_stash: true,
			}),
			makeCommit({ oid: "b".repeat(40), author_name: "Ada" }),
		];

		expect(authorContentWidth(commits, measureGlyphs)).toBe(
			measureGlyphs("Ada") + PADDING + AUTHOR_AVATAR_WIDTH,
		);
	});

	// WebKit lays a box out in 64ths of a pixel, so a fit a hair short of the
	// name ends it in an ellipsis.
	it("rounds a fractional measurement up so the name is not cut", () => {
		const fractional = (text: string) => text.length * 6.5;
		const commits = [makeCommit({ oid: "a".repeat(40), author_name: "Ada" })];

		expect(authorContentWidth(commits, fractional)).toBe(
			20 + PADDING + AUTHOR_AVATAR_WIDTH,
		);
	});

	describe("when the page holds nothing measurable", () => {
		it("asks for no width", () => {
			expect(authorContentWidth([], measureGlyphs)).toBe(0);
		});
	});
});

describe(messageContentWidth, () => {
	it("fits the longest summary, a stash's included", () => {
		const commits = [
			makeCommit({ oid: "a".repeat(40), summary: "fix: it" }),
			makeCommit({
				oid: "b".repeat(40),
				summary: "WIP on main",
				is_stash: true,
			}),
		];

		expect(messageContentWidth(commits, measureGlyphs)).toBe(
			measureGlyphs("WIP on main") + PADDING,
		);
	});

	it("rounds a fractional measurement up so the summary is not cut", () => {
		const fractional = (text: string) => text.length * 6.5;
		const commits = [makeCommit({ oid: "a".repeat(40), summary: "fix" })];

		expect(messageContentWidth(commits, fractional)).toBe(20 + PADDING);
	});

	it("asks for no width when the page holds no commits", () => {
		expect(messageContentWidth([], measureGlyphs)).toBe(0);
	});
});

describe(dateContentWidth, () => {
	it("fits the widest label the relative clock can produce", () => {
		expect(dateContentWidth(measureGlyphs)).toBe(
			measureGlyphs("12mo ago") + PADDING,
		);
	});

	it("rounds a fractional measurement up so the label is not cut", () => {
		const fractional = (text: string) => text.length * 6.3;

		expect(dateContentWidth(fractional)).toBe(51 + PADDING);
	});

	it("is wider than the label showing at this moment", () => {
		expect(dateContentWidth(measureGlyphs)).toBeGreaterThan(
			measureGlyphs("just now") + PADDING,
		);
	});

	// WIDEST_LABELS is hand-maintained beside the formatter that fills the cell.
	// Derive the vocabulary from relativeLabel itself, with one label per bucket
	// and one at its boundary, so a new or reworded bucket joins this expectation instead of
	// silently clipping the column.
	it("fits every label the formatter can emit", () => {
		const nowMinute = 30_000_000;
		const vocabulary = [
			0, 1, 59, 60, 1439, 1440, 43199, 43200, 525599, 525600, 5_256_000,
		].map((minutesAgo) =>
			relativeLabel((nowMinute - minutesAgo) * 60, { nowMinute }),
		);

		const widest = Math.max(...vocabulary.map((label) => measureGlyphs(label)));

		expect(dateContentWidth(measureGlyphs)).toBe(widest + PADDING);
	});
});

describe(shaContentWidth, () => {
	it("fits a seven-character abbreviated sha", () => {
		expect(shaContentWidth(measureGlyphs)).toBe(
			measureGlyphs("0000000") + PADDING,
		);
	});

	it("rounds a fractional measurement up so the last glyph is not clipped", () => {
		const fractional = (text: string) => text.length * 6.5;

		expect(shaContentWidth(fractional)).toBe(46 + PADDING);
	});
});

describe(graphTargetWidth, () => {
	it("fits every lane", () => {
		expect(graphTargetWidth(3)).toBe(3 * LANE_WIDTH + PADDING);
	});

	it("keeps one lane's width for a graph with no commits", () => {
		expect(graphTargetWidth(0)).toBe(LANE_WIDTH + PADDING);
	});

	describe("when the lanes are narrower than the header word", () => {
		it("still fits the lanes rather than the word", () => {
			expect(graphTargetWidth(1)).toBe(LANE_WIDTH + PADDING);
		});
	});
});

describe(headerMinWidths, () => {
	it("fits each header label plus its padding and breathing room", () => {
		expect(headerMinWidths(measureGlyphs).author).toBe(
			measureGlyphs("Author") + PADDING,
		);
	});

	it("covers every resizable column", () => {
		expect(Object.keys(headerMinWidths(measureGlyphs)).sort()).toEqual([
			"author",
			"date",
			"diff",
			"graph",
			"ref",
			"sha",
		]);
	});
});

describe(columnFloors, () => {
	it("lets the graph shrink to a single lane of commits", () => {
		expect(columnFloors(measureGlyphs).graph).toBe(LANE_WIDTH + PADDING);
	});

	it("lets Author shrink to its avatar alone", () => {
		expect(columnFloors(measureGlyphs).author).toBe(
			AUTHOR_AVATAR_WIDTH + PADDING,
		);
	});

	it("covers every resizable column", () => {
		expect(Object.keys(columnFloors(measureGlyphs)).sort()).toEqual([
			"author",
			"date",
			"diff",
			"graph",
			"ref",
			"sha",
		]);
	});

	describe("for the Branch/Tag column", () => {
		const onMain = [
			makeCommit({
				oid: "a".repeat(40),
				refs: [makeRef({ short_name: "main", is_head: true })],
			}),
		];

		it("leaves room for HEAD's `main` pill whole", () => {
			const floor = columnFloors(measureByFont).ref;

			expect(pillLabels(onMain, floor)).toEqual(["main"]);
		});

		it("leaves no more room than that", () => {
			const floor = columnFloors(measureByFont).ref;

			expect(pillLabels(onMain, floor - 1)).not.toEqual(["main"]);
		});
	});

	it("keeps every character of a seven-character sha", () => {
		expect(columnFloors(measureGlyphs).sha).toBe(
			shaContentWidth(measureGlyphs),
		);
	});

	it("keeps the widest date label whole", () => {
		expect(columnFloors(measureGlyphs).date).toBe(
			dateContentWidth(measureGlyphs),
		);
	});

	it.each(["sha", "date"] as const)(
		"leaves the %s header its word at the floor",
		(column) => {
			expect(columnFloors(measureGlyphs)[column]).toBeGreaterThanOrEqual(
				headerMinWidths(measureGlyphs)[column],
			);
		},
	);

	it.each(["ref", "graph", "diff", "author"] as const)(
		"lets %s narrow past its header word",
		(column) => {
			expect(columnFloors(measureGlyphs)[column]).toBeLessThan(
				headerMinWidths(measureGlyphs)[column],
			);
		},
	);
});

describe(refFloor, () => {
	const detached = [
		makeCommit({ oid: "a".repeat(40), refs: [DETACHED_HEAD] }),
		makeCommit({
			oid: "b".repeat(40),
			refs: [makeRef({ short_name: "main" })],
		}),
	];

	it("leaves room for the label of a detached HEAD whole", () => {
		const floor = refFloor(detached, measureByFont);

		expect(pillLabels(detached, floor)).toEqual(["HEAD", "main"]);
	});

	it("leaves no more room than that", () => {
		const floor = refFloor(detached, measureByFont);

		expect(pillLabels(detached, floor - 1)).not.toContain("HEAD");
	});

	it("is the page's fit where the label of a detached HEAD is the widest", () => {
		const measure = (text: string) => measureGlyphs(text) * 1.01;

		expect(refFloor(detached, measure)).toBe(
			refContentWidth(detached, measure),
		);
	});

	it("is the column's own floor on a page of longer names", () => {
		const page = [
			makeCommit({
				oid: "a".repeat(40),
				refs: [makeRef({ short_name: "backup-pre-rebase", is_head: true })],
			}),
		];

		expect(refFloor(page, measureByFont)).toBe(columnFloors(measureByFont).ref);
	});
});

describe(authorShowsName, () => {
	const floor = columnFloors(measureGlyphs).author;
	const shortest = measureGlyphs("Abc…");

	it("shows the name beside the avatar when a few letters of it fit", () => {
		expect(authorShowsName(floor + shortest, measureGlyphs)).toBe(true);
	});

	it("leaves the avatar alone when fewer letters would fit", () => {
		expect(authorShowsName(floor + shortest - 1, measureGlyphs)).toBe(false);
	});
});

describe(refContentWidth, () => {
	const head = makeRef({ short_name: "main", is_head: true });
	const topic = makeRef({ short_name: "backup-pre-rebase" });
	const topicRemote = makeRef({
		short_name: "origin/backup-pre-rebase",
		ref_type: "RemoteBranch",
	});
	const page = [
		makeCommit({ oid: "a".repeat(40), refs: [head] }),
		makeCommit({ oid: "b".repeat(40), refs: [topic, topicRemote] }),
	];

	it("gives every pill on the page room for its whole label", () => {
		const width = refContentWidth(page, measureByFont);

		expect(pillLabels(page, width)).toEqual(["main", "backup-pre-rebase"]);
	});

	it("leaves the widest pill no room to spare", () => {
		const width = refContentWidth(page, measureByFont);

		expect(pillLabels(page, width - 1)).not.toContain("backup-pre-rebase");
	});

	it("fits HEAD's pill in the heavier font it is drawn in", () => {
		const onlyHead = [
			makeCommit({
				oid: "a".repeat(40),
				refs: [makeRef({ short_name: "backup-pre-rebase", is_head: true })],
			}),
		];

		const width = refContentWidth(onlyHead, measureByFont);

		expect(pillLabels(onlyHead, width)).toEqual(["backup-pre-rebase"]);
	});

	it("ignores a stash row", () => {
		const withRow = [
			...page,
			makeCommit({
				oid: "c".repeat(40),
				is_stash: true,
				refs: [makeRef({ short_name: "a-far-longer-name-than-any-other" })],
			}),
		];

		expect(refContentWidth(withRow, measureByFont)).toBe(
			refContentWidth(page, measureByFont),
		);
	});

	describe("when the page carries no refs", () => {
		it("asks for no width", () => {
			const bare = [makeCommit({ oid: "a".repeat(40) })];

			expect(refContentWidth(bare, measureByFont)).toBe(0);
		});
	});
});
