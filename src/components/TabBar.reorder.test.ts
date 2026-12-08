import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import Sortable, { type SortableEvent } from "sortablejs";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { TabGroup, TabStrip } from "../lib/tab-groups.js";
import type { TabInfo } from "../lib/tab-types.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import TabBar from "./TabBar.svelte";
import "../__tests__/helpers/tauri-mock";

const first: TabInfo = {
	id: "first",
	repoPath: null,
	repoName: "first",
	dirty: false,
};
const second: TabInfo = { ...first, id: "second", repoName: "second" };

function props(tabs: TabInfo[], onarrange = (_strip: TabStrip<TabInfo>) => {}) {
	return {
		tabs,
		activeTabId: first.id,
		onactivate: (_id: string) => {},
		onclose: (_id: string, _force: boolean) => {},
		onnew: () => {},
		oncontextmenu: (_id: string, _event: MouseEvent) => {},
		onauxclose: (_id: string) => {},
		groups: [],
		closed: [],
		onarrange,
		machines: [],
		onungroup: () => {},
		onfold: (_id: string) => {},
		onclosegroup: (_id: string) => {},
		onreopen: (_id: string) => {},
		onclosedmenu: (_id: string, _event: MouseEvent) => {},
	};
}

function tabList(): HTMLElement {
	return screen.getByRole("tablist", { name: "Repository tabs" });
}

async function dragInstance(list: HTMLElement): Promise<Sortable> {
	return waitFor(() => {
		const instance = Sortable.get(list);
		if (!instance) throw new Error("tab dragging is not enabled");
		return instance;
	});
}

function slotOf(name: string): HTMLElement {
	const slot = screen
		.getByRole("tab", { name })
		.closest<HTMLElement>(".strip-slot");
	if (!slot) throw new Error(`no place in the strip holds the tab ${name}`);

	return slot;
}

function chipSlot(name: string): HTMLElement {
	const slot = screen
		.getByRole("button", { name: new RegExp(`^${name},`) })
		.closest<HTMLElement>(".strip-slot");
	if (!slot) throw new Error(`no place in the strip holds the chip ${name}`);

	return slot;
}

/** What each place in the strip holds, by its tab's or its group's id. */
function slotOrder(): (string | undefined)[] {
	return [...tabList().querySelectorAll<HTMLElement>(".strip-slot")].map(
		(slot) => slot.dataset.id,
	);
}

/** Replays SortableJS's events around moving a slot. Its indexes count every
 *  place, the chips included. */
function beginDrag(instance: Sortable, item: HTMLElement) {
	const list = tabList();
	const places = () => [...list.children];
	const oldIndex = places().indexOf(item);
	const dragEvent = (
		type: "choose" | "end",
		newIndex?: number,
	): SortableEvent =>
		Object.assign(
			Object.defineProperty(new Event(type), "target", {
				value: list,
				writable: true,
			}),
			{
				target: list,
				from: list,
				to: list,
				item,
				clone: item,
				items: [],
				oldIndex,
				newIndex,
				oldDraggableIndex: oldIndex,
				newDraggableIndex: newIndex,
				pullMode: undefined,
				oldIndicies: [],
				newIndicies: [],
				swapItem: null,
			},
		);

	instance.option("onChoose")?.(dragEvent("choose"));
	return (before?: HTMLElement | null) => {
		if (before !== undefined) list.insertBefore(item, before);
		instance.option("onEnd")?.(dragEvent("end", places().indexOf(item)));
	};
}

function drop(
	instance: Sortable,
	item: HTMLElement,
	before: HTMLElement | null,
) {
	beginDrag(instance, item)(before);
}

beforeEach(() => {
	Element.prototype.scrollIntoView = vi.fn();
	_resetToasts();
	vi.restoreAllMocks();
});

function holdDragModule() {
	const request = Promise.withResolvers<{ default: typeof Sortable }>();
	const entered = Promise.withResolvers<void>();
	vi.doMock("sortablejs", () => {
		entered.resolve();
		return request.promise;
	});
	onTestFinished(async () => {
		cleanup();
		request.resolve({ default: Sortable });
		await vi.dynamicImportSettled();
		vi.doUnmock("sortablejs");
	});
	return { request, entered: entered.promise };
}

describe("TabBar", () => {
	it("keeps a single tab undraggable", async () => {
		render(TabBar, { props: props([first]) });

		await tick();
		await vi.dynamicImportSettled();

		expect(Sortable.get(tabList())).toBeFalsy();
	});

	it("enables dragging after a second tab appears", async () => {
		const view = render(TabBar, { props: props([first]) });

		await view.rerender(props([first, second]));

		expect(await dragInstance(tabList())).toBeInstanceOf(Sortable);
	});

	it("keeps its drag instance when the tab order changes", async () => {
		const view = render(TabBar, { props: props([first, second]) });
		const instance = await dragInstance(tabList());

		await view.rerender(props([second, first]));
		await tick();

		expect(Sortable.get(tabList())).toBe(instance);
	});

	it("reorders the tabs as they stand when the drag ends", async () => {
		const arranged: TabStrip<TabInfo>[] = [];
		const onarrange = (strip: TabStrip<TabInfo>) => arranged.push(strip);
		const view = render(TabBar, { props: props([first, second], onarrange) });
		const instance = await dragInstance(tabList());
		const third = { ...first, id: "third", repoName: "third" };
		const release = beginDrag(instance, slotOf("second"));

		await view.rerender(props([third, first, second], onarrange));
		release(slotOf("first"));

		expect(arranged.map(({ tabs }) => tabs)).toEqual([[third, second, first]]);
	});

	describe("with a tab group in the strip", () => {
		const third = { ...first, id: "third", repoName: "third" };
		const fourth = { ...first, id: "fourth", repoName: "fourth" };
		const work: TabGroup = {
			id: "work",
			name: "work",
			color: 0,
			folded: false,
			members: [second.id, third.id],
		};

		async function renderGroup() {
			const arranged: TabStrip<TabInfo>[] = [];
			const view = render(TabBar, {
				props: {
					...props([first, second, third, fourth], (strip) =>
						arranged.push(strip),
					),
					groups: [work],
				},
			});
			const instance = await dragInstance(tabList());
			return { arranged, instance, view };
		}

		it("puts a tab dropped inside the group's run into the group", async () => {
			const { arranged, instance } = await renderGroup();

			drop(instance, slotOf("fourth"), slotOf("third"));

			expect(arranged).toEqual([
				{
					tabs: [first, second, fourth, third],
					groups: [{ ...work, members: [second.id, fourth.id, third.id] }],
					closed: [],
				},
			]);
		});

		it("takes a tab dropped outside the group's run out of the group", async () => {
			const { arranged, instance } = await renderGroup();

			drop(instance, slotOf("second"), slotOf("first"));

			expect(arranged).toEqual([
				{
					tabs: [second, first, third, fourth],
					groups: [{ ...work, members: [third.id] }],
					closed: [],
				},
			]);
		});

		it("moves the whole group when its chip is dropped", async () => {
			const { arranged, instance } = await renderGroup();

			drop(instance, chipSlot("work"), null);

			expect(arranged.map(({ tabs }) => tabs)).toEqual([
				[first, fourth, second, third],
			]);
		});

		it("draws the strip as it stood when a drop changes nothing", async () => {
			const { instance } = await renderGroup();

			drop(instance, chipSlot("work"), slotOf("third"));
			await tick();

			expect(slotOrder()).toEqual([
				"first",
				"work",
				"second",
				"third",
				"fourth",
			]);
		});

		it("keeps a group ahead of a tab added during its drag", async () => {
			const view = render(TabBar, {
				props: {
					...props([first, second, third]),
					groups: [{ ...work, folded: true }],
				},
			});
			const instance = await dragInstance(tabList());
			const release = beginDrag(instance, chipSlot("work"));

			await view.rerender({ tabs: [first, second, third, fourth] });
			release();

			expect(slotOrder()).toEqual(["first", "work", "fourth"]);
		});
	});

	it("removes dragging when only one tab remains", async () => {
		const view = render(TabBar, { props: props([first, second]) });
		await dragInstance(tabList());

		await view.rerender(props([first]));
		await tick();

		expect(Sortable.get(tabList())).toBeFalsy();
	});

	it("removes dragging when the bar unmounts", async () => {
		const view = render(TabBar, { props: props([first, second]) });
		const list = tabList();
		await dragInstance(list);

		view.unmount();

		expect(Sortable.get(list)).toBeFalsy();
	});

	it("keeps one tab undraggable when a second tab closes during loading", async () => {
		const loader = holdDragModule();
		const view = render(TabBar, { props: props([first, second]) });
		const list = tabList();
		onTestFinished(() => Sortable.get(list)?.destroy());

		await loader.entered;
		await view.rerender(props([first]));
		loader.request.resolve({ default: Sortable });
		await vi.dynamicImportSettled();

		expect(Sortable.get(list)).toBeFalsy();
	});

	it("reports a failed drag-module load while tabs remain usable", async () => {
		const loader = holdDragModule();
		const failure = new Error("drag chunk unavailable");
		const log = vi.spyOn(console, "error").mockImplementation(() => {});
		render(TabBar, { props: props([first, second]) });
		await loader.entered;

		loader.request.reject(failure);
		await vi.dynamicImportSettled();

		expect(toasts.items).toContainEqual(
			expect.objectContaining({
				message: "Could not enable tab reordering",
				kind: "error",
			}),
		);
		expect(log).toHaveBeenCalledWith(
			"Could not enable tab reordering",
			expect.objectContaining({ cause: failure }),
		);
		expect(Sortable.get(tabList())).toBeFalsy();
		expect(screen.getByRole("tab", { name: "first" })).toBeEnabled();
		expect(screen.getByRole("tab", { name: "second" })).toBeEnabled();
	});

	it("ignores a drag-module failure after only one tab remains", async () => {
		const loader = holdDragModule();
		const log = vi.spyOn(console, "error").mockImplementation(() => {});
		const view = render(TabBar, { props: props([first, second]) });
		await loader.entered;
		await view.rerender(props([first]));

		loader.request.reject(new Error("drag chunk unavailable"));
		await vi.dynamicImportSettled();

		expect(toasts.items).toEqual([]);
		expect(log).not.toHaveBeenCalled();
	});
});
