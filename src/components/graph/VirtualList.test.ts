import { render } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { HeldListPages } from "../../__tests__/helpers/graph/held-list-pages.js";
import {
	firstRowPaintsAt,
	listOf,
	listPart,
	mountedRows,
	mountListScrolledTo,
	numberedItems,
	px,
	ROW,
	ROWS,
	scrollListTo,
} from "../../__tests__/helpers/graph/mounted-list.js";
import { LIST_VIEWPORT } from "../../__tests__/helpers/list-parts.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import VirtualList from "./VirtualList.svelte";

const VIEWPORT = 200;
const END = ROWS * ROW - VIEWPORT;

beforeEach(() => {
	stubVirtualListLayout({ viewportHeight: VIEWPORT, rowHeight: ROW });
});

describe(VirtualList, () => {
	it("mounts the rows in the viewport and twenty past either edge", async () => {
		const { container } = render(VirtualList, { props: listOf(ROWS) });

		await scrollListTo(container, 40 * ROW);

		expect(mountedRows(container)).toEqual({ first: 20, last: 69 });
	});

	it("reports the rows it mounts as they change", async () => {
		const ranges: [number, number][] = [];
		const { container } = render(VirtualList, {
			props: {
				...listOf(ROWS),
				onrangechange: (start, end) => ranges.push([start, end]),
			},
		});
		await tick();

		await scrollListTo(container, 40 * ROW);
		await scrollListTo(container, 40 * ROW + 1);
		await scrollListTo(container, 40 * ROW + 2);

		expect(ranges).toEqual([
			[0, 30],
			[20, 70],
			[20, 71],
		]);
	});

	it("mounts no row of an empty list", () => {
		const { container } = render(VirtualList, { props: listOf(0) });

		expect(container.querySelector("[data-original-index]")).toBeNull();
	});

	it("takes its height from the rows as they measure, not as they are styled", async () => {
		const { container } = render(VirtualList, {
			props: { ...listOf(ROWS), rowHeight: ROW + 5 },
		});
		await tick();
		await tick();

		expect(listPart(container, "content").style.height).toBe(`${ROWS * ROW}px`);
	});

	it("lays the content out no narrower than it is told", () => {
		const { container } = render(VirtualList, {
			props: { ...listOf(ROWS), minContentWidth: 600 },
		});

		expect(listPart(container, "content").style.minWidth).toBe("600px");
	});

	describe("loading more rows", () => {
		it("asks once for a page however long it takes", async () => {
			const pages = new HeldListPages();
			const { container } = render(VirtualList, {
				props: { ...listOf(ROWS), hasMore: true, onloadmore: pages.load },
			});

			await scrollListTo(container, END - ROW);
			await scrollListTo(container, END);

			expect(pages.asked).toBe(1);
		});

		it("asks for nothing while the mounted rows are far from the end", async () => {
			const pages = new HeldListPages();
			render(VirtualList, {
				props: { ...listOf(ROWS), hasMore: true, onloadmore: pages.load },
			});
			await tick();

			expect(pages.asked).toBe(0);
		});

		it("asks again once a page that still ends in sight has arrived", async () => {
			const pages = new HeldListPages();
			const { rerender } = render(VirtualList, {
				props: { ...listOf(10), hasMore: true, onloadmore: pages.load },
			});
			await tick();

			await pages.arrive();
			await rerender({ items: numberedItems(20) });

			expect(pages.asked).toBe(2);
		});

		it("asks for nothing once every row is loaded", async () => {
			const pages = new HeldListPages();
			const { container } = render(VirtualList, {
				props: { ...listOf(ROWS), hasMore: false, onloadmore: pages.load },
			});

			await scrollListTo(container, END);

			expect(pages.asked).toBe(0);
		});
	});

	describe("revealing a row", () => {
		it.each([
			{ place: "above", index: 10, top: 10 * ROW },
			{ place: "below", index: 70, top: 71 * ROW - VIEWPORT },
		])(
			"scrolls a row $place the viewport to the nearest edge",
			async ({ index, top }) => {
				const { container, component } = render(VirtualList, {
					props: listOf(ROWS),
				});
				await scrollListTo(container, 40 * ROW);
				const scrolls = recordScrolls();

				component.reveal(index);

				expect(scrolls.map((scroll) => scroll.top)).toEqual([top]);
			},
		);
	});

	// Native scrolling moves the viewport before the list re-renders, so rows laid
	// out in the tall document can leave the view between two renders and WebKit
	// paints nothing there. The rows paint inside a surface that stays at the
	// viewport instead, offset by the position the list last read.
	describe("scrolled by the native scroller", () => {
		it("keeps the full scroll extent around a surface the viewport's height", async () => {
			const container = await mountListScrolledTo(0);

			const content = listPart(container, "content");
			const surface = listPart(container, "surface");

			expect({
				extent: content.style.height,
				surface: surface.style.height,
			}).toEqual({ extent: `${ROWS * ROW}px`, surface: `${VIEWPORT}px` });
			expect(surface).toHaveClass("sticky", "overflow-clip");
			expect(surface).toContainElement(listPart(container, "rows"));
		});

		it("paints each mounted row where the scroll position it last read puts it", async () => {
			const container = await mountListScrolledTo(600);

			const { index, y } = firstRowPaintsAt(container);

			expect(y).toBe(index * ROW - 600);
		});

		it("paints the overlay inside the surface with the rows", async () => {
			const container = await mountListScrolledTo(600);

			const surface = listPart(container, "surface");

			expect(surface).toContainElement(
				container.querySelector("[data-testid=overlay]"),
			);
		});

		describe("when the viewport is padded", () => {
			const PADDING = 8;
			let style: HTMLStyleElement;

			beforeEach(() => {
				style = document.createElement("style");
				style.textContent = `${LIST_VIEWPORT} { padding-top: ${PADDING}px; padding-bottom: ${PADDING}px; }`;
				document.head.append(style);
			});

			afterEach(() => {
				style.remove();
			});

			it("stretches the surface over the padding the rows scroll through", async () => {
				const container = await mountListScrolledTo(600);

				const surface = listPart(container, "surface");

				expect({
					top: surface.style.top,
					height: surface.style.height,
				}).toEqual({ top: `${-PADDING}px`, height: `${VIEWPORT}px` });
			});

			it("paints each mounted row where it sat below the padding", async () => {
				const container = await mountListScrolledTo(600);

				const { index, y } = firstRowPaintsAt(container);

				expect(y).toBe(PADDING + index * ROW - 600);
			});

			it("keeps a list that fits no taller than its content", async () => {
				const container = await mountListScrolledTo(0, 5);

				const content = listPart(container, "content");
				const surface = listPart(container, "surface");

				expect(surface.style.height).toBe(content.style.height);
			});
		});

		describe("when the viewport overscrolls", () => {
			it.each([
				{ edge: "start", scrollTop: -90, shift: 0 },
				{ edge: "end", scrollTop: END + 90, shift: -END },
			])(
				"leaves the native bounce at the $edge out of the rows",
				async ({ scrollTop, shift }) => {
					const container = await mountListScrolledTo(scrollTop);

					expect(px(listPart(container, "document"))).toBe(shift);
				},
			);
		});
	});
});
