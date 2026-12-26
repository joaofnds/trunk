import { describe, expect, it } from "vitest";
import { uniformOffsets } from "../__tests__/helpers/uniform-offsets.js";
import { buildOffsets, mountedRuns, windowFor } from "./virtual-window.js";

describe(buildOffsets, () => {
	it("starts at zero so the first row's top is the content top", () => {
		expect(buildOffsets([10, 20, 30])[0]).toBe(0);
	});

	it("gives each row the sum of every row above it", () => {
		expect(Array.from(buildOffsets([10, 20, 30]))).toEqual([0, 10, 30, 60]);
	});

	it("ends at the total height of every row", () => {
		const offsets = buildOffsets([10, 20, 30]);

		expect(offsets[offsets.length - 1]).toBe(60);
	});

	it("holds one entry for an empty list", () => {
		expect(Array.from(buildOffsets([]))).toEqual([0]);
	});
});

describe(windowFor, () => {
	it("covers the viewport from the top of an unscrolled list", () => {
		const view = windowFor(uniformOffsets(1000, 20), {
			scrollTop: 0,
			viewportHeight: 100,
			overscanPx: 0,
		});

		expect(view.start).toBe(0);
		expect(view.end).toBe(5);
	});

	it("keeps covering the viewport when rows are far taller than the overscan", () => {
		const tall = buildOffsets(new Array(1000).fill(500));

		const view = windowFor(tall, {
			scrollTop: 0,
			viewportHeight: 2000,
			overscanPx: 0,
		});

		expect(view.end - view.start).toBe(4);
	});

	it("reports the total height of every row, not only the rendered ones", () => {
		expect(
			windowFor(uniformOffsets(1000, 20), {
				scrollTop: 0,
				viewportHeight: 100,
				overscanPx: 0,
			}).totalHeight,
		).toBe(20_000);
	});

	it("positions the rendered block at the top of its first row", () => {
		expect(
			windowFor(uniformOffsets(1000, 20), {
				scrollTop: 500,
				viewportHeight: 100,
				overscanPx: 0,
			}).offsetTop,
		).toBe(500);
	});

	it("starts at the row the scroll position lands inside, not the one after", () => {
		expect(
			windowFor(uniformOffsets(1000, 20), {
				scrollTop: 510,
				viewportHeight: 100,
				overscanPx: 0,
			}).start,
		).toBe(25);
	});

	it("extends the block by a pixel runway on both sides", () => {
		const view = windowFor(uniformOffsets(1000, 20), {
			scrollTop: 500,
			viewportHeight: 100,
			overscanPx: 60,
		});

		expect(view.start).toBe(22);
		expect(view.end).toBe(33);
	});

	it("measures the runway in pixels, so tall rows do not shrink it", () => {
		const mixed = buildOffsets([
			...new Array(10).fill(200),
			...new Array(10).fill(20),
		]);

		const view = windowFor(mixed, {
			scrollTop: 1000,
			viewportHeight: 100,
			overscanPx: 400,
		});

		expect(view.start).toBe(3);
	});

	it("never starts before the first row", () => {
		expect(
			windowFor(uniformOffsets(1000, 20), {
				scrollTop: 0,
				viewportHeight: 100,
				overscanPx: 200,
			}).start,
		).toBe(0);
	});

	it("never ends past the last row", () => {
		expect(
			windowFor(uniformOffsets(10, 20), {
				scrollTop: 0,
				viewportHeight: 1000,
				overscanPx: 200,
			}).end,
		).toBe(10);
	});

	it("renders nothing for an empty list", () => {
		const view = windowFor(buildOffsets([]), {
			scrollTop: 0,
			viewportHeight: 100,
			overscanPx: 80,
		});

		expect(view.end - view.start).toBe(0);
		expect(view.totalHeight).toBe(0);
	});

	describe("when rows have different heights", () => {
		const varied = buildOffsets([10, 100, 20, 500, 10]);

		it("finds the row containing the scroll position rather than dividing by an average", () => {
			expect(
				windowFor(varied, { scrollTop: 120, viewportHeight: 5, overscanPx: 0 })
					.start,
			).toBe(2);
		});

		it("counts short rows individually instead of assuming an average height", () => {
			const shortThenTall = buildOffsets([10, 10, 10, 10, 10, 500]);

			expect(
				windowFor(shortThenTall, {
					scrollTop: 0,
					viewportHeight: 50,
					overscanPx: 0,
				}).end,
			).toBe(5);
		});

		it("renders a single row when one row taller than the viewport covers it", () => {
			const view = windowFor(varied, {
				scrollTop: 200,
				viewportHeight: 100,
				overscanPx: 0,
			});

			expect(view.start).toBe(3);
			expect(view.end).toBe(4);
		});

		it("positions the block by real offsets, so the first row meets the scroll position", () => {
			expect(
				windowFor(varied, { scrollTop: 130, viewportHeight: 20, overscanPx: 0 })
					.offsetTop,
			).toBe(130);
		});
	});

	describe("at the boundaries", () => {
		it("clamps a negative scroll position to the first row", () => {
			expect(
				windowFor(uniformOffsets(100, 20), {
					scrollTop: -50,
					viewportHeight: 100,
					overscanPx: 0,
				}).start,
			).toBe(0);
		});

		it("stays on the last row when scrolled past the end", () => {
			const view = windowFor(uniformOffsets(100, 20), {
				scrollTop: 99_999,
				viewportHeight: 100,
				overscanPx: 0,
			});

			expect(view.end).toBe(100);
			expect(view.start).toBe(99);
		});

		it("renders the first row when the viewport has no height yet", () => {
			expect(
				windowFor(uniformOffsets(100, 20), {
					scrollTop: 0,
					viewportHeight: 0,
					overscanPx: 0,
				}).end,
			).toBe(1);
		});
	});
});

describe(mountedRuns, () => {
	const shown = { start: 40, end: 60 };

	it("mounts the window alone when no row is held", () => {
		expect(mountedRuns(shown, [], 0, 100)).toEqual([{ start: 40, end: 60 }]);
	});

	it.each([
		{ held: 5, runs: [{ start: 5, end: 6 }, shown] },
		{ held: 80, runs: [shown, { start: 80, end: 81 }] },
	])(
		"mounts held row $held as a run of its own, in order",
		({ held, runs }) => {
			expect(mountedRuns(shown, [held], 0, 100)).toEqual(runs);
		},
	);

	it("mounts rows held above and below the window around it", () => {
		expect(mountedRuns(shown, [80, 5], 0, 100)).toEqual([
			{ start: 5, end: 6 },
			shown,
			{ start: 80, end: 81 },
		]);
	});

	it.each([
		{ held: 45, run: { start: 40, end: 60 } },
		{ held: 39, run: { start: 39, end: 60 } },
		{ held: 60, run: { start: 40, end: 61 } },
	])(
		"joins held row $held to the window it lies in or touches",
		({ held, run }) => {
			expect(mountedRuns(shown, [held], 0, 100)).toEqual([run]);
		},
	);

	it("mounts only the rows between from and to", () => {
		expect(mountedRuns(shown, [5, 80], 0, 50)).toEqual([
			{ start: 5, end: 6 },
			{ start: 40, end: 50 },
		]);
	});

	it("mounts nothing for a span the window and held rows miss", () => {
		expect(mountedRuns(shown, [], 70, 90)).toEqual([]);
	});
});
