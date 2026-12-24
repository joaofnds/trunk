import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { createTabId } from "../tabs/tab-types.js";
import { columnFloors } from "./column-widths.js";
import {
	copyLegacyUserWidthsOnce,
	loadUserWidths,
	saveUserWidths,
} from "./saved-column-widths.js";

// Stored entries that are not a record of widths.
const notARecord = [
	["a number", 7],
	["a string", "wide"],
	["a list", [180]],
] as const;

// Stored widths nothing can be laid out with.
const unusableWidths = [
	["null", null],
	["a string", "120"],
	["NaN", Number.NaN],
	["negative", -40],
	["zero", 0],
] as const;

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("user widths", () => {
	const floors = columnFloors((text) => text.length * 7);

	it("finds none in a repository where nothing is stored", async () => {
		expect(await loadUserWidths("/repo/a", floors)).toEqual({});
	});

	it("returns what the user set in that repository", async () => {
		await saveUserWidths("/repo/a", { ref: 180, author: 213 });

		expect(await loadUserWidths("/repo/a", floors)).toEqual({
			ref: 180,
			author: 213,
		});
	});

	it("keeps each repository's widths to that repository", async () => {
		await saveUserWidths("/repo/a", { ref: 180 });

		expect(await loadUserWidths("/repo/b", floors)).toEqual({});
	});

	// A user width has no ceiling, so a stored one must not come back
	// narrower than the user left it, however wide that was.
	it("returns a wide stored width as it was stored", async () => {
		await saveUserWidths("/repo/a", { graph: 900 });

		expect((await loadUserWidths("/repo/a", floors)).graph).toBe(900);
	});

	// Each pref write is its own IPC call and nothing on the Rust side orders
	// them, so a save made second must still be the one that lands.
	it("lands saves for one repository in the order they were made", async () => {
		const write = preferences.holdNextWrite();

		const first = saveUserWidths("/repo/a", { author: 213 });
		const second = saveUserWidths("/repo/a", {});
		write.release();
		await Promise.all([first, second]);

		expect(await loadUserWidths("/repo/a", floors)).toEqual({});
	});

	it("keeps both of two saves for different repositories made together", async () => {
		const write = preferences.holdNextWrite();

		const first = saveUserWidths("/repo/a", { author: 213 });
		const second = saveUserWidths("/repo/b", { ref: 180 });
		write.release();
		await Promise.all([first, second]);

		expect(await loadUserWidths("/repo/a", floors)).toEqual({ author: 213 });
		expect(await loadUserWidths("/repo/b", floors)).toEqual({ ref: 180 });
	});

	// A drag's save still in flight when the graph remounts, as it does when
	// a diff closes, must be what the remount reads.
	it("reads a save made before it once that save has landed", async () => {
		const write = preferences.holdNextWrite();

		const saved = saveUserWidths("/repo/a", { author: 213 });
		const loaded = loadUserWidths("/repo/a", floors);
		write.release();
		await saved;

		expect(await loaded).toEqual({ author: 213 });
	});

	describe("when a stored entry is not a record of widths", () => {
		it.each(notARecord)(
			"leaves every column to its fit for %s",
			async (_name, value) => {
				preferences.saved.set("column_user_widths:/repo/a", value);

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			},
		);
	});

	describe("when a stored width is not usable", () => {
		it.each(unusableWidths)(
			"leaves the column to its fit for %s",
			async (_name, value) => {
				preferences.saved.set("column_user_widths:/repo/a", {
					ref: 200,
					author: value,
				});

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
				});
			},
		);
	});

	it("drops a stored name that is not a sized column", async () => {
		preferences.saved.set("column_user_widths:/repo/a", {
			ref: 200,
			message: 300,
			nonsense: 40,
		});

		expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
	});

	it("rounds a stored width and holds it to the column's floor", async () => {
		preferences.saved.set("column_user_widths:/repo/a", {
			ref: 200.6,
			author: 1,
		});

		expect(await loadUserWidths("/repo/a", floors)).toEqual({
			ref: 201,
			author: floors.author,
		});
	});

	describe("stored for every repository before they were per repository", () => {
		function knownRepositories(
			recent: readonly string[],
			open: readonly (string | null)[],
		) {
			preferences.saved.set(
				"recent_repos",
				recent.map((path) => ({ name: path, path })),
			);
			preferences.saved.set(
				"open_tabs",
				open.map((repoPath) => ({
					id: createTabId(),
					repoPath,
					repoName: "",
				})),
			);
		}

		it("gives every recent repository the columns the user resized", async () => {
			preferences.saved.set("column_widths", {
				ref: 200,
				graph: 56,
				author: 90,
			});
			preferences.saved.set("resized_columns", ["ref", "graph"]);
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({
				ref: 200,
				graph: 56,
			});
		});

		it("gives every repository open in a tab the columns the user resized", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories([], ["/repo/a", null]);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
		});

		it("copies nothing later once a launch found none to copy", async () => {
			knownRepositories(["/repo/a"], []);
			await copyLegacyUserWidthsOnce();

			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({});
		});

		it("leaves a repository it does not know to its fits", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a"], ["/repo/a"]);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/b", floors)).toEqual({});
		});

		it("leaves a repository's own widths as they were", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a"], []);
			await saveUserWidths("/repo/a", { author: 213 });

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({
				author: 213,
			});
		});

		it("leaves a repository whose widths were all handed back to its fits", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a"], []);
			await saveUserWidths("/repo/a", {});

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({});
		});

		it.each(notARecord)(
			"gives a repository whose own entry is %s the columns the user resized",
			async (_name, value) => {
				preferences.saved.set("column_widths", { ref: 200 });
				preferences.saved.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);
				preferences.saved.set("column_user_widths:/repo/a", value);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
				});
			},
		);

		it("leaves the widths stored for every repository in the file", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(preferences.saved.get("column_widths")).toEqual({ ref: 200 });
			expect(preferences.saved.get("resized_columns")).toEqual(["ref"]);
		});

		it("is read by a load asked for while it runs", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a"], []);
			const write = preferences.holdNextWrite();

			const copied = copyLegacyUserWidthsOnce();
			const loaded = loadUserWidths("/repo/a", floors);
			write.release();
			await copied;

			expect(await loaded).toEqual({ ref: 200 });
		});

		it("copies them on the next launch when a write failed", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			knownRepositories(["/repo/a", "/repo/b"], []);
			preferences.failNextWriteTo("column_user_widths:/repo/b");
			await expect(copyLegacyUserWidthsOnce()).rejects.toThrow();

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/b", floors)).toEqual({ ref: 200 });
		});

		describe("on a later launch", () => {
			beforeEach(async () => {
				preferences.saved.set("column_widths", { ref: 200 });
				preferences.saved.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);
				await copyLegacyUserWidthsOnce();
			});

			it("leaves a repository first opened since then to its fits", async () => {
				knownRepositories(["/repo/b", "/repo/a"], ["/repo/b"]);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/b", floors)).toEqual({});
			});

			// The one way out of a user width is a double-click, so a repository
			// whose last one was handed back must not get the old widths again.
			it("leaves a repository whose widths were all handed back to its fits", async () => {
				await saveUserWidths("/repo/a", {});

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			});
		});

		it("gives a resized column missing from the stored widths its default", async () => {
			// A user who persisted widths before the Diff column existed.
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref", "diff"]);
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({
				ref: 200,
				diff: 96,
			});
		});

		it.each(unusableWidths)(
			"gives a resized column its default for %s",
			async (_name, value) => {
				preferences.saved.set("column_widths", { ref: 200, author: value });
				preferences.saved.set("resized_columns", ["ref", "author"]);
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
					author: 60,
				});
			},
		);

		it("holds a resized column narrower than a pixel to its floor", async () => {
			preferences.saved.set("column_widths", { ref: 200, author: 0.4 });
			preferences.saved.set("resized_columns", ["ref", "author"]);
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({
				ref: 200,
				author: floors.author,
			});
		});

		it("drops a resized name that is not a sized column", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", [
				"ref",
				"message",
				"nonsense",
				7,
			]);
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
		});

		it("finds none when the resized set is not a list", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", { ref: true });
			knownRepositories(["/repo/a"], []);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({});
		});

		it("skips a recent repository with no path", async () => {
			preferences.saved.set("column_widths", { ref: 200 });
			preferences.saved.set("resized_columns", ["ref"]);
			preferences.saved.set("recent_repos", [
				{ name: "a" },
				7,
				null,
				{ path: "/repo/a" },
			]);

			await copyLegacyUserWidthsOnce();

			expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
		});
	});
});
