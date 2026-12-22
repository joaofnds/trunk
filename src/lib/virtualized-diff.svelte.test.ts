import { render } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub";
import { drawPageIn, isChosen } from "../__tests__/helpers/page-fonts.js";
import { aThread } from "../__tests__/helpers/thread-fixture";
import VirtualizedDiffHost from "./__tests__/VirtualizedDiffHost.svelte";
import type { FileDiff, Thread } from "./command-replies.js";
import { disablePerf, enablePerf, flushPerf, type PerfSink } from "./perf.js";
import type {
	DiffListHandle,
	InlineVirtualizedDiff,
	SplitVirtualizedDiff,
} from "./virtualized-diff.svelte.js";

// jsdom reports a zero box for every element, so nothing measures. Every case
// here gives the pane a real box; the shared 900px width makes the metrics
// probe's "i", "W" and "0" runs measure equal, which reports a 9px monospace
// character — the same numbers the view suites lean on.
beforeEach(() => stubLayout({ width: 900, height: 400 }));
afterEach(() => {
	restoreLayout();
	vi.unstubAllGlobals();
});

// One hunk, five lines, widest content 14 columns ("context before"), line
// numbers up to two digits — so gutterChars is 3 and columns[0] is 14.
const modifiedFile: FileDiff = {
	path: "src/main.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -10,4 +10,4 @@",
			old_start: 10,
			old_lines: 4,
			new_start: 10,
			new_lines: 4,
			lines: [
				{
					origin: "Context",
					content: "context before",
					old_lineno: 10,
					new_lineno: 10,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "added one",
					old_lineno: null,
					new_lineno: 11,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Delete",
					content: "removed",
					old_lineno: 11,
					new_lineno: null,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Context",
					content: "after",
					old_lineno: 12,
					new_lineno: 12,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Context",
					content: "last",
					old_lineno: 13,
					new_lineno: 13,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

function anchoredThread(): Thread {
	return aThread({
		id: "t1",
		anchor: {
			commit_oid: "abc123",
			file_path: "src/main.ts",
			source: "FullFile",
			side: "New",
			start_line: 11,
			end_line: 11,
		},
	});
}

interface HostProps {
	layout: "inline" | "split";
	fileDiffs: FileDiff[];
	wordWrap: boolean;
	comments?: Thread[];
	list?: DiffListHandle | null;
	numberColumns?: 1 | 2;
	blameColumn?: boolean;
	onready: (vd: InlineVirtualizedDiff | SplitVirtualizedDiff) => void;
}

function mount(overrides: Partial<HostProps> = {}) {
	let vd!: InlineVirtualizedDiff;
	const props: HostProps = {
		layout: "inline",
		fileDiffs: [modifiedFile],
		wordWrap: false,
		onready: (created) => {
			vd = created;
		},
		...overrides,
	};
	const rendered = render(VirtualizedDiffHost, { props });
	return { ...rendered, props, vd };
}

describe("createVirtualizedDiff", () => {
	it("publishes code geometry before the live conversation reports a height", () => {
		const { vd } = mount({ comments: [anchoredThread()] });

		expect(vd.ready).toBe(true);
		expect(vd.heights).toContainEqual(expect.stringMatching(/^comment:/));
		expect(vd.isReady()).toBe(false);
	});

	it("refuses to wrap on a proportional font", () => {
		// The "W" run measures wider than the "i" run, which is the condition
		// under which character-count arithmetic stops being exact.
		stubLayout({
			replace: true,
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") ? { width: 990 } : undefined,
		});

		const { vd } = mount({ wordWrap: true });

		expect(vd.metrics?.monospace).toBe(false);
		expect(vd.wrapActive).toBe(false);
	});

	it("gives the two layouts different column budgets for the same pane", () => {
		const { vd: inline } = mount({ layout: "inline" });
		const { vd: split } = mount({ layout: "split" });

		// Inline: the full 900px pane less 35px chrome, two 3-char gutters and
		// the 3-char marker column at 9px. Split: half the pane less 28px chrome,
		// one gutter and that side's marker column.
		expect(inline.availableColumns).toBe(87);
		expect(split.availableColumns).toBe(40);
	});

	it("wraps a file shown whole into the pane less its one number column", () => {
		const { vd } = mount({ layout: "inline", numberColumns: 1 });

		// The 900px pane less 27px chrome, one 3-char gutter and the 3-char marker
		// column at 9px.
		expect(vd.availableColumns).toBe(91);
	});

	it("reports the marker width in ch from the model's marker columns", () => {
		const { vd } = mount({ comments: [anchoredThread()] });

		expect(vd.markerW).toBe("3ch");
	});

	it("reports the gutter width in ch from the model's gutter columns", () => {
		const { vd } = mount();

		expect(vd.gutterW).toBe("3ch");
	});

	describe("while the blame column shows", () => {
		it("wraps the code into the pane less the column", () => {
			const { vd } = mount({ layout: "inline", blameColumn: true });

			// The 87 columns the pane holds without it, less the column's 24.
			expect(vd.availableColumns).toBe(63);
		});

		it("widens every inline row by the column", () => {
			const { vd } = mount({ blameColumn: true });

			// The 242px the rows take without it, and 24 columns at 9px.
			expect(vd.contentWidth).toBe(`${242 + 24 * 9}px`);
		});

		it("takes the split column evenly from the two halves", () => {
			const { vd } = mount({ layout: "split", blameColumn: true });

			// Half of the 900px pane less the 64px column, less 28px chrome, one
			// gutter and the marker column, at 9px.
			expect(vd.availableColumns).toBe(37);
		});

		it("pans each split half as far as the column narrows it", () => {
			const { vd } = mount({ layout: "split", blameColumn: true });

			// The 208px the widest side takes, and the half of the column its half
			// gives up.
			expect(vd.contentWidth).toBe(`calc(${208 + 32}px + 50cqi)`);
		});

		it("reports the split column's width in pixels", () => {
			const { vd } = mount({ layout: "split", blameColumn: true });

			expect(vd.blameW).toBe("64px");
		});

		it("reports the column's width in pixels", () => {
			const { vd } = mount({ blameColumn: true });

			expect(vd.blameW).toBe(`${24 * 9}px`);
		});
	});

	it("builds every height from character arithmetic and reports the build as a named observation", async () => {
		const observed: {
			name: string;
			attrs?: Record<string, string | number>;
		}[] = [];
		const sink: PerfSink = {
			async write(lines) {
				for (const line of lines) observed.push(JSON.parse(line));
			},
		};
		enablePerf({ sink, frames: false });

		const { vd } = mount();
		expect(vd.heights).toEqual([18, 18, 18, 18, 18]);

		await flushPerf();
		disablePerf();

		const byName = new Map(observed.map((s) => [s.name, s.attrs]));
		expect(byName.get("diff.rowHeights")).toEqual({ rows: 5, wrap: "false" });
	});

	it("expresses the content width in pixels, never ch", () => {
		// Milestone 1's other defect: a width in ch on a div outside the rows
		// resolves against the app's proportional font, not the diff row's.
		const { vd: inline } = mount();
		// Three gutter columns twice, three marker columns and 14 content columns
		// at 9px, plus 35px of padding, border and gutter gaps.
		expect(inline.contentWidth).toBe("242px");
		expect(inline.contentWidth).not.toContain("ch");

		const { vd: split } = mount({ layout: "split" });
		expect(split.contentWidth).toMatch(/^calc\(\d+px \+ 50cqi\)$/);
	});

	it("measures the rows again when the monospace font changes", async () => {
		stubLayout({
			replace: true,
			width: 900,
			height: 400,
			measure: (el) =>
				el.tagName === "SPAN" && isChosen("monospace")
					? { width: 1800 }
					: undefined,
		});
		const { vd } = mount();

		await drawPageIn({ monospace: "Wide" });

		// The 242px the rows take at 9px a character, 35px of it chrome, at 18px.
		expect(vd.contentWidth).toBe(`${(242 - 35) * 2 + 35}px`);
	});

	it("gives each side its own pan ceiling from that side's full width", () => {
		// One pair row: a 27-column deleted line against a 5-column added one,
		// with a single-digit line number, so gutterChars is 2.
		const asymmetric: FileDiff = {
			path: "src/asym.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,1 +1,1 @@",
					old_start: 1,
					old_lines: 1,
					new_start: 1,
					new_lines: 1,
					lines: [
						{
							origin: "Delete",
							content: "a-deleted-line-that-is-long",
							old_lineno: 1,
							new_lineno: null,
							spans: [],
							pairing: { kind: "unknown" },
						},
						{
							origin: "Add",
							content: "short",
							old_lineno: null,
							new_lineno: 1,
							spans: [],
							pairing: { kind: "unknown" },
						},
					],
				},
			],
		};

		const { vd } = mount({ layout: "split", fileDiffs: [asymmetric] });
		const split = vd as SplitVirtualizedDiff;

		// Each ceiling is that side's gutter and marker column plus its widest
		// content at 9px, plus the half's 28px chrome — the full width the pan
		// must reach.
		expect(split.maxLeftPx).toBe((2 + 3 + 27) * 9 + 28);
		expect(split.maxRightPx).toBe((2 + 3 + 5) * 9 + 28);
		expect(split.contentWidth).toBe(`calc(${(2 + 3 + 27) * 9 + 28}px + 50cqi)`);
	});
});
