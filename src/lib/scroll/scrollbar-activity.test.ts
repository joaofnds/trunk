import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { FakePan } from "../../__tests__/helpers/scroll/fake-pan.js";
import {
	makePane,
	makeScroller,
	makeTwoWayPane,
	putInHiddenTab,
	scrollSidewaysTo,
} from "../../__tests__/helpers/scroll/scroll-panes.js";
import {
	movePointerTo,
	pointerEnter,
	pointerLeave,
	pressThumb,
	releasePointer,
	sidewaysThumbFor,
	thumbFor,
} from "../../__tests__/helpers/scroll/scrollbar-thumbs.js";
import { announcePan } from "./scroll-pan.js";
import { trackScrollActivity } from "./scrollbar-activity.js";
import { THUMB_CLASS } from "./scrollbar-thumb.js";

const WITHIN_LINGER_MS = 800;
const PAST_LINGER_MS = 2000;

let clock: FakeScheduler;
let stop: () => void;

beforeEach(() => {
	clock = new FakeScheduler();
	stop = trackScrollActivity(clock);
});

afterEach(() => {
	stop();
	document.body.replaceChildren();
});

describe(trackScrollActivity, () => {
	it("appends a themed thumb overlay while a scroller scrolls", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));

		const thumb = thumbFor(element);
		expect(thumb).not.toBeNull();
		expect(thumb?.style.height).toBe("40px");
	});

	it("names the thumb's axis, which the stylesheet sizes it by", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));

		expect(thumbFor(element)?.dataset.axis).toBe("vertical");
	});

	it("positions the thumb from the scroller's own viewport edge, as a body-level overlay", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));

		const thumb = thumbFor(element);
		expect(thumb?.parentElement).toBe(document.body);
		expect(thumb?.style.right).toBe(`${window.innerWidth - 210 + 3}px`);
	});

	it("removes the thumb once scrolling stops", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));
		clock.advanceBy(PAST_LINGER_MS);

		expect(thumbFor(element)).toBeNull();
	});

	it("keeps the thumb up while scrolling continues", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));
		clock.advanceBy(WITHIN_LINGER_MS);
		element.dispatchEvent(new Event("scroll"));
		clock.advanceBy(WITHIN_LINGER_MS);

		expect(thumbFor(element)).not.toBeNull();
	});

	it.each([
		{ name: "nothing to scroll", overflow: 0 },
		{ name: "a rounding artifact", overflow: 1 },
		{ name: "exactly the ignored maximum", overflow: 2 },
	])("ignores a scroller with $name", ({ overflow }) => {
		const element = makeScroller({
			scrollHeight: 200 + overflow,
			clientHeight: 200,
		});

		element.dispatchEvent(new Event("scroll"));

		expect(thumbFor(element)).toBeNull();
	});

	it("reveals a scroller one pixel past the ignored maximum", () => {
		const element = makeScroller({ scrollHeight: 203, clientHeight: 200 });

		element.dispatchEvent(new Event("scroll"));

		expect(thumbFor(element)).not.toBeNull();
	});

	it("stops responding once torn down", () => {
		const element = makeScroller();

		stop();
		element.dispatchEvent(new Event("scroll"));

		expect(thumbFor(element)).toBeNull();
	});

	it("reveals each scroller independently", () => {
		const scrolled = makeScroller({ right: 210 });
		const untouched = makeScroller({ right: 500 });

		scrolled.dispatchEvent(new Event("scroll"));

		expect(thumbFor(scrolled)).not.toBeNull();
		expect(thumbFor(untouched)).toBeNull();
	});

	it("scrolls the pane in proportion to how far the thumb is dragged", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));

		pressThumb(thumbFor(element), 100);
		movePointerTo(180);

		expect(element.scrollTop).toBe(400);
	});

	it("stops following the pointer once the thumb is released", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));

		pressThumb(thumbFor(element), 100);
		movePointerTo(180);
		releasePointer();
		movePointerTo(500);

		expect(element.scrollTop).toBe(400);
	});

	it("holds the thumb up for the whole drag, however long the user pauses", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));

		pressThumb(thumbFor(element), 100);
		clock.advanceBy(PAST_LINGER_MS);

		expect(thumbFor(element)).not.toBeNull();
	});

	it("lets the thumb fade again once the drag ends", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));

		pressThumb(thumbFor(element), 100);
		releasePointer();
		clock.advanceBy(PAST_LINGER_MS);

		expect(thumbFor(element)).toBeNull();
	});

	it("holds the thumb up while the pointer rests on the thumb itself", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));
		const thumb = thumbFor(element);

		pointerEnter(thumb as HTMLElement);
		clock.advanceBy(PAST_LINGER_MS);

		expect(thumbFor(element)).not.toBeNull();
	});

	it("lets the thumb fade once the pointer leaves it for something else", () => {
		const element = makeScroller();
		element.dispatchEvent(new Event("scroll"));
		const thumb = thumbFor(element);

		pointerEnter(thumb as HTMLElement);
		pointerLeave(thumb as HTMLElement);
		clock.advanceBy(PAST_LINGER_MS);

		expect(thumbFor(element)).toBeNull();
	});

	it("clears a pending hide timer and its thumb on teardown", () => {
		const element = makeScroller();

		element.dispatchEvent(new Event("scroll"));
		stop();

		expect(document.body.querySelector(`.${THUMB_CLASS}`)).toBeNull();
	});

	describe("when a pane scrolls sideways", () => {
		it("lays a thumb along the pane's bottom edge, sized to the share it shows", () => {
			const element = makePane();

			scrollSidewaysTo(element, 400);

			expect(sidewaysThumbFor(element)?.style.width).toBe("40px");
		});

		it("names the thumb's axis, which the stylesheet sizes it by", () => {
			const element = makePane();

			scrollSidewaysTo(element, 400);

			expect(sidewaysThumbFor(element)?.dataset.axis).toBe("horizontal");
		});

		it("places the thumb as far along the edge as the pane has scrolled", () => {
			const element = makePane();

			scrollSidewaysTo(element, 400);

			expect(sidewaysThumbFor(element)?.style.left).toBe("90px");
		});

		it.each([
			{ name: "nothing to scroll", overflow: 0 },
			{ name: "a rounding artifact", overflow: 1 },
			{ name: "exactly the ignored maximum", overflow: 2 },
		])("ignores a sideways range of $name", ({ overflow }) => {
			const element = makePane({
				scrollWidth: 200 + overflow,
				clientWidth: 200,
			});

			scrollSidewaysTo(element, 1);

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		it("reveals a sideways range one pixel past the ignored maximum", () => {
			const element = makePane({ scrollWidth: 203, clientWidth: 200 });

			scrollSidewaysTo(element, 3);

			expect(sidewaysThumbFor(element)).not.toBeNull();
		});

		it("gives no thumb to a pane the user cannot scroll sideways", () => {
			const element = makePane({ overflowX: "hidden" });

			scrollSidewaysTo(element, 400);

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		it("gives no thumb to a pane that asks for none", () => {
			const element = makePane();
			element.dataset.scrollThumb = "none";

			scrollSidewaysTo(element, 400);

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		it("gives no sideways thumb while only the vertical position moves", () => {
			const element = makePane({ scrollHeight: 1000, clientHeight: 200 });

			element.dispatchEvent(new Event("scroll"));

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		it("removes the thumb once scrolling stops", () => {
			const element = makePane();

			scrollSidewaysTo(element, 400);
			clock.advanceBy(PAST_LINGER_MS);

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		describe("on a pane that also scrolls up and down", () => {
			it("shows a thumb of its own for each axis", () => {
				const element = makeTwoWayPane();

				element.dispatchEvent(new Event("scroll"));
				scrollSidewaysTo(element, 400);

				expect({
					vertical: thumbFor(element)?.dataset.axis,
					horizontal: sidewaysThumbFor(element)?.dataset.axis,
				}).toEqual({ vertical: "vertical", horizontal: "horizontal" });
			});

			it("removes both thumbs once scrolling stops", () => {
				const element = makeTwoWayPane();

				element.dispatchEvent(new Event("scroll"));
				scrollSidewaysTo(element, 400);
				clock.advanceBy(PAST_LINGER_MS);

				expect({
					vertical: thumbFor(element),
					horizontal: sidewaysThumbFor(element),
				}).toEqual({ vertical: null, horizontal: null });
			});
		});

		it("scrolls the pane sideways in proportion to how far the thumb is dragged", () => {
			const element = makePane();
			scrollSidewaysTo(element, 100);

			sidewaysThumbFor(element)?.dispatchEvent(
				new MouseEvent("pointerdown", { bubbles: true, clientX: 100 }),
			);
			window.dispatchEvent(
				new MouseEvent("pointermove", { bubbles: true, clientX: 180 }),
			);

			expect(element.scrollLeft).toBe(500);
		});
	});

	describe("when a component pans", () => {
		it("lays a thumb over the pan's band along the pane's bottom edge, sized to the share the band shows", () => {
			const element = makePane();

			announcePan(element, new FakePan());

			expect(sidewaysThumbFor(element)?.style.width).toBe("25px");
		});

		it("places the thumb as far along the band as the pan has gone", () => {
			const element = makePane();
			const pan = new FakePan();
			pan.scrollTo(150);

			announcePan(element, pan);

			expect(sidewaysThumbFor(element)?.style.left).toBe("87.5px");
		});

		it("moves the pan in proportion to how far the thumb is dragged", () => {
			const element = makePane();
			const pan = new FakePan();
			announcePan(element, pan);

			sidewaysThumbFor(element)?.dispatchEvent(
				new MouseEvent("pointerdown", { bubbles: true, clientX: 60 }),
			);
			window.dispatchEvent(
				new MouseEvent("pointermove", { bubbles: true, clientX: 85 }),
			);

			expect(pan.offset).toBe(100);
		});

		it("removes the thumb once the pan stops", () => {
			const element = makePane();

			announcePan(element, new FakePan());
			clock.advanceBy(PAST_LINGER_MS);

			expect(sidewaysThumbFor(element)).toBeNull();
		});

		it("keeps one thumb for a pan that goes on moving", () => {
			const element = makePane();
			const pan = new FakePan();

			announcePan(element, pan);
			announcePan(element, pan);

			expect(document.body.querySelectorAll(`.${THUMB_CLASS}`)).toHaveLength(1);
		});

		it("carries the thumb along with its band when the pane scrolls", () => {
			const element = makePane({ overflowX: "hidden" });
			announcePan(element, new FakePan());

			scrollSidewaysTo(element, 40);

			expect(sidewaysThumbFor(element)?.style.left).toBe("10px");
		});

		it("cuts the thumb off at the pane's edge, where the pane cuts off the band", () => {
			const element = makePane({ overflowX: "hidden" });
			announcePan(element, new FakePan());

			scrollSidewaysTo(element, 45);

			const thumb = sidewaysThumbFor(element);
			expect({ left: thumb?.style.left, width: thumb?.style.width }).toEqual({
				left: "10px",
				width: "20px",
			});
		});

		it("draws nothing of the thumb once its band has left the pane", () => {
			const element = makePane({ overflowX: "hidden" });
			announcePan(element, new FakePan());

			scrollSidewaysTo(element, 100);

			expect(sidewaysThumbFor(element)?.style.width).toBe("0px");
		});
	});

	describe("when the pane sits in a hidden tab", () => {
		it("shows no thumb while it scrolls", () => {
			const element = makeScroller();
			putInHiddenTab(element);

			element.dispatchEvent(new Event("scroll"));

			expect(thumbFor(element)).toBeNull();
		});

		it("shows no thumb while a component pans it", () => {
			const element = makePane();
			putInHiddenTab(element);

			announcePan(element, new FakePan());

			expect(sidewaysThumbFor(element)).toBeNull();
		});
	});
});
