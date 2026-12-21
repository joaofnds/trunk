import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { flushSync, tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { FakeIntersectionObserver } from "../__tests__/helpers/fake-intersection-observer.js";
import { reportWidthOf } from "../__tests__/helpers/fake-resize-observer.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../__tests__/helpers/layout-stub.js";
import { drawPageIn, isChosen } from "../__tests__/helpers/page-fonts.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../lib/machine-connections.svelte.js";
import { THUMB_CLASS, trackScrollActivity } from "../lib/scrollbar-activity.js";
import type { TabInfo } from "../lib/tab-types.js";
import TabBar from "./TabBar.svelte";

// Shared Tauri mock
import "../__tests__/helpers/tauri-mock";

// jsdom does not implement scrollIntoView — stub it globally
beforeEach(() => {
	Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
	vi.unstubAllGlobals();
});

const tabs: TabInfo[] = [
	{ id: "1", repoPath: "/path/to/trunk", repoName: "trunk", dirty: false },
	{ id: "2", repoPath: "/path/to/other", repoName: "other", dirty: true },
];

function itemOf(name: string): HTMLElement {
	const item = screen
		.getByRole("tab", { name })
		.closest<HTMLElement>(".tab-item");
	if (!item) throw new Error(`no tab item around the tab named ${name}`);

	return item;
}

function closeOf(name: string): HTMLElement {
	return within(itemOf(name)).getByLabelText("Close tab");
}

/** Shows a tab item to the strip as a scroll would leave it. */
const SHOW = {
	whole: (item: Element) => FakeIntersectionObserver.enter(item),
	cut: (item: Element) => FakeIntersectionObserver.reveal(item, 0.4),
};

async function nextLayout() {
	await tick();
	await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
	await tick();
}

function auxClick(button: number): MouseEvent {
	return new MouseEvent("auxclick", {
		button,
		bubbles: true,
		cancelable: true,
	});
}

describe("TabBar", () => {
	const defaultProps = {
		tabs,
		activeTabId: "1",
		onactivate: () => {},
		onclose: () => {},
		onnew: () => {},
		oncontextmenu: () => {},
		onauxclose: () => {},
		groups: [],
		closed: [],
		onarrange: () => {},
		machines: [],
		onungroup: () => {},
		onfold: () => {},
		onclosegroup: () => {},
		onreopen: () => {},
		onclosedmenu: () => {},
	};

	it("renders tab names", () => {
		render(TabBar, { props: defaultProps });
		expect(screen.getByText("trunk")).toBeInTheDocument();
		expect(screen.getByText("other")).toBeInTheDocument();
	});

	it("gives its tabs room for their names once the interface font widens", async () => {
		vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(
			() => (isChosen("interface") ? 200 : 100),
		);
		const { container } = render(TabBar, { props: defaultProps });

		await drawPageIn({ interface: "Wide" });

		const strip = container.querySelector<HTMLElement>("[role=tablist]");
		expect(strip?.style.getPropertyValue("--tab-label-width")).toBe("201px");
	});

	it("shows the shortest parent context that distinguishes each same-name tab", async () => {
		const paths = [
			"/services/api",
			"/work/services/api",
			"/personal/services/api",
			"/build/api",
		];
		const view = render(TabBar, {
			props: {
				...defaultProps,
				tabs: paths.map((repoPath) => ({
					...tabs[0],
					id: repoPath,
					repoName: "api",
					repoPath,
				})),
			},
		});

		expect(
			screen
				.getAllByRole("tab")
				.map((tab) => tab.textContent?.trim().replace(/\s+/g, " ")),
		).toEqual([
			"api /services",
			"api work/services",
			"api personal/services",
			"api build",
		]);
		expect(screen.getAllByRole("tab")[1]).toHaveAccessibleName(
			/\/work\/services\/api/,
		);

		await view.rerender({ tabs: [{ ...tabs[0], repoName: "api" }] });
		expect(screen.getByRole("tab")).toHaveTextContent(/^api$/);
	});

	it("keeps the difference visible when checkout names and their shared parents are long", () => {
		const name = "server-components-development";
		const repos = ["production", "prototype"].map((environment) => {
			const root = `continuous-integration-environment-${environment}`;
			const path = `/${root}/shared-organization-services/${name}`;
			return { ...tabs[0], id: path, repoPath: path, repoName: name };
		});
		render(TabBar, { props: { ...defaultProps, tabs: repos } });

		for (const [i, environment] of ["production", "prototype"].entries()) {
			const tab = screen.getByRole("tab", {
				name: `${name}, ${repos[i].repoPath}`,
			});
			expect(within(tab).getByText(`…${environment}`)).toBeVisible();
		}
	});

	it("distinguishes Windows checkouts by the drive or shared folder", () => {
		const repos = ["C:\\src\\api", "D:\\src\\api", "\\\\build\\team\\api"].map(
			(repoPath) => ({ ...tabs[0], id: repoPath, repoPath, repoName: "api" }),
		);
		render(TabBar, { props: { ...defaultProps, tabs: repos } });

		const labels = screen
			.getAllByRole("tab")
			.map((tab) => tab.textContent?.trim());
		expect(labels).toEqual(["api C:\\src", "api D:\\src", "api team"]);
	});

	it("distinguishes checkouts on one machine by their folders there", () => {
		const repos = ["tailnet://delta/atlas", "tailnet://delta/charts/atlas"].map(
			(repoPath) => ({
				...tabs[0],
				id: repoPath,
				repoPath,
				repoName: "atlas on delta",
			}),
		);
		render(TabBar, { props: { ...defaultProps, tabs: repos } });

		const labels = screen
			.getAllByRole("tab")
			.map((tab) => tab.textContent?.trim().replace(/\s+/g, " "));
		expect(labels).toEqual(["atlas delta /", "atlas delta charts"]);
	});

	it("keeps an uninterrupted checkout ancestor compact with its distinguishing letter visible", () => {
		const repos = ["X", "Y"].map((letter) => {
			const repoPath = `/${"a".repeat(160)}${letter}${"z".repeat(30)}/api`;
			return { ...tabs[0], id: repoPath, repoName: "api", repoPath };
		});
		render(TabBar, { props: { ...defaultProps, tabs: repos } });
		for (const [i, letter] of ["X", "Y"].entries()) {
			const tab = screen.getByRole("tab", {
				name: `api, ${repos[i].repoPath}`,
			});
			const ancestor = within(tab).getByText(new RegExp(letter));
			expect(ancestor.textContent?.length).toBeLessThanOrEqual(18);
		}
	});

	it("keeps four long checkout names distinct when the same endings recur", () => {
		const roots = ["aaaaaaaaaa", "bbbbbbbbbb"].flatMap((prefix) =>
			["X", "Y"].map((suffix) => `${prefix}SharedDirectoryWithSuffix${suffix}`),
		);
		const repos = roots.map((root) => ({
			...tabs[0],
			id: root,
			repoPath: `/${root}/api`,
			repoName: "api",
		}));
		render(TabBar, { props: { ...defaultProps, tabs: repos } });
		const labels = screen
			.getAllByRole("tab")
			.map((tab) => tab.textContent?.trim());
		expect(new Set(labels).size).toBe(4);
	});

	it("preserves the full name for assistive tech when the ending is kept visible", () => {
		const repoName = "repository-synchronization-worker";
		render(TabBar, {
			props: { ...defaultProps, tabs: [{ ...tabs[0], repoName }] },
		});

		const tab = screen.getByRole("tab", { name: repoName });
		expect(within(tab).getByText("-worker")).toBeVisible();
	});

	it("highlights active tab", () => {
		render(TabBar, { props: defaultProps });
		const activeTab = screen.getByText("trunk").closest(".tab-item");
		expect(activeTab?.classList.contains("active")).toBe(true);

		const inactiveTab = screen.getByText("other").closest(".tab-item");
		expect(inactiveTab?.classList.contains("active")).toBe(false);
	});

	it("renders new tab button", () => {
		render(TabBar, { props: defaultProps });
		expect(screen.getByLabelText("New tab")).toBeInTheDocument();
	});

	it("draws the close and new-tab controls as ghost icon buttons", () => {
		render(TabBar, { props: defaultProps });

		expect(screen.getAllByLabelText("Close tab")[0]).toHaveClass(
			"w-control-xs",
			"bg-transparent",
		);
		expect(screen.getByLabelText("New tab")).toHaveClass(
			"w-control",
			"bg-transparent",
		);
	});

	it("keeps the new-tab control unframed", () => {
		render(TabBar, { props: defaultProps });

		expect(screen.getByLabelText("New tab").parentElement).not.toHaveClass(
			"outline-dashed",
		);
	});

	it("activates a tab on a press of its primary button", async () => {
		const activated: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, onactivate: (id) => activated.push(id) },
		});

		await fireEvent.mouseDown(screen.getByRole("tab", { name: /other/ }), {
			button: 0,
		});

		expect(activated).toEqual(["2"]);
	});

	it("closes a tab from its close button", async () => {
		const closed: [string, boolean][] = [];
		render(TabBar, {
			props: {
				...defaultProps,
				onclose: (id, force) => closed.push([id, force]),
			},
		});

		await fireEvent.click(screen.getAllByLabelText("Close tab")[0]);

		expect(closed).toEqual([["1", false]]);
	});

	it("opens a new tab from the new tab button", async () => {
		let opened = 0;
		render(TabBar, {
			props: {
				...defaultProps,
				onnew: () => {
					opened += 1;
				},
			},
		});

		await fireEvent.click(screen.getByLabelText("New tab"));

		expect(opened).toBe(1);
	});

	it("renders dirty dot for dirty tabs", () => {
		const { container } = render(TabBar, { props: defaultProps });
		// "other" tab is dirty, should have a dirty-dot element
		const dirtyDots = container.querySelectorAll(".dirty-dot");
		expect(dirtyDots.length).toBe(1);
	});

	it("puts a dirty tab's dot in the place its close takes", () => {
		render(TabBar, { props: defaultProps });

		const dot = itemOf("other").querySelector(".dirty-dot");

		expect(screen.getByRole("tab", { name: "other" })).not.toContainElement(
			dot as HTMLElement,
		);
		expect(dot?.parentElement).toContainElement(closeOf("other"));
	});

	it("keeps a resting tab's close reachable by assistive tech", () => {
		render(TabBar, { props: defaultProps });

		expect(
			within(itemOf("other")).getByRole("button", { name: "Close tab" }),
		).toBeInTheDocument();
	});

	it("marks active tab with aria-selected", () => {
		render(TabBar, { props: defaultProps });
		const activeTabs = screen.getAllByRole("tab");
		const activeTab = activeTabs.find(
			(t) => t.getAttribute("aria-selected") === "true",
		);
		expect(activeTab).toBeTruthy();
		expect(activeTab?.textContent).toContain("trunk");
	});

	it("is a tablist of tab buttons", () => {
		render(TabBar, { props: defaultProps });

		const tabs = within(
			screen.getByRole("tablist", { name: "Repository tabs" }),
		).getAllByRole("tab");

		expect(tabs.map((tab) => tab.tagName)).toEqual(["BUTTON", "BUTTON"]);
	});

	it("keeps each close beside its tab, not inside it", () => {
		render(TabBar, { props: defaultProps });

		const tab = screen.getByRole("tab", { name: "trunk" });

		expect(within(tab).queryByLabelText("Close tab")).toBeNull();
	});

	const work = {
		id: "work",
		name: "Work",
		color: 1,
		folded: false,
		members: ["2"],
	} as const;

	it("gives the strip one Tab stop and keeps New tab separate", async () => {
		render(TabBar, {
			props: {
				...defaultProps,
				groups: [work],
				closed: [
					{
						id: "old",
						name: "Old",
						color: 2,
						after: "2",
						tabs: [{ ...tabs[0], id: "3" }],
					},
				],
			},
		});
		const strip = screen.getByRole("tablist");
		const stops = () =>
			[...strip.querySelectorAll("button")].filter((el) => el.tabIndex === 0);
		const current = screen.getByRole("tab", { selected: true });
		const add = screen.getByLabelText("New tab");

		expect(stops()).toHaveLength(1);
		expect(stops()[0]).toBe(current);
		expect(add.tabIndex).toBe(0);

		current.focus();
		await fireEvent.keyDown(current, { key: "ArrowRight" });
		const chip = screen.getByRole("button", { name: /^Work,/ });
		expect(chip).toHaveFocus();
		expect(stops()).toEqual([chip]);

		await fireEvent.keyDown(chip, { key: "End" });
		const closed = screen.getByRole("button", { name: /^Old,/ });
		expect(closed).toHaveFocus();
		expect(stops()).toEqual([closed]);

		add.focus();
		await tick();
		expect(stops()).toEqual([current]);
	});

	it("returns the Tab stop to the selection when a focused group disappears", async () => {
		const view = render(TabBar, { props: { ...defaultProps, groups: [work] } });
		screen.getByRole("button", { name: /^Work,/ }).focus();
		await tick();

		await view.rerender({ groups: [], tabs: [tabs[0]] });

		const current = screen.getByRole("tab", { selected: true });
		expect(current.tabIndex).toBe(0);
		expect(current).toHaveFocus();
	});

	it("returns focus to the selected tab when the focused tab closes", async () => {
		const view = render(TabBar, { props: defaultProps });
		screen.getByRole("tab", { name: "trunk" }).focus();

		await view.rerender({ tabs: [tabs[1]], activeTabId: "2" });

		expect(screen.getByRole("tab", { name: "other" })).toHaveFocus();
	});

	it("keeps keyboard focus on the selection when a shortcut switches tabs", async () => {
		const view = render(TabBar, { props: defaultProps });
		screen.getByRole("tab", { name: "trunk" }).focus();

		await view.rerender({ activeTabId: "2" });

		expect(screen.getByRole("tab", { name: "other" })).toHaveFocus();
	});

	it.each([
		{
			source: "its repository's path",
			repoPath: "/path/to/lone",
			repoName: "lone",
			name: "lone",
			title: "/path/to/lone",
		},
		{
			source: "its name where it has no repository",
			repoPath: null,
			repoName: "orphan",
			name: "orphan",
			title: "orphan",
		},
		{
			source: '"New Tab" where it has neither',
			repoPath: null,
			repoName: "",
			name: "New Tab",
			title: "New Tab",
		},
	])("titles a tab with $source", ({ repoPath, repoName, name, title }) => {
		render(TabBar, {
			props: {
				...defaultProps,
				tabs: [{ id: "3", repoPath, repoName, dirty: false }],
			},
		});

		expect(screen.getByRole("tab", { name })).toHaveAttribute("title", title);
	});

	it.each(["Enter", " "])("activates a focused tab on %j", async (key) => {
		const activated: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, onactivate: (id) => activated.push(id) },
		});

		await fireEvent.keyDown(screen.getByRole("tab", { name: "other" }), {
			key,
		});

		expect(activated).toEqual(["2"]);
	});

	it.each(["a", "Tab", "Escape", "ArrowRight"])(
		"leaves a focused tab alone on %j",
		async (key) => {
			const activated: string[] = [];
			render(TabBar, {
				props: { ...defaultProps, onactivate: (id) => activated.push(id) },
			});

			await fireEvent.keyDown(screen.getByRole("tab", { name: "other" }), {
				key,
			});

			expect(activated).toEqual([]);
		},
	);

	it.each([1, 2])(
		"leaves a tab alone on a mousedown of button %i",
		async (button) => {
			const activated: string[] = [];
			render(TabBar, {
				props: { ...defaultProps, onactivate: (id) => activated.push(id) },
			});

			await fireEvent.mouseDown(screen.getByRole("tab", { name: "other" }), {
				button,
			});

			expect(activated).toEqual([]);
		},
	);

	it.each([
		["ArrowRight", "trunk", "2"],
		["ArrowLeft", "other", "1"],
		["Home", "other", "1"],
		["End", "trunk", "2"],
	])("activates the destination of %s from %s", async (key, name, id) => {
		const activated: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, onactivate: (tab) => activated.push(tab) },
		});

		await fireEvent.keyDown(screen.getByRole("tab", { name }), { key });

		expect(activated).toEqual([id]);
	});

	it("opens a tab's menu on a right click", async () => {
		const menus: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, oncontextmenu: (id) => menus.push(id) },
		});

		await fireEvent.contextMenu(screen.getByRole("tab", { name: "other" }));

		expect(menus).toEqual(["2"]);
	});

	it("keeps the webview's own menu off a right click on a tab", async () => {
		render(TabBar, { props: defaultProps });

		const unhandled = await fireEvent.contextMenu(
			screen.getByRole("tab", { name: "other" }),
		);

		expect(unhandled).toBe(false);
	});

	it("closes a tab on a middle click", async () => {
		const closed: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, onauxclose: (id) => closed.push(id) },
		});

		await fireEvent(screen.getByRole("tab", { name: "other" }), auxClick(1));

		expect(closed).toEqual(["2"]);
	});

	it("keeps the webview's default off a middle click on a tab", async () => {
		render(TabBar, { props: defaultProps });

		const unhandled = await fireEvent(
			screen.getByRole("tab", { name: "other" }),
			auxClick(1),
		);

		expect(unhandled).toBe(false);
	});

	it("keeps a tab open on an auxiliary click of the right button", async () => {
		const closed: string[] = [];
		render(TabBar, {
			props: { ...defaultProps, onauxclose: (id) => closed.push(id) },
		});

		await fireEvent(screen.getByRole("tab", { name: "other" }), auxClick(2));

		expect(closed).toEqual([]);
	});

	it("keeps the new-tab button out of the tablist", () => {
		render(TabBar, { props: defaultProps });

		const tablist = screen.getByRole("tablist", { name: "Repository tabs" });

		expect(tablist).not.toContainElement(screen.getByLabelText("New tab"));
	});

	it.each([
		{ deltaX: 0, deltaY: 40 },
		{ deltaX: 20, deltaY: -40 },
		{ deltaX: 40, deltaY: 0 },
	])(
		"leaves wheel movement ($deltaX, $deltaY) to native scrolling",
		async (delta) => {
			render(TabBar, { props: defaultProps });
			const strip = screen.getByRole("tablist", { name: "Repository tabs" });
			strip.scrollLeft = 100;

			const unhandled = await fireEvent.wheel(strip, delta);

			expect(unhandled).toBe(true);
			expect(strip.scrollLeft).toBe(100);
		},
	);

	it("paints no scrollbar thumb over the tabs as the strip scrolls", () => {
		onTestFinished(trackScrollActivity());
		render(TabBar, { props: defaultProps });
		const tablist = screen.getByRole("tablist", { name: "Repository tabs" });
		Object.defineProperty(tablist, "scrollWidth", { value: 1000 });
		Object.defineProperty(tablist, "clientWidth", { value: 200 });

		tablist.scrollLeft = 100;
		tablist.dispatchEvent(new Event("scroll"));

		expect(document.querySelector(`.${THUMB_CLASS}`)).toBeNull();
	});

	it("keeps a clipped label visible without offering its close button", async () => {
		render(TabBar, { props: defaultProps });
		await Promise.resolve();

		FakeIntersectionObserver.reveal(itemOf("other"), 0.99);
		await tick();

		expect(itemOf("other")).toBeVisible();
		expect(within(itemOf("other")).queryByLabelText("Close tab")).toBeNull();
	});

	it("fades only the end of the strip with more tabs to scroll to", async () => {
		render(TabBar, { props: defaultProps });
		await tick();
		const strip = screen.getByRole("tablist");
		SHOW.whole(itemOf("trunk"));
		SHOW.cut(itemOf("other"));
		await tick();
		expect(strip).not.toHaveClass("fade-start");
		expect(strip).toHaveClass("fade-end");

		SHOW.cut(itemOf("trunk"));
		SHOW.whole(itemOf("other"));
		await tick();
		expect(strip).toHaveClass("fade-start");
		expect(strip).not.toHaveClass("fade-end");
	});

	it("gives a cut tab its close back once it scrolls whole", async () => {
		render(TabBar, { props: defaultProps });
		await Promise.resolve();
		SHOW.cut(itemOf("other"));
		await tick();

		SHOW.whole(itemOf("other"));
		await tick();

		expect(closeOf("other")).toBeInTheDocument();
	});

	it("keeps the scroll position between two wide tabs when neither fits in full", async () => {
		stubLayout({ width: 200 });
		onTestFinished(restoreLayout);
		render(TabBar, { props: defaultProps });
		const strip = screen.getByRole("tablist");
		const first = itemOf("trunk");
		const second = itemOf("other");
		if (!first.parentElement || !second.parentElement)
			throw new Error("Both tabs need a slot in the strip");
		setLayout(first.parentElement, { left: -100 });
		setLayout(second.parentElement, { left: 100 });
		await Promise.resolve();
		FakeIntersectionObserver.reveal(first, 0.9);
		FakeIntersectionObserver.reveal(second, 0.1);

		strip.scrollLeft = 100;
		await fireEvent.scroll(strip);
		FakeIntersectionObserver.reveal(first, 0.5);
		FakeIntersectionObserver.reveal(second, 0.5);
		await nextLayout();

		expect(strip.scrollLeft).toBe(100);
		expect(first).toBeVisible();
		expect(second).toBeVisible();
	});

	it("keeps only the new-tab action beside an overflowing strip", async () => {
		reportWidthOf((node) => node.getAttribute("role") === "tablist", 180);
		render(TabBar, { props: defaultProps });
		const strip = screen.getByRole("tablist");
		Object.defineProperty(strip, "clientWidth", { value: 180 });
		Object.defineProperty(strip, "scrollWidth", { value: 240 });
		await nextLayout();

		const actions = screen
			.getAllByRole("button")
			.filter((button) => !strip.contains(button));
		expect(actions).toEqual([screen.getByRole("button", { name: "New tab" })]);
	});

	it("brings the active tab into view when another tab becomes active", async () => {
		const view = render(TabBar, { props: defaultProps });
		const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
		scrollIntoView.mockClear();

		await view.rerender({ ...defaultProps, activeTabId: "2" });

		expect(scrollIntoView.mock.contexts).toEqual([itemOf("other")]);
	});

	it("brings the active tab into view when the strip narrows", async () => {
		const strip = reportWidthOf(
			(target) => target.getAttribute("role") === "tablist",
			600,
		);
		render(TabBar, { props: { ...defaultProps, activeTabId: "2" } });
		await Promise.resolve();
		const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
		scrollIntoView.mockClear();

		strip.resize(300);

		expect(scrollIntoView.mock.contexts).toEqual([itemOf("other")]);
	});

	it("brings the active tab into view when it widens", async () => {
		const activeItem = reportWidthOf(
			(target) => target.matches(".tab-item.active"),
			80,
		);
		render(TabBar, { props: { ...defaultProps, activeTabId: "2" } });
		await Promise.resolve();
		const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
		scrollIntoView.mockClear();

		activeItem.resize(140);

		expect(scrollIntoView.mock.contexts).toEqual([itemOf("other")]);
	});

	describe("on a tab's close", () => {
		it("still reveals a newly selected repository after a refused close", async () => {
			stubLayout({ width: 140 });
			onTestFinished(restoreLayout);
			const view = render(TabBar, { props: defaultProps });
			await fireEvent.click(closeOf("other"), { detail: 1 });
			const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
			scrollIntoView.mockClear();

			await view.rerender({ ...defaultProps, activeTabId: "2" });

			expect(scrollIntoView.mock.contexts).toEqual([itemOf("other")]);
		});

		it("closes a background tab without activating it", async () => {
			const activated: string[] = [];
			const closed: string[] = [];
			render(TabBar, {
				props: {
					...defaultProps,
					onactivate: (id) => activated.push(id),
					onclose: (id) => closed.push(id),
				},
			});

			await fireEvent.mouseDown(closeOf("other"), { button: 0 });
			await fireEvent.click(closeOf("other"));

			expect(activated).toEqual([]);
			expect(closed).toEqual(["2"]);
		});

		it.each([0, 1, 2])(
			"preserves focus on a mousedown of button %i",
			async (button) => {
				render(TabBar, { props: defaultProps });
				const current = screen.getByRole("tab", { name: "trunk" });
				current.focus();

				const unhandled = await fireEvent.mouseDown(closeOf("other"), {
					button,
				});

				expect(unhandled).toBe(false);
				expect(current).toHaveFocus();
			},
		);

		it("opens the tab's menu on a right click", async () => {
			const menus: string[] = [];
			render(TabBar, {
				props: { ...defaultProps, oncontextmenu: (id) => menus.push(id) },
			});

			await fireEvent.contextMenu(closeOf("other"));

			expect(menus).toEqual(["2"]);
		});

		it("keeps the webview's own menu off a right click", async () => {
			render(TabBar, { props: defaultProps });

			const unhandled = await fireEvent.contextMenu(closeOf("other"));

			expect(unhandled).toBe(false);
		});

		it("closes the tab on a middle click", async () => {
			const closed: string[] = [];
			render(TabBar, {
				props: { ...defaultProps, onauxclose: (id) => closed.push(id) },
			});

			await fireEvent(closeOf("other"), auxClick(1));

			expect(closed).toEqual(["2"]);
		});

		it("keeps the webview's default off a middle click", async () => {
			render(TabBar, { props: defaultProps });

			const unhandled = await fireEvent(closeOf("other"), auxClick(1));

			expect(unhandled).toBe(false);
		});

		it("keeps the tab open on an auxiliary click of the right button", async () => {
			const closed: string[] = [];
			render(TabBar, {
				props: { ...defaultProps, onauxclose: (id) => closed.push(id) },
			});

			await fireEvent(closeOf("other"), auxClick(2));

			expect(closed).toEqual([]);
		});

		it("forces the close while Shift is held", async () => {
			const closed: [string, boolean][] = [];
			render(TabBar, {
				props: {
					...defaultProps,
					onclose: (id, force) => closed.push([id, force]),
				},
			});

			await fireEvent.click(closeOf("other"), { shiftKey: true });

			expect(closed).toEqual([["2", true]]);
		});
	});

	describe("tab tooltips", () => {
		it("shows repoPath as title when repoPath is set", () => {
			render(TabBar, { props: defaultProps });
			const tab = screen.getByText("trunk").closest(".tab-item");
			expect(tab?.getAttribute("title")).toBe("/path/to/trunk");
		});

		it("shows repoName as title when repoPath is null", () => {
			const tabsWithNull: TabInfo[] = [
				...tabs,
				{ id: "3", repoPath: null, repoName: "orphan", dirty: false },
			];
			render(TabBar, {
				props: { ...defaultProps, tabs: tabsWithNull },
			});
			const tab = screen.getByText("orphan").closest(".tab-item");
			expect(tab?.getAttribute("title")).toBe("orphan");
		});

		it("shows 'New Tab' as title when repoPath is null and repoName is empty", () => {
			const tabsWithEmpty: TabInfo[] = [
				...tabs,
				{ id: "4", repoPath: null, repoName: "", dirty: false },
			];
			render(TabBar, {
				props: { ...defaultProps, tabs: tabsWithEmpty },
			});
			// The tab text displays "New Tab" via the existing fallback
			const newTabText = screen.getAllByText("New Tab");
			// Find the one inside a tab-item (not the new-tab button)
			const tabEl = newTabText
				.map((el) => el.closest(".tab-item"))
				.find((el) => el !== null);
			expect(tabEl?.getAttribute("title")).toBe("New Tab");
		});
	});

	describe("on a focused tab's move keys", () => {
		const strip: TabInfo[] = [
			...tabs,
			{ id: "3", repoPath: "/path/to/third", repoName: "third", dirty: false },
		];

		async function pressOn(name: string, key: Record<string, unknown>) {
			const orders: string[][] = [];
			const activated: string[] = [];
			render(TabBar, {
				props: {
					...defaultProps,
					tabs: strip,
					onactivate: (id) => activated.push(id),
					onarrange: ({ tabs: order }) =>
						orders.push(order.map(({ repoName }) => repoName ?? "")),
				},
			});
			const tab = screen.getByRole("tab", { name });
			tab.focus();

			const unhandled = await fireEvent.keyDown(tab, key);
			return { orders, activated, unhandled };
		}

		const chords = [
			{
				chord: "Cmd+Shift+Left",
				key: "ArrowLeft",
				metaKey: true,
				order: ["other", "trunk", "third"],
			},
			{
				chord: "Cmd+Shift+Right",
				key: "ArrowRight",
				metaKey: true,
				order: ["trunk", "third", "other"],
			},
			{
				chord: "Ctrl+Shift+Left",
				key: "ArrowLeft",
				ctrlKey: true,
				order: ["other", "trunk", "third"],
			},
			{
				chord: "Ctrl+Shift+Right",
				key: "ArrowRight",
				ctrlKey: true,
				order: ["trunk", "third", "other"],
			},
		];

		it.each(chords)(
			"moves the tab one place over on $chord, in place of the key's own action",
			async ({ order, chord: _, ...key }) => {
				const { orders, unhandled } = await pressOn("other", {
					...key,
					shiftKey: true,
				});

				expect({ orders, unhandled }).toEqual({
					orders: [order],
					unhandled: false,
				});
			},
		);

		it.each(chords)(
			"moves the tab without selecting it on $chord",
			async ({ order: _, chord: __, ...key }) => {
				const { activated } = await pressOn("other", {
					...key,
					shiftKey: true,
				});

				expect(activated).toEqual([]);
			},
		);

		it.each([
			{ name: "trunk", key: "ArrowLeft" },
			{ name: "third", key: "ArrowRight" },
		])(
			"leaves the $name tab at its end of the strip on $key",
			async ({ name, key }) => {
				const { orders } = await pressOn(name, {
					key,
					metaKey: true,
					shiftKey: true,
				});

				expect(orders).toEqual([]);
			},
		);

		it.each([
			{ way: "left", order: [strip[1], strip[0], strip[2]] },
			{ way: "right", order: [strip[0], strip[2], strip[1]] },
		])("keeps the focus on a tab the strip moves $way", async ({ order }) => {
			const view = render(TabBar, { props: { ...defaultProps, tabs: strip } });
			screen.getByRole("tab", { name: "other" }).focus();

			await view.rerender({ ...defaultProps, tabs: order });

			expect(document.activeElement).toBe(
				screen.getByRole("tab", { name: "other" }),
			);
		});

		it("brings the moved tab into view", async () => {
			const moves: TabInfo[][] = [];
			const view = render(TabBar, {
				props: {
					...defaultProps,
					tabs: strip,
					onarrange: ({ tabs: order }) => moves.push([...order]),
				},
			});
			const tab = screen.getByRole("tab", { name: "other" });
			tab.focus();
			const scrollIntoView = vi.mocked(Element.prototype.scrollIntoView);
			scrollIntoView.mockClear();

			await fireEvent.keyDown(tab, {
				key: "ArrowRight",
				metaKey: true,
				shiftKey: true,
			});
			await view.rerender({ ...defaultProps, tabs: moves[0] });

			expect(scrollIntoView.mock.contexts).toContain(itemOf("other"));
		});
	});

	describe("on a repository on another machine", () => {
		const remote: TabInfo = {
			id: "remote",
			repoPath: "tailnet://delta/home/me/atlas",
			repoName: "atlas on delta",
			dirty: false,
		};

		it("shows the folder's name, then its machine as the qualifier", () => {
			render(TabBar, { props: { ...defaultProps, tabs: [remote] } });

			const tab = screen.getByRole("tab");
			expect(tab.textContent?.trim().replace(/\s+/g, " ")).toBe("atlas delta");
			expect(within(tab).getByText("delta")).toHaveClass("text-text-muted");
		});

		it("is named for its folder on its machine", () => {
			render(TabBar, { props: { ...defaultProps, tabs: [remote] } });

			expect(screen.getByRole("tab")).toHaveAccessibleName("atlas on delta");
		});

		it("leads the machine with the Monitor glyph, hidden from assistive tech", () => {
			render(TabBar, { props: { ...defaultProps, tabs: [remote] } });

			const machine = within(screen.getByRole("tab")).getByText("delta");
			const glyph = machine.firstChild?.firstChild;
			expect(glyph).toHaveClass("lucide-monitor");
			expect(glyph).toHaveAttribute("aria-hidden", "true");
		});

		describe("as its connection stands", () => {
			/** The tab of atlas on delta, in a window whose every try at
			 *  reaching delta never ends. */
			function onDelta(tabs = [remote]) {
				const connections = new MachineConnections(
					new FakeScheduler(),
					() => new Promise(() => {}),
				);
				render(TabBar, {
					props: { ...defaultProps, tabs },
					context: new Map<symbol, unknown>([
						[MACHINE_CONNECTIONS, connections],
					]),
				});
				function loseDelta(needsAChange = false) {
					connections.heard({
						machine: "delta",
						connected: false,
						reason: "it could not be reached",
						needs_a_change: needsAChange,
					});
					flushSync();
				}

				return { connections, loseDelta };
			}

			function item(): HTMLElement {
				return screen.getByRole("tab").closest(".tab-item") as HTMLElement;
			}

			/** The glyph before the machine's name. */
			function glyph(): SVGElement | null {
				return within(screen.getByRole("tab"))
					.getByText("delta")
					.querySelector("svg");
			}

			/** What colors the glyph: the span nearest around it. */
			function glyphTone(): Element | null | undefined {
				return glyph()?.closest("span");
			}

			it("leaves the glyph in the machine's muted color while connected", () => {
				onDelta();

				expect(glyph()).toHaveClass("lucide-monitor");
				expect(glyphTone()).not.toHaveClass("text-warning");
				expect(glyphTone()).not.toHaveClass("text-danger");
				expect(glyphTone()).not.toHaveClass("text-accent");
			});

			it("paints the glyph yellow, and says so, while Trunk tries again by itself", () => {
				const { loseDelta } = onDelta();

				loseDelta();

				expect(glyph()).toHaveClass("lucide-monitor");
				expect(glyphTone()).toHaveClass("text-warning");
				expect(screen.getByRole("tab")).toHaveAccessibleName(
					"atlas on delta, Not connected to delta.",
				);
				expect(item().title).toBe(
					"tailnet://delta/home/me/atlas\nNot connected to delta. Trunk tries again by itself.",
				);
			});

			it("paints the glyph red, and says so, while it needs a change first", () => {
				const { loseDelta } = onDelta();

				loseDelta(true);

				expect(glyphTone()).toHaveClass("text-danger");
				expect(item().title).toBe(
					"tailnet://delta/home/me/atlas\nNot connected to delta. Trunk keeps trying, but this needs a change on delta or in Tailscale first.",
				);
			});

			it("turns the spinner in the glyph's place while a try asked for runs", () => {
				const { connections, loseDelta } = onDelta();
				loseDelta();

				connections.retry("delta");
				flushSync();

				expect(glyph()).toHaveClass("lucide-loader-circle", "animate-spin");
				expect(glyphTone()).toHaveClass("text-accent");
				expect(screen.getByRole("tab")).toHaveAccessibleName(
					"atlas on delta, Connecting to delta…",
				);
			});

			it("says so in the name of a tab its folder on delta shares with another", () => {
				const { loseDelta } = onDelta([
					remote,
					{ ...remote, id: "other", repoPath: "tailnet://delta/srv/atlas" },
				]);

				loseDelta();

				expect(screen.getAllByRole("tab")[0]).toHaveAccessibleName(
					"atlas on delta, tailnet://delta/home/me/atlas, Not connected to delta.",
				);
			});
		});
	});
});
