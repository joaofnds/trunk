import { beforeEach, describe, expect, it } from "vitest";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { Detection } from "../command-arguments.js";
import { PLAIN_DETECTION } from "../history/blame-options.js";
import {
	showDiffViewMenu,
	type ViewToggle,
	viewToggles,
} from "./diff-view-menu.js";

const ANCHOR = new DOMRect(10, 20, 30, 40);

const EVERYTHING = { wraps: true, drawsInvisibles: true };

function shown(toggles: readonly ViewToggle[]) {
	return toggles.map(({ text, checked, enabled }) => ({
		text,
		checked,
		enabled,
	}));
}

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

		expect(shown(viewToggles(settings, EVERYTHING))).toEqual([
			{ text: "Wrap lines", checked: true, enabled: true },
			{ text: "Show invisible characters", checked: false, enabled: true },
			{ text: "Ignore whitespace changes", checked: true, enabled: true },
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
		{ text: "Wrap lines", setting: "wordWrap" },
		{ text: "Show invisible characters", setting: "showInvisibles" },
		{ text: "Ignore whitespace changes", setting: "ignoreWhitespace" },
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

		host.contextMenu.choose("Wrap lines");

		expect(settings.wordWrap.value).toBe(false);
	});

	it("offers no blame options where the diff cannot blame", async () => {
		await showDiffViewMenu({
			anchor: ANCHOR,
			toggles: viewToggles(preferencesWith({}), EVERYTHING),
			blame: null,
		});

		expect(host.contextMenu.offers("Blame options")).toBe(false);
	});

	describe("where the diff can blame", () => {
		async function openOnBlame() {
			const detections: Detection[] = [];
			await showDiffViewMenu({
				anchor: ANCHOR,
				toggles: viewToggles(preferencesWith({}), EVERYTHING),
				blame: {
					detection: PLAIN_DETECTION,
					onchange: (detection) => detections.push(detection),
				},
			});

			return detections;
		}

		it("gathers the blame options in a submenu of their own", async () => {
			await openOnBlame();

			expect(host.contextMenu.within("Blame options")).toEqual([
				"Ignore whitespace",
				"Detect lines moved within the file",
				"Detect lines moved or copied from other files",
			]);
		});

		it("hands on the detection a blame option turns to", async () => {
			const detections = await openOnBlame();

			host.contextMenu.choose("Ignore whitespace");

			expect(detections).toEqual([
				{ ...PLAIN_DETECTION, ignoreWhitespace: true },
			]);
		});
	});
});
