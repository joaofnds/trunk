import { beforeEach, describe, expect, it } from "vitest";
import { mountVirtualizedDiff } from "../../__tests__/helpers/diff/mounted-virtualized-diff.js";
import {
	onceChosen,
	wideLetterW,
	wideSpans,
} from "../../__tests__/helpers/font-layout.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { measurementsOf } from "../../__tests__/helpers/measurements-of.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { VirtualizedDiff } from "./virtualized-diff.svelte.js";

// jsdom reports a zero box for every element, so nothing measures. Every case
// here gives the pane a real box; the shared 900px width makes the metrics
// probe's "i", "W" and "0" runs measure equal, which reports a 9px monospace
// character, the same numbers the view suites lean on.
beforeEach(() => stubLayout({ width: 900, height: 400 }));

const onLineEleven = new ThreadBuilder({ id: aThreadId("t1") })
	.onLines({ source: "FullFile", start_line: 11 })
	.build();

describe(VirtualizedDiff, () => {
	it("publishes code geometry before the live conversation reports a height", () => {
		const { vd: virtualized } = mountVirtualizedDiff({
			comments: [onLineEleven],
		});

		expect(virtualized.ready).toBe(true);
		expect(virtualized.heights).toContainEqual(
			expect.stringMatching(/^comment:/),
		);
		expect(virtualized.isReady()).toBe(false);
	});

	it("refuses to wrap on a proportional font", () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: wideLetterW(990),
		});

		const { vd: virtualized } = mountVirtualizedDiff({ wordWrap: true });

		expect(virtualized.pane.metrics?.monospace).toBe(false);
		expect(virtualized.wrapActive).toBe(false);
	});

	it("gives the two layouts different column budgets for the same pane", () => {
		const { vd: inline } = mountVirtualizedDiff({ layout: "inline" });
		const { vd: split } = mountVirtualizedDiff({ layout: "split" });

		expect(inline.availableColumns).toBe(87);
		expect(split.availableColumns).toBe(40);
	});

	it("wraps a file shown whole into the pane less its one number column", () => {
		const { vd: virtualized } = mountVirtualizedDiff({
			layout: "inline",
			numberColumns: 1,
		});

		expect(virtualized.availableColumns).toBe(91);
	});

	it("reports the marker width in ch from the model's marker columns", () => {
		const { vd: virtualized } = mountVirtualizedDiff({
			comments: [onLineEleven],
		});

		expect(virtualized.markerW).toBe("3ch");
	});

	it("reports the gutter width in ch from the model's gutter columns", () => {
		const { vd: virtualized } = mountVirtualizedDiff();

		expect(virtualized.gutterW).toBe("3ch");
	});

	describe("while the blame column shows", () => {
		it("wraps the code into the pane less the column", () => {
			const { vd: virtualized } = mountVirtualizedDiff({
				layout: "inline",
				blameColumn: true,
			});

			// The 87 columns the pane holds without it, less the column's 24.
			expect(virtualized.availableColumns).toBe(63);
		});

		it("widens every inline row by the column", () => {
			const { vd: virtualized } = mountVirtualizedDiff({ blameColumn: true });

			// The 242px the rows take without it, and 24 columns at 9px.
			expect(virtualized.contentWidth).toBe(`${242 + 24 * 9}px`);
		});

		it("takes the split column evenly from the two halves", () => {
			const { vd: virtualized } = mountVirtualizedDiff({
				layout: "split",
				blameColumn: true,
			});

			expect(virtualized.availableColumns).toBe(37);
		});

		it("pans each split half as far as the column narrows it", () => {
			const { vd: virtualized } = mountVirtualizedDiff({
				layout: "split",
				blameColumn: true,
			});

			expect(virtualized.contentWidth).toBe(`calc(${208 + 32}px + 50cqi)`);
		});

		it("reports the split column's width in pixels", () => {
			const { vd: virtualized } = mountVirtualizedDiff({
				layout: "split",
				blameColumn: true,
			});

			expect(virtualized.blameW).toBe("64px");
		});

		it("reports the column's width in pixels", () => {
			const { vd: virtualized } = mountVirtualizedDiff({ blameColumn: true });

			expect(virtualized.blameW).toBe(`${24 * 9}px`);
		});
	});

	it("builds every height from character arithmetic", () => {
		const { vd: virtualized } = mountVirtualizedDiff();

		expect(virtualized.heights).toEqual([18, 18, 18, 18, 18]);
	});

	it("measures what building the heights was about", async () => {
		const measurements = await measurementsOf(
			() => mountVirtualizedDiff().vd.heights,
		);

		expect(measurements.get("diff.rowHeights")).toEqual({
			rows: 5,
			wrap: "false",
		});
	});

	it("expresses the content width in pixels, never ch", () => {
		const { vd: inline } = mountVirtualizedDiff();
		expect(inline.contentWidth).toBe("242px");
		expect(inline.contentWidth).not.toContain("ch");

		const { vd: split } = mountVirtualizedDiff({ layout: "split" });
		expect(split.contentWidth).toMatch(/^calc\(\d+px \+ 50cqi\)$/);
	});

	it("measures the rows again when the monospace font changes", async () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: onceChosen("monospace", wideSpans(1800)),
		});
		const { vd: virtualized } = mountVirtualizedDiff();

		await drawPageIn({ monospace: "Wide" });

		expect(virtualized.contentWidth).toBe(`${(242 - 35) * 2 + 35}px`);
	});
});
