import { describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../__tests__/helpers/factories";
import {
	AUTHOR_AVATAR_WIDTH,
	authorContentWidth,
	authorShowsName,
	columnFloors,
	DEFAULT_WIDTHS,
	dateContentWidth,
	FIT_CAPS,
	graphTargetWidth,
	headerMinWidths,
	MESSAGE_FIT,
	MESSAGE_FLOOR,
	messageFit,
	refContentWidth,
	sanitizeLegacyColumnWidths,
	shaContentWidth,
	shareBudget,
	showsHeaderLabel,
	tableMinWidth,
} from "./column-widths.js";
import type { GraphCommit } from "./command-replies.js";
import {
	COLUMN_PADDING_X,
	DEFAULT_GRAPH_SETTINGS,
	LANE_WIDTH,
	PILL_FONT_BOLD,
} from "./graph-constants.js";
import { buildRefPills } from "./ref-pill-data.js";
import { relativeLabel } from "./relative-time.js";
import type { TextFont } from "./text-measure.js";

// A proportional font, faked: digits and round glyphs are wider than the rest,
// so two strings of equal length can still measure differently — as they do on
// screen, and as the date rule depends on. No canvas, no jsdom.
const WIDE_GLYPH = /[0-9mwMW]/;
function measure(text: string): number {
	return [...text].reduce((w, ch) => w + (WIDE_GLYPH.test(ch) ? 10 : 6), 0);
}

const PADDING = 2 * COLUMN_PADDING_X;

// HEAD's pill renders bold, so a metric that ignores the font cannot tell
// whether a width was measured in the font the pill is drawn in.
function measureByFont(text: string, font: TextFont): number {
	return measure(text) + (font === PILL_FONT_BOLD ? text.length : 0);
}

/** The labels the pills show when the ref column is `width` wide. */
function pillLabels(commits: GraphCommit[], width: number): string[] {
	const nodes = commits.map((commit, y) => ({
		oid: commit.oid,
		x: 0,
		y,
		colorIndex: 0,
		isMerge: false,
		isBranchTip: false,
		isStash: false,
		isWip: false,
	}));

	return buildRefPills(nodes, commits, {
		width,
		measure: measureByFont,
		settings: DEFAULT_GRAPH_SETTINGS,
	}).map((pill) => pill.truncatedLabel);
}

describe("authorContentWidth", () => {
	it("fits the longest author name, with room for the avatar", () => {
		const commits = [
			makeCommit({ oid: "a".repeat(40), author_name: "Ada" }),
			makeCommit({ oid: "b".repeat(40), author_name: "Grace Hopper" }),
		];

		expect(authorContentWidth(commits, measure)).toBe(
			measure("Grace Hopper") + PADDING + AUTHOR_AVATAR_WIDTH,
		);
	});

	// The WIP row and stash rows render no author, so measuring their empty or
	// synthetic names would only ever shrink nothing and confuse the reading.
	it("ignores the WIP row", () => {
		const commits = [
			makeCommit({ oid: "__wip__", author_name: "a very long WIP author" }),
			makeCommit({ oid: "b".repeat(40), author_name: "Ada" }),
		];

		expect(authorContentWidth(commits, measure)).toBe(
			measure("Ada") + PADDING + AUTHOR_AVATAR_WIDTH,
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

		expect(authorContentWidth(commits, measure)).toBe(
			measure("Ada") + PADDING + AUTHOR_AVATAR_WIDTH,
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
			expect(authorContentWidth([], measure)).toBe(0);
		});
	});
});

describe("dateContentWidth", () => {
	// The cell shows a relative label that changes as the commit ages, so the
	// column is sized for the widest label the clock can produce — not for
	// whatever it happens to say right now.
	it("fits the widest label the relative clock can produce", () => {
		expect(dateContentWidth(measure)).toBe(measure("12mo ago") + PADDING);
	});

	it("rounds a fractional measurement up so the label is not cut", () => {
		const fractional = (text: string) => text.length * 6.3;

		expect(dateContentWidth(fractional)).toBe(51 + PADDING);
	});

	it("is wider than the label showing at this moment", () => {
		expect(dateContentWidth(measure)).toBeGreaterThan(
			measure("just now") + PADDING,
		);
	});

	// WIDEST_LABELS is hand-maintained beside the formatter that fills the cell.
	// Derive the vocabulary from relativeLabel itself — one label per bucket plus
	// its boundary — so a new or reworded bucket joins this expectation instead of
	// silently clipping the column.
	it("fits every label the formatter can emit", () => {
		const nowMinute = 30_000_000;
		const vocabulary = [
			0, 1, 59, 60, 1439, 1440, 43199, 43200, 525599, 525600, 5_256_000,
		].map((minutesAgo) =>
			relativeLabel((nowMinute - minutesAgo) * 60, nowMinute),
		);

		const widest = Math.max(...vocabulary.map((label) => measure(label)));

		expect(dateContentWidth(measure)).toBe(widest + PADDING);
	});
});

describe("shaContentWidth", () => {
	it("fits a seven-character abbreviated sha", () => {
		expect(shaContentWidth(measure)).toBe(measure("0000000") + PADDING);
	});

	it("rounds a fractional measurement up so the last glyph is not clipped", () => {
		const fractional = (text: string) => text.length * 6.5;

		expect(shaContentWidth(fractional)).toBe(46 + PADDING);
	});
});

describe("graphTargetWidth", () => {
	it("fits every lane", () => {
		expect(graphTargetWidth(3, LANE_WIDTH)).toBe(3 * LANE_WIDTH + PADDING);
	});

	it("keeps one lane's width for a graph with no commits", () => {
		expect(graphTargetWidth(0, LANE_WIDTH)).toBe(LANE_WIDTH + PADDING);
	});

	// The header word no longer sets the width: a graph narrower than "Graph"
	// shows the header's icon, so auto-fit is free to size to the lanes alone.
	describe("when the lanes are narrower than the header word", () => {
		it("still fits the lanes rather than the word", () => {
			expect(graphTargetWidth(1, LANE_WIDTH)).toBe(LANE_WIDTH + PADDING);
		});
	});
});

describe("headerMinWidths", () => {
	it("fits each header label plus its padding and breathing room", () => {
		expect(headerMinWidths(measure).author).toBe(measure("Author") + PADDING);
	});

	it("covers every resizable column", () => {
		expect(Object.keys(headerMinWidths(measure)).sort()).toEqual([
			"author",
			"date",
			"diff",
			"graph",
			"ref",
			"sha",
		]);
	});
});

describe("columnFloors", () => {
	it("lets the graph shrink to a single lane of commits", () => {
		expect(columnFloors(measure).graph).toBe(LANE_WIDTH + PADDING);
	});

	it("lets Author shrink to its avatar alone", () => {
		expect(columnFloors(measure).author).toBe(AUTHOR_AVATAR_WIDTH + PADDING);
	});

	it("covers every resizable column", () => {
		expect(Object.keys(columnFloors(measure)).sort()).toEqual([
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

		// Narrower, every pill was cut to a sliver of capsule and icon.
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
		expect(columnFloors(measure).sha).toBe(shaContentWidth(measure));
	});

	it("keeps the widest date label whole", () => {
		expect(columnFloors(measure).date).toBe(dateContentWidth(measure));
	});

	it.each(["sha", "date"] as const)(
		"leaves the %s header its word at the floor",
		(column) => {
			expect(columnFloors(measure)[column]).toBeGreaterThanOrEqual(
				headerMinWidths(measure)[column],
			);
		},
	);

	// A cell that still shows something narrower than its header word shows the
	// header's icon there, so the word must not set its floor: that dependency
	// is what kept the graph two lanes wide.
	it.each(["ref", "graph", "diff", "author"] as const)(
		"lets %s narrow past its header word",
		(column) => {
			expect(columnFloors(measure)[column]).toBeLessThan(
				headerMinWidths(measure)[column],
			);
		},
	);
});

describe("authorShowsName", () => {
	const floor = columnFloors(measure).author;
	const shortest = measure("Abc…");

	it("shows the name beside the avatar when a few letters of it fit", () => {
		expect(authorShowsName(floor + shortest, measure)).toBe(true);
	});

	it("leaves the avatar alone when fewer letters would fit", () => {
		expect(authorShowsName(floor + shortest - 1, measure)).toBe(false);
	});
});

describe("messageFit", () => {
	it("asks for Message's fit while Message shows", () => {
		expect(messageFit({ message: true })).toBe(MESSAGE_FIT);
	});

	it("asks for nothing while Message is hidden", () => {
		expect(messageFit({ message: false })).toBe(0);
	});
});

describe("showsHeaderLabel", () => {
	it("shows the word when the column fits it", () => {
		expect(showsHeaderLabel(100, 50)).toBe(true);
	});

	it("hides the word when the column is narrower than it", () => {
		expect(showsHeaderLabel(30, 50)).toBe(false);
	});

	// At exactly the label's own minimum the word still fits, which is what that
	// minimum means.
	it("shows the word at exactly its minimum", () => {
		expect(showsHeaderLabel(50, 50)).toBe(true);
	});
});

describe("refContentWidth", () => {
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

	// A row draws its highest-priority ref and folds the rest into a badge, so
	// the column is sized to that pill, not to the longest name the row holds.
	it("leaves the widest pill no room to spare", () => {
		const width = refContentWidth(page, measureByFont);

		expect(pillLabels(page, width - 1)).not.toContain("backup-pre-rebase");
	});

	it("fits HEAD's pill in the bold font it is drawn in", () => {
		const onlyHead = [
			makeCommit({
				oid: "a".repeat(40),
				refs: [makeRef({ short_name: "backup-pre-rebase", is_head: true })],
			}),
		];

		const width = refContentWidth(onlyHead, measureByFont);

		expect(pillLabels(onlyHead, width)).toEqual(["backup-pre-rebase"]);
	});

	// The WIP row and stash rows draw no pill in this column.
	it.each([
		["the WIP row", { oid: "__wip__" }],
		["a stash row", { oid: "c".repeat(40), is_stash: true }],
	])("ignores %s", (_name, row) => {
		const withRow = [
			...page,
			makeCommit({
				...row,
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

describe("shareBudget", () => {
	const floors = columnFloors(measure);
	const everyColumn = [
		"ref",
		"graph",
		"diff",
		"author",
		"date",
		"sha",
	] as const;
	const wanted = {
		ref: 100,
		graph: 60,
		diff: 96,
		author: 90,
		date: floors.date,
		sha: floors.sha,
	};
	const wantedTotal = Object.values(wanted).reduce((sum, w) => sum + w, 0);
	const roomy = { rowWidth: 1600, reserved: MESSAGE_FLOOR, messageFit: 0 };

	it("gives each column its fit when the row has room for them all", () => {
		expect(
			shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
			}),
		).toEqual(wanted);
	});

	it.each(["ref", "author"] as const)(
		"stops the %s fit at its cap",
		(column) => {
			const widths = shareBudget({
				floors,
				wanted: { ...wanted, [column]: 500 },
				fitted: everyColumn,
				...roomy,
			});

			expect(widths[column]).toBe(FIT_CAPS[column]);
		},
	);

	it("stops the graph fit at a third of the row", () => {
		const widths = shareBudget({
			floors,
			wanted: { ...wanted, graph: 500 },
			fitted: everyColumn,
			rowWidth: 900,
			reserved: 0,
			messageFit: 0,
		});

		expect(widths.graph).toBe(300);
	});

	it("raises a fit narrower than its column's floor to that floor", () => {
		const widths = shareBudget({
			floors,
			wanted: { ...wanted, ref: floors.ref - 10 },
			fitted: everyColumn,
			...roomy,
		});

		expect(widths.ref).toBe(floors.ref);
	});

	it("lays out only the columns it is given", () => {
		const widths = shareBudget({
			floors,
			wanted,
			fitted: ["ref", "graph"],
			...roomy,
		});

		expect(widths).toEqual({ ref: 100, graph: 60 });
	});

	describe("when the fits overrun the budget", () => {
		const yieldOrder = ["author", "diff", "ref", "graph"] as const;

		// One pixel more than the columns ahead of it can give, so those reach
		// their floors and this one gives exactly that pixel.
		it.each(
			yieldOrder.map((column, i) => [column, yieldOrder.slice(0, i)] as const),
		)(
			"takes from %s only once the columns ahead of it are at their floors",
			(column, ahead) => {
				const spare = ahead.reduce((sum, c) => sum + wanted[c] - floors[c], 0);
				const budget = wantedTotal - spare - 1;

				const widths = shareBudget({
					floors,
					wanted,
					fitted: everyColumn,
					rowWidth: 1600,
					reserved: 1600 - budget,
					messageFit: 0,
				});

				expect(widths).toEqual({
					...wanted,
					...Object.fromEntries(ahead.map((c) => [c, floors[c]])),
					[column]: wanted[column] - 1,
				});
			},
		);

		it("holds every column at its floor when even the floors overrun", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				rowWidth: 1600,
				reserved: 1590,
				messageFit: 0,
			});

			expect(widths).toEqual(floors);
		});
	});

	describe("when the fits leave Message less than its fit", () => {
		const exactFit = 1600 - wantedTotal;

		it("narrows Author toward its avatar first", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
				messageFit: exactFit + 10,
			});

			expect(widths).toEqual({ ...wanted, author: wanted.author - 10 });
		});

		it("takes nothing more for it once Author is at its avatar", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
				messageFit: exactFit + 500,
			});

			expect(widths).toEqual({ ...wanted, author: floors.author });
		});

		// A column dragged into Message must not narrow Author, whose edge would
		// then carry the dragged edge away from the pointer.
		it("leaves Author alone for a user width the row still has room for", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				rowWidth: 1600,
				reserved: exactFit,
				messageFit: exactFit,
			});

			expect(widths).toEqual(wanted);
		});
	});

	describe("while the list is unmeasured", () => {
		it("applies the pixel caps alone", () => {
			const widths = shareBudget({
				floors,
				wanted: { ...wanted, ref: 500, graph: 900 },
				fitted: everyColumn,
				rowWidth: 0,
				reserved: MESSAGE_FLOOR,
				messageFit: 0,
			});

			expect(widths).toEqual({ ...wanted, ref: FIT_CAPS.ref, graph: 900 });
		});
	});
});

describe("sanitizeLegacyColumnWidths", () => {
	it("keeps a width the user could have set", () => {
		const widths = sanitizeLegacyColumnWidths({
			...DEFAULT_WIDTHS,
			author: 180,
		});

		expect(widths.author).toBe(180);
	});

	it("fills a key the stored layout never had", () => {
		const stored = { ref: 150 };

		expect(sanitizeLegacyColumnWidths(stored).sha).toBe(DEFAULT_WIDTHS.sha);
	});

	// Each of these reached the layout before: a NaN width made every drag
	// produce NaN and persisted it, so the column could not be dragged back.
	describe("when the stored value is not a usable width", () => {
		const unusable = [
			["null", null],
			["a string", "120"],
			["NaN", Number.NaN],
			["infinity", Number.POSITIVE_INFINITY],
			["negative", -40],
			["zero", 0],
			["an object", {}],
		] as const;

		it.each(unusable)("falls back to the default for %s", (_name, value) => {
			const stored = { author: value };

			expect(sanitizeLegacyColumnWidths(stored).author).toBe(
				DEFAULT_WIDTHS.author,
			);
		});
	});

	// A user width has no ceiling.
	it("keeps a width however wide the user left it", () => {
		const stored = { graph: 900 };

		expect(sanitizeLegacyColumnWidths(stored).graph).toBe(900);
	});

	describe("when there is no stored layout at all", () => {
		it("returns the defaults", () => {
			expect(sanitizeLegacyColumnWidths(undefined)).toEqual(DEFAULT_WIDTHS);
		});
	});
});

describe("tableMinWidth", () => {
	const shown = {
		ref: true,
		graph: true,
		message: true,
		diff: true,
		author: true,
		date: true,
		sha: true,
	};
	const widths = {
		ref: 100,
		graph: 40,
		diff: 90,
		author: 120,
		date: 60,
		sha: 50,
	};

	it("is every shown sized column at its width, and Message at its floor", () => {
		expect(tableMinWidth(widths, shown)).toBe(460 + MESSAGE_FLOOR);
	});

	it("leaves a hidden column out", () => {
		expect(tableMinWidth(widths, { ...shown, author: false })).toBe(
			340 + MESSAGE_FLOOR,
		);
	});

	it("keeps no floor for a Message that is hidden", () => {
		expect(tableMinWidth(widths, { ...shown, message: false })).toBe(460);
	});
});
