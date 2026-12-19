import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { columnFloors } from "./column-widths.js";
import { type MachineMemory, NO_MACHINES } from "./machine-groups.js";
import {
	EVERYTHING_VISIBLE,
	toggleRef,
	toggleStash,
} from "./ref-visibility.js";
import type { ClosedGroup, TabGroup } from "./tab-groups.js";
import type { PersistedTab, TabInfo } from "./tab-types.js";
import { createTabId } from "./tab-types.js";

// Map-backed fake of the prefs_get/prefs_set Tauri commands, dispatched by
// command name so an unrelated invoke can never satisfy a prefs call.
const backingStore = new Map<string, unknown>();

vi.mock("./invoke.js", () => ({
	safeInvoke: vi.fn((cmd: string, args?: Record<string, unknown>) => {
		if (cmd === "prefs_get") {
			return Promise.resolve(backingStore.get(args?.key as string) ?? null);
		}
		if (cmd === "prefs_set") {
			backingStore.set(args?.key as string, args?.value);
			return Promise.resolve(undefined);
		}
		if (cmd === "prefs_open_tabs") {
			return Promise.resolve({
				writer: 1,
				tabs: backingStore.get("open_tabs") ?? null,
				tabGroups: backingStore.get("tab_groups") ?? null,
				activeTabId: backingStore.get("active_tab_id") ?? null,
			});
		}
		if (cmd === "prefs_set_tabs") {
			backingStore.set("open_tabs", args?.tabs);
			backingStore.set("tab_groups", args?.tabGroups);
			backingStore.set("active_tab_id", args?.activeTabId);
			return Promise.resolve(undefined);
		}
		return Promise.reject({
			code: "unmocked_command",
			message: `unmocked command: ${cmd}`,
		});
	}),
}));

const { safeInvoke } = await import("./invoke.js");

// Import store functions after mocking so store.ts binds the mocked safeInvoke
const {
	addRecentRepo,
	getRecentRepos,
	removeRecentRepo,
	getZoomLevel,
	setZoomLevel,
	getReviewThreadsHidden,
	setReviewThreadsHidden,
	getHiddenFoldersShown,
	setHiddenFoldersShown,
	getDiffContextLines,
	setDiffContextLines,
	getDiffIgnoreWhitespace,
	setDiffIgnoreWhitespace,
	getDiffLineCredit,
	setDiffLineCredit,
	getBlameOptions,
	setBlameOptions,
	getDiffContentMode,
	setDiffContentMode,
	getDiffLayoutMode,
	setDiffLayoutMode,
	getCommitDraft,
	setCommitDraft,
	clearCommitDraft,
	copyLegacyUserWidthsOnce,
	loadUserWidths,
	saveUserWidths,
	getColumnVisibility,
	setColumnVisibility,
	getRefVisibility,
	setRefVisibility,
	openTabSession,
} = await import("./store.js");

describe("tab types and helpers", () => {
	it("createTabId returns UUID v4 format", () => {
		const id = createTabId();
		expect(id).toMatch(
			/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i,
		);
	});

	it("createTabId returns unique values", () => {
		const ids = new Set(Array.from({ length: 100 }, () => createTabId()));
		expect(ids.size).toBe(100);
	});

	it("TabInfo accepts valid object", () => {
		const tab: TabInfo = {
			id: "abc",
			repoPath: null,
			repoName: "New Tab",
			dirty: false,
		};
		expect(tab.id).toBe("abc");
		expect(tab.repoPath).toBeNull();
		expect(tab.repoName).toBe("New Tab");
		expect(tab.dirty).toBe(false);
	});

	it("PersistedTab is a subset of TabInfo", () => {
		const tab: TabInfo = {
			id: "123",
			repoPath: "/path/to/repo",
			repoName: "repo",
			dirty: true,
		};
		const persisted: PersistedTab = {
			id: tab.id,
			repoPath: tab.repoPath,
			repoName: tab.repoName,
		};
		expect(persisted.id).toBe(tab.id);
		expect(persisted.repoPath).toBe(tab.repoPath);
		expect(persisted.repoName).toBe(tab.repoName);
		// PersistedTab should not have 'dirty' — compile-time check, but runtime verify absence
		expect("dirty" in persisted).toBe(false);
	});
});

// Holds the next pref write until the returned release is called, so a test
// can make a second call while the first is still in flight. Reads pass
// through, so a read that does not wait its turn sees the store as it was.
function holdNextPrefWrite(): () => void {
	let release = () => {};
	const held = new Promise<void>((resolve) => {
		release = resolve;
	});
	const invoke = vi.mocked(safeInvoke);
	const direct = invoke.getMockImplementation();
	let holding = true;
	invoke.mockImplementation(async (cmd, args) => {
		if (holding && cmd === "prefs_set") {
			holding = false;
			await held;
		}
		return direct?.(cmd, args);
	});

	return () => {
		if (direct) invoke.mockImplementation(direct);
		release();
	};
}

function failNextPrefWriteTo(key: string): void {
	const invoke = vi.mocked(safeInvoke);
	const direct = invoke.getMockImplementation();
	invoke.mockImplementation(async (cmd, args) => {
		if (cmd === "prefs_set" && (args as { key: string }).key === key) {
			if (direct) invoke.mockImplementation(direct);
			throw new Error("disk full");
		}
		return direct?.(cmd, args);
	});
}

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
describe("store", () => {
	beforeEach(() => {
		backingStore.clear();
	});

	describe("recent repos", () => {
		it("getRecentRepos returns empty array when store is empty", async () => {
			const repos = await getRecentRepos();
			expect(repos).toEqual([]);
		});

		it("addRecentRepo adds a repo and getRecentRepos returns it", async () => {
			await addRecentRepo({ name: "myrepo", path: "/path/to/repo" });
			const repos = await getRecentRepos();
			expect(repos).toEqual([{ name: "myrepo", path: "/path/to/repo" }]);
		});

		it("addRecentRepo moves duplicate repo to front", async () => {
			await addRecentRepo({ name: "A", path: "/a" });
			await addRecentRepo({ name: "B", path: "/b" });
			await addRecentRepo({ name: "A", path: "/a" });
			const repos = await getRecentRepos();
			expect(repos).toEqual([
				{ name: "A", path: "/a" },
				{ name: "B", path: "/b" },
			]);
		});

		it("addRecentRepo keeps every entry (no cap) so the picker can list full history", async () => {
			for (let i = 0; i < 25; i++) {
				await addRecentRepo({ name: `repo${i}`, path: `/path/${i}` });
			}
			const repos = await getRecentRepos();
			expect(repos).toHaveLength(25);
			// Most recently added is at the front, very first add is still at the back.
			expect(repos[0]).toEqual({ name: "repo24", path: "/path/24" });
			expect(repos[repos.length - 1]).toEqual({
				name: "repo0",
				path: "/path/0",
			});
		});

		it("removeRecentRepo removes matching path", async () => {
			await addRecentRepo({ name: "A", path: "/a" });
			await addRecentRepo({ name: "B", path: "/b" });
			await removeRecentRepo("/a");
			const repos = await getRecentRepos();
			expect(repos).toEqual([{ name: "B", path: "/b" }]);
		});
	});

	describe("zoom level", () => {
		it("getZoomLevel returns 1 when store is empty (default)", async () => {
			const level = await getZoomLevel();
			expect(level).toBe(1);
		});

		it("setZoomLevel persists and getZoomLevel retrieves it", async () => {
			await setZoomLevel(1.5);
			const level = await getZoomLevel();
			expect(level).toBe(1.5);
		});
	});

	describe("hidden folders shown", () => {
		it("hides them when the preference is absent", async () => {
			expect(await getHiddenFoldersShown()).toBe(false);
		});

		it.each([true, false])("persists shown as %s", async (shown) => {
			await setHiddenFoldersShown(shown);

			expect(await getHiddenFoldersShown()).toBe(shown);
		});
	});

	describe("review threads hidden", () => {
		it("shows threads when the preference is absent", async () => {
			expect(await getReviewThreadsHidden()).toBe(false);
		});

		it.each([true, false])("persists hidden as %s", async (hidden) => {
			await setReviewThreadsHidden(hidden);

			expect(await getReviewThreadsHidden()).toBe(hidden);
		});

		it.each(["done", "legacy-toggle"])(
			"shows threads for the old stored value %s",
			async (stored) => {
				backingStore.set("review_filter", stored);

				expect(await getReviewThreadsHidden()).toBe(false);
			},
		);
	});

	describe("diff preferences", () => {
		it("getDiffContextLines returns 3 when store is empty (default)", async () => {
			const lines = await getDiffContextLines();
			expect(lines).toBe(3);
		});

		it.each([0.5, -1, "5", 2 ** 32])(
			"falls back to three lines for invalid saved context %s",
			async (value) => {
				backingStore.set("diff_context_lines", value);
				expect(await getDiffContextLines()).toBe(3);
			},
		);

		it("setDiffContextLines persists and getDiffContextLines retrieves it", async () => {
			await setDiffContextLines(5);
			const lines = await getDiffContextLines();
			expect(lines).toBe(5);
		});

		it("getDiffIgnoreWhitespace returns false when store is empty (default)", async () => {
			const ignore = await getDiffIgnoreWhitespace();
			expect(ignore).toBe(false);
		});

		it("setDiffIgnoreWhitespace persists and getDiffIgnoreWhitespace retrieves it", async () => {
			await setDiffIgnoreWhitespace(true);
			const ignore = await getDiffIgnoreWhitespace();
			expect(ignore).toBe(true);
		});
	});

	describe("line credit shown", () => {
		it("shows the credit when the preference is absent", async () => {
			expect(await getDiffLineCredit()).toBe(true);
		});

		it.each([true, false])("persists shown as %s", async (shown) => {
			await setDiffLineCredit(shown);

			expect(await getDiffLineCredit()).toBe(shown);
		});
	});

	describe("blame options", () => {
		it("holds none before the reader sets any", async () => {
			expect(await getBlameOptions()).toEqual({});
		});

		it("keeps each repository's options", async () => {
			const options = {
				"/a": {
					ignoreLists: { configured: false, root: false },
					detection: { ignoreWhitespace: true, moves: false, copies: false },
				},
				"/b": {
					ignoreLists: { configured: true, root: true },
					detection: { ignoreWhitespace: false, moves: true, copies: true },
				},
			};

			await setBlameOptions(options);

			expect(await getBlameOptions()).toEqual(options);
		});
	});

	describe("diff content/layout mode", () => {
		it("getDiffContentMode returns 'hunk' when store is empty (default)", async () => {
			const mode = await getDiffContentMode();
			expect(mode).toBe("hunk");
		});

		it("setDiffContentMode persists and getDiffContentMode retrieves it", async () => {
			await setDiffContentMode("full");
			const mode = await getDiffContentMode();
			expect(mode).toBe("full");
		});

		it("getDiffLayoutMode returns 'inline' when store is empty (default)", async () => {
			const mode = await getDiffLayoutMode();
			expect(mode).toBe("inline");
		});

		it("setDiffLayoutMode persists and getDiffLayoutMode retrieves it", async () => {
			await setDiffLayoutMode("split");
			const mode = await getDiffLayoutMode();
			expect(mode).toBe("split");
		});

		it("getDiffContentMode migrates from legacy 'full' ViewMode key", async () => {
			backingStore.set("diff_view_mode", "full");
			const mode = await getDiffContentMode();
			expect(mode).toBe("full");
		});

		it("getDiffLayoutMode migrates from legacy 'split' ViewMode key", async () => {
			backingStore.set("diff_view_mode", "split");
			const mode = await getDiffLayoutMode();
			expect(mode).toBe("split");
		});

		it("new keys take priority over legacy key", async () => {
			backingStore.set("diff_view_mode", "split");
			backingStore.set("diff_content_mode", "full");
			backingStore.set("diff_layout_mode", "inline");
			expect(await getDiffContentMode()).toBe("full");
			expect(await getDiffLayoutMode()).toBe("inline");
		});
	});

	describe("commit drafts", () => {
		it("getCommitDraft returns null for an unknown path", async () => {
			const draft = await getCommitDraft("/unknown");
			expect(draft).toBeNull();
		});

		it("setCommitDraft persists and getCommitDraft round-trips it", async () => {
			await setCommitDraft("/repo", { subject: "summary", body: "details" });
			const draft = await getCommitDraft("/repo");
			expect(draft).toEqual({ subject: "summary", body: "details" });
		});

		it("setCommitDraft keeps drafts for other paths", async () => {
			await setCommitDraft("/a", { subject: "a-sub", body: "a-body" });
			await setCommitDraft("/b", { subject: "b-sub", body: "b-body" });
			expect(await getCommitDraft("/a")).toEqual({
				subject: "a-sub",
				body: "a-body",
			});
			expect(await getCommitDraft("/b")).toEqual({
				subject: "b-sub",
				body: "b-body",
			});
		});

		it("clearCommitDraft removes the entry", async () => {
			await setCommitDraft("/repo", { subject: "summary", body: "details" });
			await clearCommitDraft("/repo");
			expect(await getCommitDraft("/repo")).toBeNull();
		});

		it("clearCommitDraft leaves other entries intact", async () => {
			await setCommitDraft("/a", { subject: "a-sub", body: "a-body" });
			await setCommitDraft("/b", { subject: "b-sub", body: "b-body" });
			await clearCommitDraft("/a");
			expect(await getCommitDraft("/a")).toBeNull();
			expect(await getCommitDraft("/b")).toEqual({
				subject: "b-sub",
				body: "b-body",
			});
		});

		it("clearCommitDraft is a no-op for an unknown path", async () => {
			await clearCommitDraft("/nope");
			expect(await getCommitDraft("/nope")).toBeNull();
		});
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
			const release = holdNextPrefWrite();

			const first = saveUserWidths("/repo/a", { author: 213 });
			const second = saveUserWidths("/repo/a", {});
			release();
			await Promise.all([first, second]);

			expect(await loadUserWidths("/repo/a", floors)).toEqual({});
		});

		it("keeps both of two saves for different repositories made together", async () => {
			const release = holdNextPrefWrite();

			const first = saveUserWidths("/repo/a", { author: 213 });
			const second = saveUserWidths("/repo/b", { ref: 180 });
			release();
			await Promise.all([first, second]);

			expect(await loadUserWidths("/repo/a", floors)).toEqual({ author: 213 });
			expect(await loadUserWidths("/repo/b", floors)).toEqual({ ref: 180 });
		});

		// A drag's save still in flight when the graph remounts, as it does when
		// a diff closes, must be what the remount reads.
		it("reads a save made before it once that save has landed", async () => {
			const release = holdNextPrefWrite();

			const saved = saveUserWidths("/repo/a", { author: 213 });
			const loaded = loadUserWidths("/repo/a", floors);
			release();
			await saved;

			expect(await loaded).toEqual({ author: 213 });
		});

		describe("when a stored entry is not a record of widths", () => {
			it.each(notARecord)(
				"leaves every column to its fit for %s",
				async (_name, value) => {
					backingStore.set("column_user_widths:/repo/a", value);

					expect(await loadUserWidths("/repo/a", floors)).toEqual({});
				},
			);
		});

		describe("when a stored width is not usable", () => {
			it.each(unusableWidths)(
				"leaves the column to its fit for %s",
				async (_name, value) => {
					backingStore.set("column_user_widths:/repo/a", {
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
			backingStore.set("column_user_widths:/repo/a", {
				ref: 200,
				message: 300,
				nonsense: 40,
			});

			expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
		});

		it("rounds a stored width and holds it to the column's floor", async () => {
			backingStore.set("column_user_widths:/repo/a", {
				ref: 200.6,
				author: 1,
			});

			expect(await loadUserWidths("/repo/a", floors)).toEqual({
				ref: 201,
				author: floors.author,
			});
		});

		describe("stored for every repository before they were per repository", () => {
			function knownRepositories(recent: string[], open: (string | null)[]) {
				backingStore.set(
					"recent_repos",
					recent.map((path) => ({ name: path, path })),
				);
				backingStore.set(
					"open_tabs",
					open.map((repoPath) => ({
						id: createTabId(),
						repoPath,
						repoName: "",
					})),
				);
			}

			it("gives every recent repository the columns the user resized", async () => {
				backingStore.set("column_widths", { ref: 200, graph: 56, author: 90 });
				backingStore.set("resized_columns", ["ref", "graph"]);
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
					graph: 56,
				});
			});

			it("gives every repository open in a tab the columns the user resized", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories([], ["/repo/a", null]);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
			});

			it("copies nothing later once a launch found none to copy", async () => {
				knownRepositories(["/repo/a"], []);
				await copyLegacyUserWidthsOnce();

				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			});

			it("leaves a repository it does not know to its fits", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], ["/repo/a"]);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/b", floors)).toEqual({});
			});

			it("leaves a repository's own widths as they were", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);
				await saveUserWidths("/repo/a", { author: 213 });

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					author: 213,
				});
			});

			it("leaves a repository whose widths were all handed back to its fits", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);
				await saveUserWidths("/repo/a", {});

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			});

			it.each(notARecord)(
				"gives a repository whose own entry is %s the columns the user resized",
				async (_name, value) => {
					backingStore.set("column_widths", { ref: 200 });
					backingStore.set("resized_columns", ["ref"]);
					knownRepositories(["/repo/a"], []);
					backingStore.set("column_user_widths:/repo/a", value);

					await copyLegacyUserWidthsOnce();

					expect(await loadUserWidths("/repo/a", floors)).toEqual({
						ref: 200,
					});
				},
			);

			it("leaves the widths stored for every repository in the file", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(backingStore.get("column_widths")).toEqual({ ref: 200 });
				expect(backingStore.get("resized_columns")).toEqual(["ref"]);
			});

			it("is read by a load asked for while it runs", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a"], []);
				const release = holdNextPrefWrite();

				const copied = copyLegacyUserWidthsOnce();
				const loaded = loadUserWidths("/repo/a", floors);
				release();
				await copied;

				expect(await loaded).toEqual({ ref: 200 });
			});

			it("copies them on the next launch when a write failed", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				knownRepositories(["/repo/a", "/repo/b"], []);
				failNextPrefWriteTo("column_user_widths:/repo/b");
				await expect(copyLegacyUserWidthsOnce()).rejects.toThrow();

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/b", floors)).toEqual({ ref: 200 });
			});

			describe("on a later launch", () => {
				beforeEach(async () => {
					backingStore.set("column_widths", { ref: 200 });
					backingStore.set("resized_columns", ["ref"]);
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
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref", "diff"]);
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
					backingStore.set("column_widths", { ref: 200, author: value });
					backingStore.set("resized_columns", ["ref", "author"]);
					knownRepositories(["/repo/a"], []);

					await copyLegacyUserWidthsOnce();

					expect(await loadUserWidths("/repo/a", floors)).toEqual({
						ref: 200,
						author: 60,
					});
				},
			);

			it("holds a resized column narrower than a pixel to its floor", async () => {
				backingStore.set("column_widths", { ref: 200, author: 0.4 });
				backingStore.set("resized_columns", ["ref", "author"]);
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
					author: floors.author,
				});
			});

			it("drops a resized name that is not a sized column", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref", "message", "nonsense", 7]);
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
			});

			it("finds none when the resized set is not a list", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", { ref: true });
				knownRepositories(["/repo/a"], []);

				await copyLegacyUserWidthsOnce();

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			});

			it("skips a recent repository with no path", async () => {
				backingStore.set("column_widths", { ref: 200 });
				backingStore.set("resized_columns", ["ref"]);
				backingStore.set("recent_repos", [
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

	describe("column visibility", () => {
		it("getColumnVisibility fills a default for a key missing from a legacy persisted object", async () => {
			backingStore.set("column_visibility", {
				ref: true,
				graph: true,
				message: true,
				author: false,
				date: true,
				sha: true,
			});

			const visibility = await getColumnVisibility();

			expect(visibility.diff).toBe(true); // new key defaults visible…
			expect(visibility.author).toBe(false); // …without clobbering persisted values
		});

		it("round-trips persisted visibility including the diff key", async () => {
			await setColumnVisibility({
				ref: true,
				graph: true,
				message: true,
				diff: false,
				author: true,
				date: true,
				sha: true,
			});
			expect((await getColumnVisibility()).diff).toBe(false);
		});

		it("shows Message whatever was stored, since no control can bring it back", async () => {
			backingStore.set("column_visibility", {
				ref: true,
				graph: true,
				message: false,
				diff: true,
				author: true,
				date: true,
				sha: true,
			});

			expect((await getColumnVisibility()).message).toBe(true);
		});
	});
});

describe("ref visibility", () => {
	beforeEach(() => {
		backingStore.clear();
	});

	it("a repository with nothing stored has everything visible", async () => {
		expect(await getRefVisibility("/repo")).toEqual(EVERYTHING_VISIBLE);
	});

	// Acceptance #7: closing and reopening the repository restores the same hidden set.
	it("returns what was stored for that repository", async () => {
		const hidden = toggleRef(EVERYTHING_VISIBLE, {
			name: "refs/remotes/origin/topic",
			short_name: "origin/topic",
			ref_type: "RemoteBranch",
			is_head: false,
			color_index: 0,
		});

		await setRefVisibility("/repo", hidden);

		expect(await getRefVisibility("/repo")).toEqual(hidden);
	});

	it("keys the hidden set per repository", async () => {
		const hidden = toggleStash(EVERYTHING_VISIBLE, "abc123");
		await setRefVisibility("/one", hidden);

		expect(await getRefVisibility("/two")).toEqual(EVERYTHING_VISIBLE);
		expect(await getRefVisibility("/one")).toEqual(hidden);
	});

	it("keeps both repositories' hidden sets when saves overlap", async () => {
		const first = toggleStash(EVERYTHING_VISIBLE, "abc123");
		const second = toggleStash(EVERYTHING_VISIBLE, "def456");

		await Promise.all([
			setRefVisibility("/one", first),
			setRefVisibility("/two", second),
		]);

		expect(await getRefVisibility("/one")).toEqual(first);
		expect(await getRefVisibility("/two")).toEqual(second);
	});

	it("waits for the same repository's pending save before returning its visibility", async () => {
		const hidden = toggleStash(EVERYTHING_VISIBLE, "abc123");
		const release = holdNextPrefWrite();
		const saving = setRefVisibility("/one", hidden);
		let restored: typeof hidden | undefined;
		const reading = getRefVisibility("/one").then((value) => {
			restored = value;
		});

		try {
			await setImmediate();
			expect(restored).toBeUndefined();
		} finally {
			release();
			await saving;
			await reading;
		}

		expect(restored).toEqual(hidden);
	});

	it("fills a missing field from older settings and preserves that repository on save", async () => {
		const legacy = { hiddenRefs: ["refs/heads/legacy"] };
		backingStore.set("ref_visibility", { "/legacy": legacy });

		await setRefVisibility("/new", toggleStash(EVERYTHING_VISIBLE, "abc123"));

		expect(await getRefVisibility("/legacy")).toEqual({
			...legacy,
			hiddenStashes: [],
		});
	});

	it("allows a later visibility save after a write fails", async () => {
		const hidden = toggleStash(EVERYTHING_VISIBLE, "abc123");
		failNextPrefWriteTo("ref_visibility");

		await expect(setRefVisibility("/one", hidden)).rejects.toThrow("disk full");
		await setRefVisibility("/one", hidden);

		expect(await getRefVisibility("/one")).toEqual(hidden);
	});
});

describe("openTabSession", () => {
	const atlas = { id: "atlas", repoPath: "/atlas", repoName: "atlas" };
	const work: TabGroup = {
		id: "work",
		name: "Work",
		color: 3,
		folded: true,
		members: ["atlas"],
	};

	beforeEach(() => {
		backingStore.clear();
	});

	const delta: MachineMemory = {
		groups: [{ machine: "delta", group: "work", color: 3 }],
		ungrouped: ["echo"],
		placed: ["tailnet://delta/home/me/api"],
	};

	const beta = { id: "beta", repoPath: "/beta", repoName: "beta" };
	const done: ClosedGroup<PersistedTab> = {
		id: "done",
		name: "Done",
		color: 5,
		after: "atlas",
		tabs: [beta],
	};

	it("restores the groups saved with the tabs", async () => {
		const saved = await openTabSession();
		await saved.save({
			tabs: [atlas],
			groups: [work],
			closed: [done],
			machines: delta,
			activeTabId: "atlas",
		});

		const session = await openTabSession();

		expect(session).toMatchObject({
			groups: [work],
			closed: [done],
			machines: delta,
		});
	});

	describe("when a newer version saved more beside the groups", () => {
		it("keeps it through a save", async () => {
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [work], byMachine: true });

			const session = await openTabSession();
			await session.save({
				tabs: [atlas],
				groups: [],
				closed: [],
				machines: NO_MACHINES,
				activeTabId: "atlas",
			});

			expect(backingStore.get("tab_groups")).toEqual({
				groups: [],
				closed: [],
				machines: NO_MACHINES,
				byMachine: true,
			});
		});
	});

	it("saves the closed groups it is given over the ones it read", async () => {
		backingStore.set("open_tabs", [atlas]);
		backingStore.set("tab_groups", { groups: [], closed: [done] });

		const session = await openTabSession();
		await session.save({
			tabs: [atlas],
			groups: [],
			closed: [],
			machines: NO_MACHINES,
			activeTabId: "atlas",
		});

		expect(backingStore.get("tab_groups")).toEqual({
			groups: [],
			closed: [],
			machines: NO_MACHINES,
		});
	});

	describe("when the file was written before groups", () => {
		it("restores every tab ungrouped", async () => {
			backingStore.set("open_tabs", [atlas]);

			const session = await openTabSession();

			expect(session).toMatchObject({ tabs: [atlas], groups: [], closed: [] });
		});
	});

	describe("when the file was written before machine groups", () => {
		it("says no machine was remembered, so the tabs gather", async () => {
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [work], closed: [] });

			const session = await openTabSession();

			expect(session.machines).toBeUndefined();
		});
	});

	describe("when a remembered machine will not read", () => {
		const [kept] = delta.groups;

		it.each([
			{ flaw: "a color past the eight lanes", entry: { ...kept, color: 8 } },
			{ flaw: "no machine", entry: { ...kept, machine: undefined } },
			{ flaw: "an empty machine", entry: { ...kept, machine: "" } },
			{ flaw: "a group that is not an id", entry: { ...kept, group: 1 } },
		])("forgets the machine with $flaw", async ({ entry }) => {
			backingStore.set("tab_groups", {
				machines: { ...delta, groups: [entry] },
			});

			const session = await openTabSession();

			expect(session.machines).toEqual({ ...delta, groups: [] });
		});

		it("forgets a machine an earlier entry named", async () => {
			const again = { ...kept, group: "other", color: 6 };
			backingStore.set("tab_groups", {
				machines: { ...delta, groups: [kept, again] },
			});

			const session = await openTabSession();

			expect(session.machines?.groups).toEqual([kept]);
		});

		it("keeps only the machines and repositories that are names", async () => {
			backingStore.set("tab_groups", {
				machines: { groups: [], ungrouped: ["echo", 2], placed: [null, "/a"] },
			});

			const session = await openTabSession();

			expect(session.machines).toEqual({
				groups: [],
				ungrouped: ["echo"],
				placed: ["/a"],
			});
		});

		it("remembers no machine when the memory is not a record", async () => {
			backingStore.set("tab_groups", { machines: "delta" });

			const session = await openTabSession();

			expect(session.machines).toEqual(NO_MACHINES);
		});
	});

	describe("when a saved group will not read", () => {
		it.each([
			{ flaw: "a color past the eight lanes", group: { ...work, color: 8 } },
			{ flaw: "no name", group: { ...work, name: undefined } },
			{ flaw: "a member that is not an id", group: { ...work, members: [1] } },
			{ flaw: "an empty id", group: { ...work, id: "" } },
		])("drops the group with $flaw", async ({ group }) => {
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [group] });

			const session = await openTabSession();

			expect(session.groups).toEqual([]);
		});

		it("drops a group whose id an earlier group took", async () => {
			const copy = { ...work, name: "Copy", members: ["other"] };
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [work, copy] });

			const session = await openTabSession();

			expect(session.groups).toEqual([work]);
		});
	});

	describe("when a saved closed group will not read", () => {
		it.each([
			{ flaw: "a color past the eight lanes", group: { ...done, color: 8 } },
			{ flaw: "no name", group: { ...done, name: undefined } },
			{ flaw: "an anchor that is not an id", group: { ...done, after: 1 } },
			{ flaw: "no anchor", group: { ...done, after: undefined } },
			{ flaw: "tabs that are not a list", group: { ...done, tabs: beta } },
			{ flaw: "no tab that reads", group: { ...done, tabs: [{ id: 1 }] } },
			{ flaw: "an empty id", group: { ...done, id: "" } },
			{ flaw: "the id of an open group", group: { ...done, id: "work" } },
		])("drops the closed group with $flaw", async ({ group }) => {
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [work], closed: [group] });

			const session = await openTabSession();

			expect(session.closed).toEqual([]);
		});

		it("drops a closed group whose id an earlier closed group took", async () => {
			const copy = { ...done, name: "Copy" };
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [], closed: [done, copy] });

			const session = await openTabSession();

			expect(session.closed).toEqual([done]);
		});

		it("keeps the group without a tab that will not read", async () => {
			const flawed = { ...done, tabs: [{ id: "gone" }, beta] };
			backingStore.set("open_tabs", [atlas]);
			backingStore.set("tab_groups", { groups: [], closed: [flawed] });

			const session = await openTabSession();

			expect(session.closed).toEqual([done]);
		});
	});
});
