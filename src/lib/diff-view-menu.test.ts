import "../__tests__/helpers/tauri-mock";
import { CheckMenuItem, Menu, MenuItem, Submenu } from "@tauri-apps/api/menu";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GIT_BLAME_OPTIONS } from "./blame-options.js";
import {
	type DiffView,
	showDiffViewMenu,
	type ViewToggle,
	viewToggles,
} from "./diff-view-menu.js";

const ANCHOR = new DOMRect(10, 20, 30, 40);

function view(overrides: Partial<DiffView> = {}): DiffView {
	return {
		wordWrap: false,
		wrapAvailable: true,
		showInvisibles: false,
		invisiblesAvailable: true,
		ignoreWhitespace: false,
		onwordwrapchange: () => {},
		onshowinvisibleschange: () => {},
		onignorewhitespacechange: () => {},
		...overrides,
	};
}

function shown(toggles: ViewToggle[]) {
	return toggles.map(({ text, checked, enabled }) => ({
		text,
		checked,
		enabled,
	}));
}

describe("viewToggles", () => {
	it("offers wrap, invisibles and whitespace at their current state", () => {
		const toggles = viewToggles(
			view({ wordWrap: true, showInvisibles: false, ignoreWhitespace: true }),
		);

		expect(shown(toggles)).toEqual([
			{ text: "Wrap lines", checked: true, enabled: true },
			{ text: "Show invisible characters", checked: false, enabled: true },
			{ text: "Ignore whitespace changes", checked: true, enabled: true },
		]);
	});

	it("shows wrap off and unavailable in a font that is not fixed-pitch", () => {
		const [wrap] = viewToggles(view({ wordWrap: true, wrapAvailable: false }));

		expect([wrap.checked, wrap.enabled]).toEqual([false, false]);
	});

	it("offers no invisible characters where the diff draws none", () => {
		const invisibles = viewToggles(view({ invisiblesAvailable: false }))[1];

		expect(invisibles.enabled).toBe(false);
	});

	it("hands each change to the setting it names", () => {
		const changes: string[] = [];
		const toggles = viewToggles(
			view({
				onwordwrapchange: (on) => changes.push(`wrap ${on}`),
				onshowinvisibleschange: (on) => changes.push(`invisibles ${on}`),
				onignorewhitespacechange: (on) => changes.push(`whitespace ${on}`),
			}),
		);

		for (const toggle of toggles) toggle.change(true);

		expect(changes).toEqual([
			"wrap true",
			"invisibles true",
			"whitespace true",
		]);
	});
});

describe("showDiffViewMenu", () => {
	beforeEach(() => {
		vi.mocked(CheckMenuItem.new).mockClear();
		vi.mocked(MenuItem.new).mockClear();
		vi.mocked(Submenu.new).mockClear();
		vi.mocked(Menu.new).mockClear();
	});

	function checkItem(text: string) {
		const found = vi
			.mocked(CheckMenuItem.new)
			.mock.calls.map(([options]) => options)
			.find((options) => options.text === text);
		if (found === undefined) throw new Error(`no check item "${text}"`);
		return found;
	}

	it("turns a toggle to the state opposite the one it shows", async () => {
		const wrap = vi.fn();

		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view({ wordWrap: true, onwordwrapchange: wrap })),
			blame: null,
		});
		checkItem("Wrap lines").action?.("Wrap lines");

		expect(wrap).toHaveBeenCalledWith(false);
	});

	it("offers no blame options where the diff cannot blame", async () => {
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view()),
			blame: null,
		});

		expect(Submenu.new).not.toHaveBeenCalled();
	});

	it("gathers the blame options in a submenu of their own", async () => {
		const onchange = vi.fn();

		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view()),
			blame: {
				offered: { configured: false, root: true },
				options: GIT_BLAME_OPTIONS,
				onchange,
			},
		});
		checkItem("Ignore whitespace").action?.("Ignore whitespace");

		expect(Submenu.new).toHaveBeenCalledWith(
			expect.objectContaining({ text: "Blame options" }),
		);
		expect(onchange).toHaveBeenCalledWith(
			expect.objectContaining({
				detection: expect.objectContaining({ ignoreWhitespace: true }),
			}),
		);
	});

	it("says so where the repository's ignore lists could not be read", async () => {
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view()),
			blame: {
				offered: null,
				options: GIT_BLAME_OPTIONS,
				onchange: () => {},
			},
		});

		expect(MenuItem.new).toHaveBeenCalledWith({
			text: "Could not read this repository's ignore lists",
			enabled: false,
		});
	});
});
