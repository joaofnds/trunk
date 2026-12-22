import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import {
	recordReveals,
	restoreReveals,
} from "../__tests__/helpers/reveal-recorder.js";
import type {
	HistoryScope,
	LineSpan,
	Pressed,
	PressStart,
	PressStep,
} from "../lib/file-history.js";
import {
	FileHistoryVisit,
	type PressTarget,
} from "../lib/file-history-visit.svelte.js";
import type { ShownLines } from "../lib/shown-file.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/retry.ts" };
const NEWEST = aFileChange(TIP, { summary: "Retry with jitter" });
const RENAME = aFileChange("5eed000000000000000000000000000000000000", {
	summary: "Name the module for what it does",
	authorName: "Bo Chen",
	change: { kind: "renamed", oldPath: "src/backoff.ts", edited: false },
});
const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	summary: "Back off before retrying",
	path: "src/backoff.ts",
	change: { kind: "added" },
});

describe("FileHistoryPanel", () => {
	const histories = new FakeFileHistories();
	let revealed: readonly Element[] = [];

	beforeEach(() => {
		vi.mocked(writeText).mockClear();
		onshowcommit.mockClear();
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
		revealed = recordReveals();
	});

	afterEach(() => {
		restoreReveals();
	});

	const onshowcommit = vi.fn();

	async function opened(): Promise<FileHistoryVisit> {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		render(FileHistoryPanel, { visit, onshowcommit });
		return visit;
	}

	function changes(): HTMLElement {
		return screen.getByRole("listbox", { name: "Versions of src/retry.ts" });
	}

	it("lists each change with its subject and author", async () => {
		await opened();

		const newest = within(changes()).getAllByRole("option")[0];

		expect(newest).toHaveTextContent("Retry with jitter");
		expect(newest).toHaveTextContent("Ana Lima");
	});

	it("copies a change's full SHA without choosing its version", async () => {
		const visit = await opened();

		await fireEvent.click(
			screen.getByRole("button", { name: "Copy SHA 5eed000" }),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(RENAME.commit);
		expect(visit.version).toBeNull();
	});

	it("copies the full SHA of the commit the history starts from", async () => {
		await opened();

		await fireEvent.click(
			screen.getByRole("button", {
				name: "Copy SHA c0ffee0, where the history starts",
			}),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(TIP);
	});

	it("counts the version the reader reads among those listed", async () => {
		const visit = await opened();

		visit.show(RENAME);

		expect(await screen.findByText("Version 2 of 3")).toBeInTheDocument();
	});

	it("offers no Back or Forward between the versions read", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		visit.show(RENAME);

		expect(await screen.findByText("Version 2 of 3")).toBeInTheDocument();
		for (const name of ["Back", "Forward"])
			expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
	});

	it("announces the version the reader steps to", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		await fireEvent.keyDown(changes(), { key: "ArrowDown" });

		expect(
			await screen.findByText(
				"Name the module for what it does. src/retry.ts. Version 2 of 3.",
			),
		).toBeInTheDocument();
	});

	it("marks where the file's history begins once every change is read", async () => {
		await opened();

		expect(screen.getByText("Beginning of file history")).toBeInTheDocument();
	});

	it("leaves the beginning unmarked while older changes remain", async () => {
		histories.pageSize = 2;
		await opened();

		expect(screen.queryByText("Beginning of file history")).toBeNull();
	});

	it("names where a renamed file came from", async () => {
		await opened();

		const rename = within(changes()).getAllByRole("option")[1];

		expect(rename).toHaveTextContent("Renamed from src/backoff.ts");
	});

	it("names the path the file had before its rename only on the rename", async () => {
		await opened();

		const oldest = within(changes()).getAllByRole("option")[2];

		expect(oldest).not.toHaveTextContent("src/backoff.ts");
		expect(oldest).toHaveAttribute(
			"title",
			expect.stringMatching(/\nsrc\/backoff\.ts$/),
		);
	});

	it("shows the version of the change the reader presses", async () => {
		const visit = await opened();
		const rename = within(changes()).getAllByRole("option")[1];

		await fireEvent.click(rename);

		expect(visit.version?.commit).toBe(RENAME.commit);
		expect(rename).toHaveAttribute("aria-selected", "true");
	});

	it("steps to the older change with the down arrow", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		await fireEvent.keyDown(changes(), { key: "ArrowDown" });

		expect(visit.version?.commit).toBe(RENAME.commit);
	});

	describe("keeping the chosen version in view", () => {
		it("brings the version stepped to into view", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowDown" });

			await screen.findByText("Version 2 of 3");
			expect(revealed.at(-1)).toBe(within(changes()).getAllByRole("option")[1]);
		});

		it("brings a version chosen elsewhere into view", async () => {
			const visit = await opened();

			await visit.show(OLDEST);

			await screen.findByText("Version 3 of 3");
			expect(revealed.at(-1)).toBe(within(changes()).getAllByRole("option")[2]);
		});
	});

	describe("left and right arrows", () => {
		beforeEach(() => {
			histories.seedFiles(TIP, [
				aChangedFile("src/retry.test.ts"),
				aChangedFile("src/retry.ts"),
				aChangedFile("src/timer.ts"),
			]);
		});

		it("step to the next file the chosen version's commit changed", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowRight" });

			expect(visit.version?.path).toBe("src/timer.ts");
		});

		it("step to the previous one", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowLeft" });

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("keep the version chosen in the list", async () => {
			const visit = await opened();
			await visit.show(NEWEST);

			await fireEvent.keyDown(changes(), { key: "ArrowRight" });

			expect(within(changes()).getAllByRole("option")[0]).toHaveAttribute(
				"aria-selected",
				"true",
			);
		});
	});

	it("reads older changes on request", async () => {
		histories.pageSize = 2;
		await opened();

		await fireEvent.click(
			screen.getByRole("button", { name: "Show older changes" }),
		);

		expect(
			await within(changes()).findByText("Back off before retrying"),
		).toBeInTheDocument();
	});

	describe("show in graph", () => {
		it("shows the chosen version's commit on Enter", async () => {
			const visit = await opened();
			visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(onshowcommit).toHaveBeenCalledWith(RENAME.commit);
		});

		it("shows nothing on Enter before a version is chosen", async () => {
			await opened();

			await fireEvent.keyDown(changes(), { key: "Enter" });

			expect(onshowcommit).not.toHaveBeenCalled();
		});

		it("shows a version's commit on a double-click", async () => {
			await opened();

			await fireEvent.dblClick(within(changes()).getAllByRole("option")[2]);

			expect(onshowcommit).toHaveBeenCalledWith(OLDEST.commit);
		});
	});

	describe("Escape", () => {
		it("returns to the diff from the version the reader reads", async () => {
			const visit = await opened();
			visit.show(RENAME);

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.version).toBeNull();
		});

		it("closes the history while the reader reads the diff", async () => {
			const visit = await opened();

			await fireEvent.keyDown(changes(), { key: "Escape" });

			expect(visit.file).toBeNull();
		});
	});

	describe("finding a version", () => {
		beforeEach(() => {
			stubLayout({
				height: 120,
				measure: (el) =>
					el.matches(".finder-row-probe") ? { height: 30 } : undefined,
			});
		});

		afterEach(() => {
			restoreLayout();
		});

		async function finding(): Promise<FileHistoryVisit> {
			const visit = await opened();
			await fireEvent.click(
				screen.getByRole("button", { name: "Find a version" }),
			);
			return visit;
		}

		function search(): HTMLElement {
			return screen.getByRole("combobox", {
				name: "Search subjects, authors or SHA",
			});
		}

		function found(): string[] {
			return within(screen.getByRole("listbox", { name: "Matching versions" }))
				.getAllByRole("option")
				.map((option) => option.getAttribute("aria-label") ?? "");
		}

		it("opens from the history's bar, named for the file", async () => {
			await finding();

			expect(
				screen.getByRole("dialog", { name: "Find a version of retry.ts" }),
			).toBeInTheDocument();
		});

		it("opens with a slash on the versions", async () => {
			await opened();

			await fireEvent.keyDown(changes(), { key: "/" });

			expect(search()).toBeInTheDocument();
		});

		it("narrows the versions to those whose subject, author or SHA holds the query", async () => {
			await finding();

			await fireEvent.input(search(), { target: { value: "bo chen" } });

			expect(found()).toEqual([
				"Name the module for what it does, Bo Chen, 5eed000",
			]);
		});

		it("shows the version chosen", async () => {
			const visit = await finding();
			await fireEvent.input(search(), { target: { value: "back off" } });

			await fireEvent.keyDown(search(), { key: "Enter" });

			expect(visit.version?.commit).toBe(OLDEST.commit);
			expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
		});

		it("offers no older versions once every one is read", async () => {
			await finding();

			expect(
				screen.queryByRole("button", { name: "Search older versions" }),
			).not.toBeInTheDocument();
		});

		it("draws nothing below the versions once every one is read", async () => {
			await finding();

			expect(
				screen.getByRole("listbox", { name: "Matching versions" })
					.nextElementSibling,
			).toBeNull();
		});

		describe("while older versions remain", () => {
			beforeEach(() => {
				histories.pageSize = 2;
			});

			it("says how many versions it searched", async () => {
				await finding();

				expect(
					screen.getByText("Searched the 2 newest versions"),
				).toBeInTheDocument();
			});

			it("searches older versions on request", async () => {
				await finding();
				await fireEvent.input(search(), { target: { value: "back off" } });

				await fireEvent.click(
					screen.getByRole("button", { name: "Search older versions" }),
				);

				await screen.findByRole("listbox", { name: "Matching versions" });
				expect(found()).toEqual([
					"Back off before retrying, Ana Lima, decade0",
				]);
			});

			it("returns to the search once the oldest versions are read", async () => {
				await finding();
				const older = screen.getByRole("button", {
					name: "Search older versions",
				});
				older.focus();

				await fireEvent.click(older);

				await waitFor(() => expect(search()).toHaveFocus());
			});

			it("says why older versions could not be read", async () => {
				await finding();
				histories.failOn(RETRY, "git exited with status 128");

				await fireEvent.click(
					screen.getByRole("button", { name: "Search older versions" }),
				);

				expect(
					await within(
						screen.getByRole("dialog", { name: "Find a version of retry.ts" }),
					).findByRole("status"),
				).toHaveTextContent("git exited with status 128");
			});
		});
	});

	describe("choosing another file", () => {
		const README = { commit: TIP, path: "README.md" };

		beforeEach(() => {
			stubLayout({
				height: 120,
				measure: (el) =>
					el.matches(".finder-row-probe") ? { height: 30 } : undefined,
			});
			histories.seed(README, [aFileChange(TIP, { path: README.path })]);
			histories.seedFilesAt(TIP, [{ path: README.path }, { path: RETRY.path }]);
		});

		afterEach(() => {
			restoreLayout();
		});

		async function choosing(): Promise<FileHistoryVisit> {
			const visit = await opened();
			await fireEvent.click(
				screen.getByRole("button", {
					name: "retry.ts, choose another file at c0ffee0",
				}),
			);
			return visit;
		}

		function filter(): HTMLElement {
			return screen.getByRole("combobox", {
				name: "Filter files by name or path",
			});
		}

		async function offered(): Promise<string[]> {
			const files = await screen.findByRole("listbox", {
				name: "Files at c0ffee0",
			});
			return within(files)
				.getAllByRole("option")
				.map((option) => option.getAttribute("aria-label") ?? "");
		}

		it("names the file's whole path over what its name does", async () => {
			await opened();
			vi.useFakeTimers();
			try {
				const name = screen.getByRole("button", {
					name: "retry.ts, choose another file at c0ffee0",
				});

				name.dispatchEvent(new MouseEvent("mouseenter"));
				vi.advanceTimersByTime(SHOW_DELAY_MS);

				expect(document.querySelector(".tooltip-pop")?.textContent).toBe(
					"src/retry.ts\nChoose another file at c0ffee0",
				);
			} finally {
				document.querySelector(".tooltip-pop")?.remove();
				vi.useRealTimers();
			}
		});

		it("opens from the file's name, at the revision the history starts from", async () => {
			await choosing();

			expect(
				screen.getByRole("dialog", { name: "File history from c0ffee0" }),
			).toBeInTheDocument();
		});

		it("offers every file that revision holds, the listed one marked", async () => {
			await choosing();

			expect(await offered()).toEqual([
				"README.md",
				"src/retry.ts, current file",
			]);
		});

		it("narrows the files to those whose path holds the query", async () => {
			await choosing();
			await offered();

			await fireEvent.input(filter(), { target: { value: "readme" } });

			expect(await offered()).toEqual(["README.md"]);
		});

		it("lists the history of the file chosen", async () => {
			const visit = await choosing();
			await offered();

			await fireEvent.keyDown(filter(), { key: "Enter" });

			await waitFor(() => expect(visit.file).toEqual(README));
			expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
		});

		it("says it is reading the files", async () => {
			histories.holdFilesAt();

			await choosing();

			expect(
				within(
					screen.getByRole("dialog", { name: "File history from c0ffee0" }),
				).getByRole("status"),
			).toHaveTextContent("Reading the files…");
		});

		describe("when the files cannot be read", () => {
			beforeEach(() => {
				histories.failFilesAt(TIP, "object not found");
			});

			function palette(): HTMLElement {
				return screen.getByRole("dialog", {
					name: "File history from c0ffee0",
				});
			}

			it("says why", async () => {
				await choosing();

				expect(await within(palette()).findByRole("status")).toHaveTextContent(
					"object not found",
				);
			});

			it("reads them again on request", async () => {
				await choosing();
				const retry = await within(palette()).findByRole("button", {
					name: "Retry",
				});
				histories.reset();
				histories.seedFilesAt(TIP, [{ path: RETRY.path }]);

				await fireEvent.click(retry);

				expect(await offered()).toEqual(["src/retry.ts, current file"]);
			});
		});
	});

	describe("a history followed from another file", () => {
		const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };

		beforeEach(() => {
			histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
			histories.seedFiles(TIP, [
				aChangedFile(RETRY.path),
				aChangedFile(RETRY_TEST.path),
			]);
		});

		async function followed(): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile(RETRY_TEST.path);
			await visit.follow();
			render(FileHistoryPanel, { visit, onshowcommit });
			return visit;
		}

		it("offers no way back to the file it was followed from", async () => {
			const visit = await followed();

			expect(visit.file).toEqual(RETRY_TEST);
			expect(
				screen.queryByRole("button", { name: /^Back to/ }),
			).not.toBeInTheDocument();
		});
	});

	describe("a history of a run of the file's lines", () => {
		const RETRY_LINES = { ...RETRY, lines: { first: 12, last: 14 } };
		const WROTE = aFileChange(TIP, {
			summary: "Retry with jitter",
			lines: [
				{ number: 12, text: "const delay = backoff(attempt);", written: false },
				{ number: 13, text: "return retry(jitter(delay));", written: true },
			],
		});
		const REMOVED = aFileChange("5eed000000000000000000000000000000000000", {
			summary: "Drop the second log line",
			lines: [
				{ number: 12, text: "const delay = backoff(attempt);", written: false },
			],
		});

		async function openedOn(
			lines: LineSpan,
			changes = [WROTE, REMOVED],
		): Promise<void> {
			const scope = { ...RETRY, lines };
			histories.seed(scope, changes);
			const visit = new FileHistoryVisit({ histories });
			await visit.open(scope);
			render(FileHistoryPanel, { visit, onshowcommit });
		}

		function versions(): HTMLElement[] {
			return within(
				screen.getByRole("listbox", {
					name: "Versions of lines 12–14 of src/retry.ts",
				}),
			).getAllByRole("option");
		}

		it("names itself for the lines it follows", async () => {
			await openedOn(RETRY_LINES.lines);

			const pane = screen.getByRole("region", { name: "Line history" });

			expect(pane).toHaveTextContent("Lines 12–14");
		});

		it("names a single line on its own", async () => {
			await openedOn({ first: 12, last: 12 });

			const pane = screen.getByRole("region", { name: "Line history" });

			expect(pane).toHaveTextContent("Line 12");
		});

		it("shows the first of the lines each change wrote", async () => {
			await openedOn(RETRY_LINES.lines);

			const newest = versions()[0];

			expect(newest).toHaveTextContent("return retry(jitter(delay));");
			expect(newest).not.toHaveTextContent("backoff(attempt)");
		});

		it("numbers the first line a change wrote and counts the rest", async () => {
			const WROTE_TWO = aFileChange(TIP, {
				summary: "Retry with jitter",
				lines: [
					{ number: 13, text: "return retry(jitter(delay));", written: true },
					{ number: 14, text: "}", written: true },
				],
			});
			await openedOn(RETRY_LINES.lines, [WROTE_TWO]);

			const newest = versions()[0];

			expect(newest).toHaveTextContent("Line 13");
			expect(newest).toHaveTextContent("and 1 more line");
		});

		it("says a change that wrote none of the lines removed some", async () => {
			await openedOn(RETRY_LINES.lines);

			const removal = versions()[1];

			expect(removal).toHaveTextContent("Removed lines");
			expect(removal).not.toHaveTextContent("backoff(attempt)");
		});

		it("says nothing of the lines on a merge that took them from a parent", async () => {
			const merge = aFileChange(TIP, {
				summary: "Merge the retry work",
				lines: [],
			});
			await openedOn(RETRY_LINES.lines, [merge]);

			const joined = versions()[0];

			expect(joined).not.toHaveTextContent("Removed lines");
		});

		it("says it is reading the lines' history", async () => {
			histories.hold();
			const visit = new FileHistoryVisit({ histories });
			const reading = visit.open(RETRY_LINES);
			render(FileHistoryPanel, { visit, onshowcommit });

			const status = screen.getByRole("status");

			expect(status).toHaveTextContent("Reading the lines' history…");
			histories.release();
			await reading;
		});

		it("says when no commit changed the lines", async () => {
			await openedOn(RETRY_LINES.lines, []);

			expect(screen.getByRole("status")).toHaveTextContent(
				"No commit changed these lines.",
			);
		});

		it("marks where the lines' history begins once every change is read", async () => {
			await openedOn(RETRY_LINES.lines);

			expect(screen.getByText("Beginning of line history")).toBeInTheDocument();
		});

		it("closes as the line history", async () => {
			await openedOn(RETRY_LINES.lines);

			expect(
				screen.getByRole("button", { name: "Close line history" }),
			).toBeInTheDocument();
		});
	});

	describe("a press on lines a view shows", () => {
		const SHOWN: ShownLines = {
			side: { type: "workingTree" },
			path: "src/retry.ts",
			lines: { first: 12, last: 14 },
			shownId: null,
			ignoreWhitespace: false,
		};
		const LINES: PressTarget = { kind: "lines", shown: SHOWN };
		const UNSTAGED: PressStep = {
			change: "unstaged",
			unlisted: false,
			hunkCount: 1,
			hunks: [
				{
					oldStart: 13,
					oldLines: 1,
					newStart: 13,
					newLines: 1,
					removed: ["  return retry(delay);"],
					added: ["  return retry(jitter(delay));"],
				},
			],
		};
		const UNLISTED =
			"The staging panel does not list this change, because git ignores this file, skips it, or reads it as unchanged.";
		const AT_TIP = { ...RETRY, lines: { first: 12, last: 13 } };
		const MERGED = "5eed000000000000000000000000000000000000";
		const AT_MERGED = {
			commit: MERGED,
			path: "src/backoff.ts",
			lines: { first: 4, last: 6 },
		};

		/** A press that reached `starts`, each named by its branch where it
		 *  names one. */
		function pressedTo(
			starts: readonly HistoryScope[],
			steps: readonly PressStep[] = [UNSTAGED],
		): Pressed {
			return {
				status: "pressed",
				steps,
				starts: starts.map(
					({ commit, path, lines, branch = null }): PressStart => ({
						commit,
						path,
						lines: lines ?? null,
						branch,
					}),
				),
			};
		}

		async function pressed(target: PressTarget): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories });
			render(FileHistoryPanel, { visit, onshowcommit });
			await visit.press(target);
			return visit;
		}

		function uncommitted(): HTMLElement {
			return screen.getByRole("list", { name: "Not committed" });
		}

		function starts(): HTMLElement {
			return screen.getByRole("tablist", { name: "Where the history starts" });
		}

		it("lists the changes the lines passed above the versions", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			const versions = screen.getByRole("listbox", {
				name: "Versions of lines 12–13 of src/retry.ts",
			});
			expect(within(uncommitted()).getByRole("listitem")).toHaveTextContent(
				"Unstaged −Removed return retry(delay);+Added return retry(jitter(delay));",
			);
			expect(
				uncommitted().compareDocumentPosition(versions) &
					Node.DOCUMENT_POSITION_FOLLOWING,
			).toBeTruthy();
		});

		it("counts the lines of a hunk past those it shows", async () => {
			const [hunk] = UNSTAGED.hunks;
			histories.seedPress(
				SHOWN,
				pressedTo(
					[],
					[
						{
							...UNSTAGED,
							hunks: [
								{
									...hunk,
									oldLines: 250,
									removed: Array.from({ length: 200 }, (_, at) => `line ${at}`),
								},
							],
						},
					],
				),
			);

			await pressed(LINES);

			expect(uncommitted()).toHaveTextContent("and 245 more lines");
		});

		it("says when the staging panel leaves out a change the lines passed", async () => {
			histories.seedPress(
				SHOWN,
				pressedTo([AT_TIP], [{ ...UNSTAGED, unlisted: true }]),
			);
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			expect(within(uncommitted()).getByRole("listitem")).toHaveTextContent(
				UNLISTED,
			);
		});

		it("says nothing of the staging panel for a change it lists", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			expect(uncommitted()).not.toHaveTextContent(UNLISTED);
		});

		it("counts one line past those it shows as one", async () => {
			const [hunk] = UNSTAGED.hunks;
			histories.seedPress(
				SHOWN,
				pressedTo([], [{ ...UNSTAGED, hunks: [{ ...hunk, oldLines: 2 }] }]),
			);

			await pressed(LINES);

			expect(uncommitted()).toHaveTextContent("and 1 more line");
		});

		it("counts the hunks past those it shows", async () => {
			const [hunk] = UNSTAGED.hunks;
			histories.seedPress(
				SHOWN,
				pressedTo(
					[],
					[{ ...UNSTAGED, hunkCount: 5, hunks: [hunk, hunk, hunk, hunk] }],
				),
			);

			await pressed(LINES);

			expect(uncommitted()).toHaveTextContent("and 2 more hunks");
		});

		it("offers each commit the lines came from during a merge", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP, AT_MERGED], []));
			histories.seed(AT_MERGED, [OLDEST]);
			await pressed(LINES);

			await fireEvent.click(
				within(starts()).getByRole("tab", { name: "5eed000 backoff.ts" }),
			);

			expect(
				within(starts()).getByRole("tab", { name: "5eed000 backoff.ts" }),
			).toHaveAttribute("aria-selected", "true");
			expect(
				within(starts()).getByRole("tab", { name: "c0ffee0" }),
			).toHaveAttribute("aria-selected", "false");
			expect(
				await screen.findByText("Back off before retrying"),
			).toBeInTheDocument();
		});

		const BY_BRANCH = pressedTo(
			[
				{ ...AT_TIP, branch: "main" },
				{ commit: AT_MERGED.commit, path: RETRY.path, branch: "quiet" },
			],
			[],
		);

		it("names each side of the merge by its branch", async () => {
			histories.seedPress(SHOWN, BY_BRANCH);

			await pressed(LINES);

			expect(
				within(starts())
					.getAllByRole("tab")
					.map((tab) => tab.textContent?.trim()),
			).toEqual(["main", "quiet"]);
		});

		it("says what the chosen side's history follows", async () => {
			histories.seedPress(SHOWN, BY_BRANCH);
			histories.seed({ commit: AT_MERGED.commit, path: RETRY.path }, [OLDEST]);
			await pressed(LINES);

			await fireEvent.click(
				within(starts()).getByRole("tab", { name: "quiet" }),
			);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Whole file");
			expect(pane).not.toHaveTextContent("Lines 12–13");
		});

		it("names the lines its history follows at the commit the press reached", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await pressed(LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Lines 12–13");
			expect(pane).not.toHaveTextContent("Lines 12–14");
		});

		it("offers no choice where the lines came from one commit", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await pressed(LINES);

			expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
		});

		it("offers no choice once it lists a file the press did not reach", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP, AT_MERGED]));
			const visit = await pressed(LINES);

			await visit.chooseFile("src/other.ts");

			expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
		});

		it("names the file, unchosen, where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressed(LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("retry.ts");
			expect(pane).toHaveTextContent("Lines 12–14");
			expect(
				screen.queryByRole("button", { name: /choose another file/ }),
			).not.toBeInTheDocument();
		});

		it("lists no versions where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressed(LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"No commit holds these lines yet.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
			expect(
				screen.getByRole("button", { name: "Find a version" }),
			).toBeDisabled();
		});

		it("names no part of the file on a pressed file's history", async () => {
			histories.seedStarts(SHOWN, [RETRY]);

			await pressed({ kind: "file", shown: SHOWN });

			const pane = screen.getByRole("region", { name: "File history" });
			expect(within(pane).getAllByText("retry.ts").length).toBeGreaterThan(0);
			expect(pane).not.toHaveTextContent("Whole file");
		});

		it("says the file was never committed where nothing below its side was", async () => {
			await pressed({ kind: "file", shown: SHOWN });

			expect(
				screen.getByRole("region", { name: "File history" }),
			).toBeInTheDocument();
			expect(screen.getByRole("status")).toHaveTextContent(
				"Never committed. No commit holds this file yet.",
			);
		});

		it("says why git refused to follow the file's lines", async () => {
			histories.seedPress(SHOWN, { status: "refused", reason: "binary" });

			await pressed(LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"This file is binary, so it has no lines to credit.",
			);
			expect(
				screen.queryByRole("button", { name: "Retry" }),
			).not.toBeInTheDocument();
		});

		it("says why the press failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");

			await pressed(LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Following these lines ran past 30 seconds",
			);
		});

		it("presses again on request after a press that failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
			await pressed(LINES);
			histories.seedPress(SHOWN, pressedTo([]));

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(
				await screen.findByRole("list", { name: "Not committed" }),
			).toBeInTheDocument();
		});

		it("says it is reading while the press is under way", async () => {
			histories.hold();
			const visit = new FileHistoryVisit({ histories });
			render(FileHistoryPanel, { visit, onshowcommit });

			const pressing = visit.press(LINES);

			expect(await screen.findByRole("status")).toHaveTextContent(
				"Reading the lines' history…",
			);
			histories.release();
			await pressing;
		});

		it("hands the keys to the versions once the press lists them", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await pressed(LINES);

			expect(screen.getByRole("listbox")).toHaveFocus();
		});
	});

	describe("when the history cannot be read", () => {
		it("says why, and reads it again on request", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			render(FileHistoryPanel, { visit, onshowcommit });
			histories.reset();
			histories.seed(RETRY, [NEWEST]);

			expect(screen.getByRole("status")).toHaveTextContent(
				"git exited with status 128",
			);
			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(
				await within(changes()).findByText("Retry with jitter"),
			).toBeInTheDocument();
		});
	});
});
