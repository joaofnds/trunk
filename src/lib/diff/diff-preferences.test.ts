import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it } from "vitest";
import { settingsOf } from "../../__tests__/helpers/diff/diff-preferences.js";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import type { Detection } from "../command-arguments.js";
import { PLAIN_DETECTION } from "../history/blame-options.js";
import { DiffPreferences } from "./diff-preferences.svelte.js";

const WITH_MOVES: Detection = { ...PLAIN_DETECTION, moves: true };

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe(DiffPreferences, () => {
	it("starts from its defaults", async () => {
		const loaded = await DiffPreferences.load();

		expect(settingsOf(loaded)).toEqual({
			layoutMode: "inline",
			renderMode: "source",
			contextLines: 3,
			ignoreWhitespace: false,
			showInvisibles: false,
			wordWrap: false,
			lineCredit: true,
		});
	});

	it("comes back as the user left it", async () => {
		const before = await DiffPreferences.load();
		before.layoutMode.choose("split");
		before.renderMode.choose("rendered");
		before.ignoreWhitespace.choose(true);
		before.showInvisibles.choose(true);
		before.wordWrap.choose(true);
		before.lineCredit.choose(false);
		await setImmediate();

		const relaunched = await DiffPreferences.load();

		expect(settingsOf(relaunched)).toEqual({
			layoutMode: "split",
			renderMode: "rendered",
			contextLines: 3,
			ignoreWhitespace: true,
			showInvisibles: true,
			wordWrap: true,
			lineCredit: false,
		});
	});

	it("keeps every setting but the one it could not read", async () => {
		preferences.saved.set("diff_word_wrap", true);
		preferences.saved.set("diff_context_lines", 8);
		preferences.failNextRead();

		const loaded = await DiffPreferences.load();

		expect(settingsOf(loaded)).toMatchObject({
			wordWrap: true,
			contextLines: 8,
		});
	});

	it.each([0.5, -1, "5", 2 ** 32])(
		"shows three lines of context for a saved %s",
		async (saved) => {
			preferences.saved.set("diff_context_lines", saved);

			const loaded = await DiffPreferences.load();

			expect(loaded.contextLines.value).toBe(3);
		},
	);

	describe("what blame looks past", () => {
		it("is nothing in a repository the reader set none in", () => {
			expect(new DiffPreferences().blameDetection("/a")).toEqual(
				PLAIN_DETECTION,
			);
		});

		it("changes in the one repository it is set in", () => {
			const settings = new DiffPreferences();

			settings.changeBlameDetection("/a", WITH_MOVES);

			expect([
				settings.blameDetection("/a"),
				settings.blameDetection("/b"),
			]).toEqual([WITH_MOVES, PLAIN_DETECTION]);
		});

		it("holds at the next launch", async () => {
			new DiffPreferences().changeBlameDetection("/a", WITH_MOVES);
			await setImmediate();

			const relaunched = await DiffPreferences.load();

			expect(relaunched.blameDetection("/a")).toEqual(WITH_MOVES);
		});

		it("holds in every other repository when set after the settings could not be read", async () => {
			new DiffPreferences().changeBlameDetection("/b", WITH_MOVES);
			await setImmediate();
			preferences.failNextRead();
			const unread = await DiffPreferences.load();

			unread.changeBlameDetection("/a", WITH_MOVES);
			await setImmediate();

			const relaunched = await DiffPreferences.load();
			expect([
				relaunched.blameDetection("/a"),
				relaunched.blameDetection("/b"),
			]).toEqual([WITH_MOVES, WITH_MOVES]);
		});
	});

	describe("ignore lists", () => {
		it("apply until the reader leaves them out", () => {
			expect(new DiffPreferences().ignoreLists("/a")).toBe("applied");
		});

		it("are left out of the one repository the reader leaves them out of", () => {
			const settings = new DiffPreferences();

			settings.leaveIgnoreListsOut("/a");

			expect([settings.ignoreLists("/a"), settings.ignoreLists("/b")]).toEqual([
				"leftOut",
				"applied",
			]);
		});

		it("apply again at the next launch", async () => {
			new DiffPreferences().leaveIgnoreListsOut("/a");

			const relaunched = await DiffPreferences.load();

			expect(relaunched.ignoreLists("/a")).toBe("applied");
		});
	});
});
