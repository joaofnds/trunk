import { render } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	restoreVirtualListLayout,
	stubVirtualListLayout,
} from "../__tests__/helpers/virtual-list-layout.js";
import VirtualList from "./VirtualList.svelte";

const VIEWPORT = 200;
const ROW = 20;
const ROWS = 100;
const END = ROWS * ROW - VIEWPORT;

beforeEach(() => {
	stubVirtualListLayout({ viewportHeight: VIEWPORT, rowHeight: ROW });
});

afterEach(() => {
	restoreVirtualListLayout();
});

function rows(count: number): string[] {
	return Array.from({ length: count }, (_, i) => `item-${i}`);
}

function listOf(count: number) {
	return {
		items: rows(count),
		rowHeight: ROW,
		renderItem: createRawSnippet<[unknown, number]>((item) => ({
			render: () => `<span>${item()}</span>`,
		})),
		overlay: createRawSnippet<[number, number, number]>(() => ({
			render: () => `<svg data-testid="overlay"></svg>`,
		})),
		minContentWidth: 0,
		hasMore: false,
		onLoadMore: () => Promise.resolve(),
		onrangechange: () => {},
	};
}

function part(container: Element, name: string): HTMLElement {
	const element = container.querySelector<HTMLElement>(`.virtual-list-${name}`);
	if (!element) throw new Error(`the list has no ${name}`);

	return element;
}

async function scrollTo(container: Element, top: number): Promise<void> {
	const viewport = part(container, "viewport");
	viewport.scrollTop = top;
	viewport.dispatchEvent(new Event("scroll"));
	await tick();
}

function mountedRows(container: Element): { first: number; last: number } {
	const indexes = Array.from(
		container.querySelectorAll<HTMLElement>("[data-original-index]"),
	).map((row) => Number(row.dataset.originalIndex));

	return { first: indexes[0], last: indexes[indexes.length - 1] };
}

describe("VirtualList", () => {
	it("mounts the rows in the viewport and twenty past either edge", async () => {
		const { container } = render(VirtualList, { props: listOf(ROWS) });

		await scrollTo(container, 40 * ROW);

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

		await scrollTo(container, 40 * ROW);
		await scrollTo(container, 40 * ROW + 1);
		await scrollTo(container, 40 * ROW + 2);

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

		expect(part(container, "content").style.height).toBe(`${ROWS * ROW}px`);
	});

	it("lays the content out no narrower than it is told", () => {
		const { container } = render(VirtualList, {
			props: { ...listOf(ROWS), minContentWidth: 600 },
		});

		expect(part(container, "content").style.minWidth).toBe("600px");
	});
});

describe("VirtualList loading more rows", () => {
	/** Pages that arrive when the test says so. */
	class Pages {
		asked = 0;
		#arrive: () => void = () => {};

		readonly load = (): Promise<void> => {
			this.asked += 1;
			return new Promise((resolve) => {
				this.#arrive = resolve;
			});
		};

		async arrive(): Promise<void> {
			this.#arrive();
			await tick();
		}
	}

	it("asks once for a page however long it takes", async () => {
		const pages = new Pages();
		const { container } = render(VirtualList, {
			props: { ...listOf(ROWS), hasMore: true, onLoadMore: pages.load },
		});

		await scrollTo(container, END - ROW);
		await scrollTo(container, END);

		expect(pages.asked).toBe(1);
	});

	it("asks for nothing while the mounted rows are far from the end", async () => {
		const pages = new Pages();
		render(VirtualList, {
			props: { ...listOf(ROWS), hasMore: true, onLoadMore: pages.load },
		});
		await tick();

		expect(pages.asked).toBe(0);
	});

	it("asks again once a page that still ends in sight has arrived", async () => {
		const pages = new Pages();
		const { rerender } = render(VirtualList, {
			props: { ...listOf(10), hasMore: true, onLoadMore: pages.load },
		});
		await tick();

		await pages.arrive();
		await rerender({ items: rows(20) });

		expect(pages.asked).toBe(2);
	});

	it("asks for nothing once every row is loaded", async () => {
		const pages = new Pages();
		const { container } = render(VirtualList, {
			props: { ...listOf(ROWS), hasMore: false, onLoadMore: pages.load },
		});

		await scrollTo(container, END);

		expect(pages.asked).toBe(0);
	});
});

describe("VirtualList revealing a row", () => {
	const scrolls: (number | undefined)[] = [];
	const { scrollTo: original } = Element.prototype;

	beforeEach(() => {
		scrolls.length = 0;
		Element.prototype.scrollTo = (options?: ScrollToOptions | number) => {
			if (typeof options === "object") scrolls.push(options.top);
		};
	});

	afterEach(() => {
		Element.prototype.scrollTo = original;
	});

	it.each([
		{ place: "above", index: 10, top: 10 * ROW },
		{ place: "below", index: 70, top: 71 * ROW - VIEWPORT },
	])(
		"scrolls a row $place the viewport to the nearest edge",
		async ({ index, top }) => {
			const { container, component } = render(VirtualList, {
				props: listOf(ROWS),
			});
			await scrollTo(container, 40 * ROW);

			component.reveal(index);

			expect(scrolls).toEqual([top]);
		},
	);
});

// Native scrolling moves the viewport before the list re-renders, so rows laid
// out in the tall document can leave the view between two renders and WebKit
// paints nothing there. The rows paint inside a surface that stays at the
// viewport instead, offset by the position the list last read.
describe("VirtualList scrolled by the native scroller", () => {
	async function mountScrolledTo(scrollTop: number, count = ROWS) {
		const { container } = render(VirtualList, { props: listOf(count) });
		await tick();
		await scrollTo(container, scrollTop);

		return container;
	}

	function px(element: Element | null): number {
		return Number.parseFloat((element as HTMLElement | null)?.style.top ?? "");
	}

	/** Where the first mounted row paints, measured from the surface's top. */
	function firstRowPaintsAt(container: Element): { index: number; y: number } {
		const y = px(part(container, "document")) + px(part(container, "items"));

		return { index: mountedRows(container).first, y };
	}

	it("keeps the full scroll extent around a surface the viewport's height", async () => {
		const container = await mountScrolledTo(0);

		const content = container.querySelector<HTMLElement>(
			".virtual-list-content",
		);
		const surface = content?.querySelector<HTMLElement>(
			".virtual-list-surface",
		);

		expect({
			extent: content?.style.height,
			surface: surface?.style.height,
		}).toEqual({ extent: `${ROWS * ROW}px`, surface: `${VIEWPORT}px` });
		expect(surface).toHaveClass("sticky", "overflow-clip");
		expect(surface).toContainElement(
			container.querySelector(".virtual-list-items"),
		);
	});

	it("paints each mounted row where the scroll position it last read puts it", async () => {
		const container = await mountScrolledTo(600);

		const { index, y } = firstRowPaintsAt(container);

		expect(y).toBe(index * ROW - 600);
	});

	it("paints the overlay inside the surface with the rows", async () => {
		const container = await mountScrolledTo(600);

		const surface = container.querySelector(".virtual-list-surface");

		expect(surface).toContainElement(
			container.querySelector("[data-testid=overlay]"),
		);
	});

	// CommitGraph pads its viewport, and rows scroll through that padding.
	describe("when the viewport is padded", () => {
		const PADDING = 8;
		let style: HTMLStyleElement;

		beforeEach(() => {
			style = document.createElement("style");
			style.textContent = `.virtual-list-viewport { padding-top: ${PADDING}px; padding-bottom: ${PADDING}px; }`;
			document.head.append(style);
		});

		afterEach(() => {
			style.remove();
		});

		it("stretches the surface over the padding the rows scroll through", async () => {
			const container = await mountScrolledTo(600);

			const surface = container.querySelector<HTMLElement>(
				".virtual-list-surface",
			);

			expect({
				top: surface?.style.top,
				height: surface?.style.height,
			}).toEqual({ top: `${-PADDING}px`, height: `${VIEWPORT}px` });
		});

		it("paints each mounted row where it sat below the padding", async () => {
			const container = await mountScrolledTo(600);

			const { index, y } = firstRowPaintsAt(container);

			expect(y).toBe(PADDING + index * ROW - 600);
		});

		it("keeps a list that fits no taller than its content", async () => {
			const container = await mountScrolledTo(0, 5);

			const content = container.querySelector<HTMLElement>(
				".virtual-list-content",
			);
			const surface = content?.querySelector<HTMLElement>(
				".virtual-list-surface",
			);

			expect(surface?.style.height).toBe(content?.style.height);
		});
	});

	describe("when the viewport overscrolls", () => {
		it.each([
			{ edge: "start", scrollTop: -90, shift: 0 },
			{ edge: "end", scrollTop: END + 90, shift: -END },
		])(
			"leaves the native bounce at the $edge out of the rows",
			async ({ scrollTop, shift }) => {
				const container = await mountScrolledTo(scrollTop);

				expect(px(container.querySelector(".virtual-list-document"))).toBe(
					shift,
				);
			},
		);
	});
});
