import { beforeEach, describe, expect, it, vi } from "vitest";
import { GIT_BLAME_OPTIONS } from "./blame-options.js";
import type { BlameOptions } from "./line-author.js";

const saved = vi.hoisted(() => new Map<string, unknown>());

vi.mock("@tauri-apps/api/core", () => ({
	invoke: (command: string, args: { key: string; value?: unknown }) => {
		if (command === "prefs_set") saved.set(args.key, args.value);
		return Promise.resolve(saved.get(args.key) ?? null);
	},
}));

const { DiffPreferences } = await import("./diff-preferences.svelte.js");

const WITHOUT_LISTS: BlameOptions = {
	ignoreLists: { configured: false, root: false },
	detection: GIT_BLAME_OPTIONS.detection,
};

describe("DiffPreferences", () => {
	beforeEach(() => {
		saved.clear();
	});

	describe("blame options", () => {
		it("are git's own in a repository the reader set none in", () => {
			expect(DiffPreferences.defaults().blameOptions("/a")).toEqual(
				GIT_BLAME_OPTIONS,
			);
		});

		it("change in the one repository they are set in", () => {
			const preferences = DiffPreferences.defaults();

			preferences.changeBlameOptions("/a", WITHOUT_LISTS);

			expect([
				preferences.blameOptions("/a"),
				preferences.blameOptions("/b"),
			]).toEqual([WITHOUT_LISTS, GIT_BLAME_OPTIONS]);
		});

		it("hold at the next launch", async () => {
			DiffPreferences.defaults().changeBlameOptions("/a", WITHOUT_LISTS);

			const relaunched = await DiffPreferences.load();

			expect(relaunched.blameOptions("/a")).toEqual(WITHOUT_LISTS);
		});
	});
});
