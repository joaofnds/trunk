import { beforeEach, describe, expect, it } from "vitest";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import {
	EVERYTHING,
	openBlameMenu,
	togglesShown,
} from "../../__tests__/helpers/diff/view-menu.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { PLAIN_DETECTION } from "../history/blame-options.js";
import { showDiffViewMenu, viewToggles } from "./diff-view-menu.js";

const ANCHOR = new DOMRect(10, 20, 30, 40);

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(viewToggles, () => {
	it("offers wrap, invisibles and whitespace at their current state", () => {
		const settings = preferencesWith({
			wordWrap: true,
			showInvisibles: false,
			ignoreWhitespace: true,
		});

		expect(togglesShown(viewToggles(settings, EVERYTHING))).toEqual([
			{ text: "Wrap Lines", checked: true, enabled: true },
			{ text: "Show Invisible Characters", checked: false, enabled: true },
			{ text: "Ignore Whitespace Changes", checked: true, enabled: true },
		]);
	});

	it("shows wrap off and unavailable in a font that is not fixed-pitch", () => {
		const [wrap] = viewToggles(preferencesWith({ wordWrap: true }), {
			...EVERYTHING,
			wraps: false,
		});

		expect([wrap.checked, wrap.enabled]).toEqual([false, false]);
	});

	it("offers no invisible characters where the diff draws none", () => {
		const [, invisibles] = viewToggles(preferencesWith({}), {
			...EVERYTHING,
			drawsInvisibles: false,
		});

		expect(invisibles.enabled).toBe(false);
	});

	it.each([
		{ text: "Wrap Lines", setting: "wordWrap" },
		{ text: "Show Invisible Characters", setting: "showInvisibles" },
		{ text: "Ignore Whitespace Changes", setting: "ignoreWhitespace" },
	] as const)("$text changes $setting", ({ text, setting }) => {
		const settings = preferencesWith({});

		viewToggles(settings, EVERYTHING)
			.find((toggle) => toggle.text === text)
			?.change(true);

		expect(settings[setting].value).toBe(true);
	});
});

describe(showDiffViewMenu, () => {
	it("turns a toggle to the state opposite the one it shows", async () => {
		const settings = preferencesWith({ wordWrap: true });
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(settings, EVERYTHING),
			blame: null,
		});

		host.contextMenu.choose("Wrap Lines");

		expect(settings.wordWrap.value).toBe(false);
	});

	it("offers no blame options where the diff cannot blame", async () => {
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(preferencesWith({}), EVERYTHING),
			blame: null,
		});

		expect(host.contextMenu.offers("Blame Options")).toBe(false);
	});

	describe("where the diff can blame", () => {
		it("gathers the blame options in a submenu of their own", async () => {
			await openBlameMenu(ANCHOR);

			expect(host.contextMenu.within("Blame Options")).toEqual([
				"Ignore Whitespace",
				"Detect Lines Moved Within the File",
				"Detect Lines Moved or Copied from Other Files",
			]);
		});

		it("hands on the detection a blame option turns to", async () => {
			const detections = await openBlameMenu(ANCHOR);

			host.contextMenu.choose("Ignore Whitespace");

			expect(detections).toEqual([
				{ ...PLAIN_DETECTION, ignoreWhitespace: true },
			]);
		});
	});
});
