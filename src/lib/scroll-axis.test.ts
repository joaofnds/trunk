import { describe, expect, it } from "vitest";
import { dragScrollPosition, thumbGeometry } from "./scroll-axis.js";

describe(thumbGeometry, () => {
	const pane = {
		trackStart: 0,
		trackLength: 200,
		offset: 0,
		scrollLength: 1000,
		clientLength: 200,
	};

	it("sizes the thumb proportionally to how much of the content is visible", () => {
		expect(thumbGeometry(pane).length).toBe(40);
	});

	it("floors the thumb length so a tiny fraction stays grabbable", () => {
		expect(thumbGeometry({ ...pane, scrollLength: 100000 }).length).toBe(24);
	});

	it("places the thumb at the track's start when scrolled to the start", () => {
		expect(thumbGeometry({ ...pane, trackStart: 10 }).start).toBe(10);
	});

	it("places the thumb at the track's end when scrolled to the end", () => {
		const { start, length } = thumbGeometry({
			...pane,
			trackStart: 10,
			offset: 800,
		});

		expect(start + length).toBe(210);
	});

	it("interpolates position between the two ends", () => {
		const { start } = thumbGeometry({ ...pane, offset: 400 });

		expect(start).toBeCloseTo(80, 5);
	});
});

describe(dragScrollPosition, () => {
	const pane = {
		startOffset: 0,
		trackLength: 200,
		thumbLength: 40,
		scrollLength: 1000,
		clientLength: 200,
	};

	it("moves the content by the share of the track the thumb travelled", () => {
		expect(dragScrollPosition({ ...pane, pointerTravel: 80 })).toBe(400);
	});

	it("follows the pointer back", () => {
		expect(
			dragScrollPosition({ ...pane, startOffset: 400, pointerTravel: -80 }),
		).toBe(0);
	});

	it("stops at the start however far past it the pointer goes", () => {
		expect(dragScrollPosition({ ...pane, pointerTravel: -500 })).toBe(0);
	});

	it("stops at the end however far past it the pointer goes", () => {
		expect(dragScrollPosition({ ...pane, pointerTravel: 500 })).toBe(800);
	});

	it("holds position when the thumb fills the track and has nowhere to travel", () => {
		expect(
			dragScrollPosition({
				...pane,
				startOffset: 120,
				thumbLength: 200,
				pointerTravel: 50,
			}),
		).toBe(120);
	});
});
