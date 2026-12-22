import "../__tests__/helpers/tauri-mock";
import { describe, expect, it, vi } from "vitest";
import { nativeMenus } from "../__tests__/helpers/native-menu-fake.js";
import { PLAIN_DETECTION } from "./blame-options.js";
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
	it("turns a toggle to the state opposite the one it shows", async () => {
		const wrap = vi.fn();

		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view({ wordWrap: true, onwordwrapchange: wrap })),
			blame: null,
		});
		nativeMenus.press("Wrap lines");

		expect(wrap).toHaveBeenCalledWith(false);
	});

	it("offers no blame options where the diff cannot blame", async () => {
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view()),
			blame: null,
		});

		expect(nativeMenus.labels()).not.toContain("Blame options");
	});

	it("gathers the blame options in a submenu of their own", async () => {
		const onchange = vi.fn();

		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(view()),
			blame: {
				detection: PLAIN_DETECTION,
				onchange,
			},
		});
		nativeMenus.press("Ignore whitespace");

		expect(
			nativeMenus.entry("Blame options").entries?.map(({ text }) => text),
		).toEqual([
			"Ignore whitespace",
			"Detect lines moved within the file",
			"Detect lines moved or copied from other files",
		]);
		expect(onchange).toHaveBeenCalledWith({
			...PLAIN_DETECTION,
			ignoreWhitespace: true,
		});
	});
});
