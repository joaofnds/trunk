import { beforeEach, describe, expect, it, vi } from "vitest";
import { PLAIN_DETECTION } from "./blame-options.js";
import type { CommandName } from "./command-name.js";
import type { Detection } from "./line-author.js";

const saved = vi.hoisted(() => new Map<string, unknown>());

vi.mock("@tauri-apps/api/core", () => ({
	invoke: (command: CommandName, args: { key: string; value?: unknown }) => {
		if (command === "prefs_set") saved.set(args.key, args.value);
		return Promise.resolve(saved.get(args.key) ?? null);
	},
}));

const { DiffPreferences } = await import("./diff-preferences.svelte.js");

const WITH_MOVES: Detection = { ...PLAIN_DETECTION, moves: true };

describe("DiffPreferences", () => {
	beforeEach(() => {
		saved.clear();
	});

	describe("what blame looks past", () => {
		it("is nothing in a repository the reader set none in", () => {
			expect(DiffPreferences.defaults().blameDetection("/a")).toEqual(
				PLAIN_DETECTION,
			);
		});

		it("changes in the one repository it is set in", () => {
			const preferences = DiffPreferences.defaults();

			preferences.changeBlameDetection("/a", WITH_MOVES);

			expect([
				preferences.blameDetection("/a"),
				preferences.blameDetection("/b"),
			]).toEqual([WITH_MOVES, PLAIN_DETECTION]);
		});

		it("holds at the next launch", async () => {
			DiffPreferences.defaults().changeBlameDetection("/a", WITH_MOVES);

			const relaunched = await DiffPreferences.load();

			expect(relaunched.blameDetection("/a")).toEqual(WITH_MOVES);
		});
	});

	describe("ignore lists", () => {
		it("apply until the reader leaves them out", () => {
			expect(DiffPreferences.defaults().ignoreLists("/a")).toBe("applied");
		});

		it("are left out of the one repository the reader leaves them out of", () => {
			const preferences = DiffPreferences.defaults();

			preferences.leaveIgnoreListsOut("/a");

			expect([
				preferences.ignoreLists("/a"),
				preferences.ignoreLists("/b"),
			]).toEqual(["leftOut", "applied"]);
		});

		it("apply again at the next launch", async () => {
			DiffPreferences.defaults().leaveIgnoreListsOut("/a");

			const relaunched = await DiffPreferences.load();

			expect(relaunched.ignoreLists("/a")).toBe("applied");
		});
	});
});
