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
import { aLineAuthor } from "../__tests__/helpers/fake-line-authors.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import {
	recordReveals,
	restoreReveals,
} from "../__tests__/helpers/reveal-recorder.js";
import {
	CHECKOUT,
	type CharacterHistory,
	type ChosenReading,
	type FollowedMatch,
	type PossibleMatch,
	type StopReason,
	type TextEdit,
	type TraceStop,
} from "../lib/character-history.js";
import type {
	CharacterScope,
	FileScope,
	HistoryScope,
	LineSpan,
	Pressed,
	PressStart,
	PressStep,
	Trail,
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

	it("offers no way back before the reader has read a second version", async () => {
		const visit = await opened();

		visit.show(NEWEST);

		expect(
			screen.queryByRole("button", { name: "Back" }),
		).not.toBeInTheDocument();
	});

	it("offers a way back once the reader has read a second version", async () => {
		const visit = await opened();
		visit.show(NEWEST);

		visit.show(RENAME);

		expect(await screen.findByRole("button", { name: "Back" })).toBeEnabled();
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

		describe("where no graph can show the commit", () => {
			it("leaves Enter alone", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				render(FileHistoryPanel, { visit });
				visit.show(RENAME);

				const unhandled = await fireEvent.keyDown(changes(), { key: "Enter" });

				expect(unhandled).toBe(true);
			});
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

		it("leads back to the file it was followed from", async () => {
			const visit = await followed();

			await fireEvent.click(
				screen.getByRole("button", { name: "Back to retry.ts c0ffee0" }),
			);

			expect(visit.file).toEqual(RETRY);
			expect(visit.version).toEqual({ ...RETRY, line: null });
		});

		it("offers no way back from a history opened on its own", async () => {
			await opened();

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

	describe("a history of text selected on one of the file's lines", () => {
		const LEO = "1e00000000000000000000000000000000000000";
		const MIA = "3a1a000000000000000000000000000000000000";
		const AT_RETRY_13: Trail = {
			versions: [{ kind: "start", ...RETRY }],
			lines: [
				{
					version: 0,
					line: 13,
					text: "const max = 2500;",
					fate: { kind: "at_start" },
				},
			],
			hunks: [],
			checkout: null,
		};
		const RETRY_TEXT: CharacterScope = {
			path: RETRY.path,
			pressed: {
				line: 13,
				text: "const max = 2500;",
				from: 12,
				to: 16,
				trail: AT_RETRY_13,
			},
		};
		const LEO_REPLACED: TextEdit = {
			kind: "edit",
			by: { ...aLineAuthor("Leo Park"), commit: LEO, sourceLine: 13 },
			line: "const max = 2500;",
			changes: [
				{
					wrote: { from: 12, to: 13 },
					earlier: {
						text: "1",
						line: 13,
						lineText: "const max = 1500;",
						from: 12,
					},
				},
			],
		};
		const MIA_WROTE: TextEdit = {
			kind: "edit",
			by: { ...aLineAuthor("Mia Rossi"), commit: MIA, sourceLine: 9 },
			line: "const max = 1500;",
			changes: [{ wrote: { from: 13, to: 16 }, earlier: null }],
		};
		const TRACED: CharacterHistory = {
			runs: [
				{ text: "2", origin: LEO_REPLACED },
				{ text: "500", origin: MIA_WROTE },
			],
			events: [LEO_REPLACED, MIA_WROTE],
		};
		const LEO_CHANGE = aFileChange(LEO, {
			summary: "Raise the retry cap",
			authorName: "Leo Park",
			lines: [{ number: 13, text: "const max = 2500;", written: true }],
		});
		const MIA_CHANGE = aFileChange(MIA, {
			summary: "Cap the retries",
			authorName: "Mia Rossi",
			lines: [{ number: 9, text: "const max = 1500;", written: true }],
		});

		async function tracing(
			trace = TRACED,
			changes = [LEO_CHANGE, MIA_CHANGE],
			scope: HistoryScope = RETRY_TEXT,
		): Promise<FileHistoryVisit> {
			histories.seed(scope, changes);
			histories.seedTrace(scope, trace);
			const visit = new FileHistoryVisit({ histories });
			await visit.open(scope);
			render(FileHistoryPanel, { visit, onshowcommit });
			return visit;
		}

		function versions(): HTMLElement[] {
			return within(
				screen.getByRole("listbox", {
					name: "Versions of “2500” on line 13 of src/retry.ts",
				}),
			).getAllByRole("option");
		}

		it("names itself for the characters it follows, on their line", async () => {
			await tracing();

			const pane = screen.getByRole("region", { name: "Character history" });

			expect(pane).toHaveTextContent("Line 13");
		});

		it("names no commit it starts from, since each character reaches its own", async () => {
			await tracing();

			expect(
				screen.queryByRole("button", { name: /where the history starts/ }),
			).not.toBeInTheDocument();
			expect(
				screen.queryByRole("button", { name: /choose another file/ }),
			).not.toBeInTheDocument();
		});

		describe("where characters were written by a change no commit holds", () => {
			const UNSTAGED_WROTE: TextEdit = {
				kind: "edit",
				by: { commit: null, change: "unstaged" },
				line: "const max = 2900;",
				changes: [
					{
						wrote: { from: 13, to: 14 },
						earlier: {
							text: "5",
							line: 13,
							lineText: "const max = 2500;",
							from: 13,
						},
					},
				],
			};
			const CHECKOUT_WROTE: TextEdit = {
				kind: "edit",
				by: CHECKOUT,
				line: "const max = 2900;",
				changes: [{ wrote: { from: 15, to: 16 }, earlier: null }],
			};
			const WRITTEN_HERE: CharacterHistory = {
				runs: [
					{ text: "2", origin: LEO_REPLACED },
					{ text: "9", origin: UNSTAGED_WROTE },
					{ text: "0", origin: MIA_WROTE },
					{ text: "0", origin: CHECKOUT_WROTE },
				],
				events: [CHECKOUT_WROTE, UNSTAGED_WROTE, LEO_REPLACED, MIA_WROTE],
			};

			function notCommitted(): HTMLElement[] {
				return within(
					screen.getByRole("list", { name: "Not committed" }),
				).getAllByRole("listitem");
			}

			it("lists what each wrote above the versions, Git's checkout first", async () => {
				await tracing(WRITTEN_HERE);

				const [checkout, unstaged] = notCommitted();

				expect(notCommitted()).toHaveLength(2);
				expect(checkout).toHaveTextContent("Git's checkout Wrote 0");
				expect(unstaged).toHaveTextContent("Unstaged 9 replaced 5");
			});

			it("credits a run it wrote by name alone, with no version to show", async () => {
				await tracing(WRITTEN_HERE);

				const credits = within(
					screen.getByRole("list", { name: "Last changed by" }),
				).getAllByRole("listitem");

				expect(credits[1]).toHaveTextContent(/^9 Unstaged$/);
				expect(within(credits[1]).queryByRole("button")).toBeNull();
				expect(credits[3]).toHaveTextContent(/^0 Git's checkout$/);
			});

			it("says nothing of commits where the trace stopped at a change no commit holds", async () => {
				const stop: TraceStop = {
					kind: "stopped",
					by: { commit: null, change: "unstaged" },
					line: "const max = 2900;",
					reason: "too_large",
				};

				await tracing(
					{ runs: [{ text: "2900", origin: stop }], events: [stop] },
					[],
				);

				expect(screen.getByRole("status")).not.toHaveTextContent(
					"No commit holds these characters yet.",
				);
				expect(notCommitted()[0]).toHaveTextContent(
					"Unstaged This change is too large to compare, so the trace stops here.",
				);
			});

			it("names the change as what could have written characters it may have kept", async () => {
				const match: PossibleMatch = {
					kind: "possible_match",
					by: { commit: null, change: "unstaged" },
					step: { kind: "uncommitted", trailLine: 0, below: 1 },
					line: "const max = 2900;",
					characters: { from: 13, to: 14 },
					readings: [
						{
							kind: "earlier",
							line: 13,
							lineText: "const max = 2500;",
							from: 15,
							to: 16,
						},
						{ kind: "written" },
					],
				};

				await tracing(
					{ runs: [{ text: "9", origin: match }], events: [match] },
					[],
				);

				expect(notCommitted()[0]).toHaveTextContent("written by this change");
				expect(notCommitted()[0]).not.toHaveTextContent("this commit");
			});

			it("names Git's checkout as what could have written characters it may have kept", async () => {
				const match: PossibleMatch = {
					kind: "possible_match",
					by: CHECKOUT,
					step: { kind: "checkout" },
					line: "const max = 2900;",
					characters: { from: 13, to: 14 },
					readings: [{ kind: "written" }],
				};

				await tracing(
					{ runs: [{ text: "9", origin: match }], events: [match] },
					[],
				);

				expect(notCommitted()[0]).toHaveTextContent(
					"written by Git's checkout",
				);
			});

			it("says no commit holds the characters where none wrote any of them", async () => {
				await tracing(
					{
						runs: [{ text: "9", origin: UNSTAGED_WROTE }],
						events: [UNSTAGED_WROTE],
					},
					[],
				);

				expect(screen.getByRole("status")).toHaveTextContent(
					"No commit holds these characters yet.",
				);
			});
		});

		it("says what each version's commit did to the file", async () => {
			await tracing(TRACED, [
				LEO_CHANGE,
				{ ...MIA_CHANGE, change: { kind: "added" } },
			]);

			expect(versions()[1]).toHaveTextContent("Added · Cap the retries");
		});

		it("credits each run of the selected text to the commit that last changed it", async () => {
			await tracing();

			const credits = within(
				screen.getByRole("list", { name: "Last changed by" }),
			).getAllByRole("button");

			expect(credits).toHaveLength(2);
			expect(credits[0]).toHaveTextContent("2 Leo Park 1e00000");
			expect(credits[1]).toHaveTextContent("500 Mia Rossi 3a1a000");
		});

		it("shows the version a credited commit left on a press", async () => {
			const visit = await tracing();

			await fireEvent.click(
				screen.getByRole("button", { name: /^500 Mia Rossi/ }),
			);

			expect(visit.version?.commit).toBe(MIA);
		});

		it("says what a commit wrote over the text that stood there, in place of its line", async () => {
			await tracing();

			const leo = versions()[0];

			expect(leo).toHaveTextContent("2 replaced 1");
			expect(leo).not.toHaveTextContent("const max");
		});

		it("says what a commit wrote where nothing stood before", async () => {
			await tracing();

			const mia = versions()[1];

			expect(mia).toHaveTextContent("Wrote 500");
		});

		it("says what a commit removed from between the characters", async () => {
			const removal: TextEdit = {
				...LEO_REPLACED,
				changes: [
					{
						wrote: { from: 13, to: 13 },
						earlier: {
							text: "0",
							line: 13,
							lineText: "const max = 20500;",
							from: 13,
						},
					},
				],
			};
			await tracing({
				runs: [{ text: "2500", origin: removal }],
				events: [removal],
			});

			const leo = versions()[0];

			expect(leo).toHaveTextContent("Removed 0");
		});

		it("marks where the characters' history begins once it reaches the commit that wrote each one", async () => {
			await tracing();

			expect(
				screen.getByText("Beginning of character history"),
			).toBeInTheDocument();
		});

		it("says it is reading the characters' history", async () => {
			histories.seed(RETRY_TEXT, [LEO_CHANGE]);
			histories.seedTrace(RETRY_TEXT, TRACED);
			histories.hold();
			const visit = new FileHistoryVisit({ histories });
			const reading = visit.open(RETRY_TEXT);
			render(FileHistoryPanel, { visit, onshowcommit });

			const status = screen.getByRole("status");

			expect(status).toHaveTextContent("Reading the characters' history…");
			histories.release();
			await reading;
		});

		describe("where two earlier texts fit the same characters", () => {
			const LEO_MATCHED: PossibleMatch = {
				kind: "possible_match",
				by: LEO_REPLACED.by,
				step: { kind: "commit", commit: LEO, line: 13 },
				line: "const max = 2500;",
				characters: { from: 12, to: 13 },
				readings: [
					{
						kind: "earlier",
						line: 13,
						lineText: "const max = 2200;",
						from: 12,
						to: 13,
					},
					{
						kind: "earlier",
						line: 13,
						lineText: "const max = 2200;",
						from: 13,
						to: 14,
					},
					{ kind: "written" },
				],
			};
			const MATCHED: CharacterHistory = {
				runs: [
					{ text: "2", origin: LEO_MATCHED },
					{ text: "500", origin: MIA_WROTE },
				],
				events: [LEO_MATCHED, MIA_WROTE],
			};

			it("credits the characters to no author", async () => {
				await tracing(MATCHED);

				const credits = within(
					screen.getByRole("list", { name: "Last changed by" }),
				).getAllByRole("button");

				expect(credits[0]).toHaveTextContent("2 Possible match 1e00000");
			});

			it("leaves the beginning of the history unmarked", async () => {
				await tracing(MATCHED);

				expect(
					screen.queryByText("Beginning of character history"),
				).not.toBeInTheDocument();
			});

			it("names every earlier text that fits them, and the commit writing them", async () => {
				await tracing(MATCHED);

				const leo = versions()[0];

				expect(leo).toHaveTextContent(
					"Possible match for 2: 2 on line 13, column 13; 2 on line 13, column 14; written by this commit",
				);
			});

			it("offers to follow each reading, named for where it takes the characters", async () => {
				await tracing(MATCHED);

				const follows = within(
					screen.getByRole("list", { name: "Possible matches" }),
				).getAllByRole("button");

				expect(
					follows.map((follow) => follow.getAttribute("aria-label")),
				).toEqual([
					"Follow this match: 2 from line 13, column 13",
					"Follow this match: 2 from line 13, column 14",
					"Follow this match: 2 as written in 1e00000",
				]);
			});

			it("shows each reading within the line it reads the characters from", async () => {
				await tracing(MATCHED);

				const readings = within(
					screen.getByRole("list", { name: "Possible matches" }),
				).getAllByRole("listitem");

				expect(readings[1]).toHaveTextContent(
					"Line 13, column 13 const max = 2200; Follow this match",
				);
				expect(readings[3]).toHaveTextContent(
					"Written in 1e00000 const max = 2500; Follow this match",
				);
			});

			it("leaves the indent out of the line around a reading", async () => {
				const indented: PossibleMatch = {
					...LEO_MATCHED,
					readings: [
						{
							kind: "earlier",
							line: 13,
							lineText: "    const max = 2200;",
							from: 16,
							to: 17,
						},
						{ kind: "written" },
					],
				};
				await tracing({
					runs: [{ text: "2", origin: indented }],
					events: [indented],
				});

				const reading = within(
					screen.getByRole("list", { name: "Possible matches" }),
				).getAllByRole("listitem")[1];

				expect(
					within(reading).getByText(
						(_, element) => element?.textContent === "const max = 2200;",
					),
				).toBeInTheDocument();
			});

			it("follows the reading chosen", async () => {
				const visit = await tracing(MATCHED);

				await fireEvent.click(
					screen.getByRole("button", {
						name: "Follow this match: 2 from line 13, column 14",
					}),
				);

				expect(visit.file?.chosen).toEqual([
					{ match: LEO_MATCHED, reading: LEO_MATCHED.readings[1] },
				]);
			});

			it("hands the keys back to the versions once it follows a reading", async () => {
				await tracing(MATCHED);
				const follow = screen.getByRole("button", {
					name: "Follow this match: 2 from line 13, column 14",
				});
				follow.focus();

				await fireEvent.click(follow);

				expect(
					screen.getByRole("listbox", {
						name: "Versions of “2500” on line 13 of src/retry.ts",
					}),
				).toHaveFocus();
			});
		});

		describe("where the reader followed a possible match", () => {
			const LEO_MATCHED: PossibleMatch = {
				kind: "possible_match",
				by: LEO_REPLACED.by,
				step: { kind: "commit", commit: LEO, line: 13 },
				line: "const max = 2500;",
				characters: { from: 12, to: 13 },
				readings: [
					{
						kind: "earlier",
						line: 13,
						lineText: "const max = 2200;",
						from: 13,
						to: 14,
					},
					{ kind: "written" },
				],
			};
			const CHOICE: ChosenReading = {
				match: LEO_MATCHED,
				reading: LEO_MATCHED.readings[0],
			};
			const FOLLOWED: FollowedMatch = {
				kind: "followed_match",
				by: LEO_REPLACED.by,
				line: "const max = 2500;",
				characters: { from: 12, to: 13 },
				choice: CHOICE,
			};
			const FOLLOWING = { ...RETRY_TEXT, chosen: [CHOICE] };
			const FOLLOWED_TRACE: CharacterHistory = {
				runs: [{ text: "2500", origin: MIA_WROTE }],
				events: [FOLLOWED, MIA_WROTE],
			};

			it("says which reading the trace followed, at the commit it was chosen at", async () => {
				await tracing(FOLLOWED_TRACE, [LEO_CHANGE, MIA_CHANGE], FOLLOWING);

				const leo = versions()[0];

				expect(leo).toHaveTextContent("Followed 2 from line 13, column 14");
			});

			it("stops following the match on Stop here", async () => {
				const visit = await tracing(
					FOLLOWED_TRACE,
					[LEO_CHANGE, MIA_CHANGE],
					FOLLOWING,
				);

				await fireEvent.click(
					screen.getByRole("button", {
						name: "Stop here: 2 from line 13, column 14",
					}),
				);

				expect(visit.file?.chosen).toEqual([]);
			});

			it("hands the keys back to the versions once it stops following", async () => {
				await tracing(FOLLOWED_TRACE, [LEO_CHANGE, MIA_CHANGE], FOLLOWING);
				const stop = screen.getByRole("button", {
					name: "Stop here: 2 from line 13, column 14",
				});
				stop.focus();

				await fireEvent.click(stop);

				expect(
					screen.getByRole("listbox", {
						name: "Versions of “2500” on line 13 of src/retry.ts",
					}),
				).toHaveFocus();
			});
		});

		describe("where the trace stops short of the commit that wrote the characters", () => {
			function stoppedFor(reason: StopReason): CharacterHistory {
				const stop: TraceStop = {
					kind: "stopped",
					by: LEO_REPLACED.by,
					line: "const max = 2500;",
					reason,
				};
				return { runs: [{ text: "2500", origin: stop }], events: [stop] };
			}

			it("credits the characters to no author", async () => {
				await tracing(stoppedFor("too_large"), [LEO_CHANGE]);

				const credits = within(
					screen.getByRole("list", { name: "Last changed by" }),
				).getAllByRole("button");

				expect(credits[0]).toHaveTextContent("2500 Trace stops 1e00000");
			});

			it("leaves the beginning of the history unmarked", async () => {
				await tracing(stoppedFor("history_ends"), [LEO_CHANGE]);

				expect(
					screen.queryByText("Beginning of character history"),
				).not.toBeInTheDocument();
			});

			it("says the history ends at a shallow clone's edge, so the characters may be older", async () => {
				await tracing(stoppedFor("history_ends"), [LEO_CHANGE]);

				expect(versions()[0]).toHaveTextContent(
					"History ends here, at the edge of a shallow clone, so these characters may be older.",
				);
			});

			it("says the change is too large to compare", async () => {
				await tracing(stoppedFor("too_large"), [LEO_CHANGE]);

				expect(versions()[0]).toHaveTextContent(
					"This change is too large to compare, so the trace stops here.",
				);
			});

			it("says git's diff of the change does not hold the line", async () => {
				await tracing(stoppedFor("unmatched"), [LEO_CHANGE]);

				expect(versions()[0]).toHaveTextContent(
					"Git's diff of this change does not hold the line, so the trace stops here.",
				);
			});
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
		const ONE_LINE: ShownLines = { ...SHOWN, lines: { first: 13, last: 13 } };
		const SELECTED: PressTarget = {
			kind: "lines",
			shown: ONE_LINE,
			characters: { text: "  return retry(jitter(delay));", from: 15, to: 21 },
		};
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
			starts: readonly FileScope[],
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

		it("credits characters selected on the line along the trail the press took", async () => {
			const drawn = "  return retry(jitter(delay));";
			const untracked: Trail = {
				versions: [{ kind: "change", change: "untracked" }],
				lines: [
					{
						version: 0,
						line: 13,
						text: drawn,
						fate: { kind: "replaced", by: [] },
					},
				],
				hunks: [],
				checkout: null,
			};
			const wrote: TextEdit = {
				kind: "edit",
				by: { commit: null, change: "untracked" },
				line: drawn,
				changes: [{ wrote: { from: 15, to: 21 }, earlier: null }],
			};
			histories.seedCharacterPress(ONE_LINE, drawn, {
				status: "pressed",
				steps: [],
				starts: [],
				trail: untracked,
			});
			histories.seedTrace(
				{
					path: ONE_LINE.path,
					pressed: {
						line: 13,
						text: drawn,
						from: 15,
						to: 21,
						trail: untracked,
					},
				},
				{ runs: [{ text: "jitter", origin: wrote }], events: [wrote] },
			);

			await pressed(SELECTED);

			const pane = screen.getByRole("region", { name: "Character history" });
			expect(
				within(pane).getByRole("list", { name: "Last changed by" }),
			).toHaveTextContent("jitter Untracked");
		});

		it("says when the staging panel leaves out a change that wrote characters selected on the line", async () => {
			const drawn = "  return retry(jitter(delay));";
			const trail: Trail = {
				versions: [{ kind: "change", change: "unstaged" }],
				lines: [
					{
						version: 0,
						line: 13,
						text: drawn,
						fate: { kind: "replaced", by: [] },
					},
				],
				hunks: [],
				checkout: null,
			};
			const wrote: TextEdit = {
				kind: "edit",
				by: { commit: null, change: "unstaged" },
				line: drawn,
				changes: [{ wrote: { from: 15, to: 21 }, earlier: null }],
			};
			histories.seedCharacterPress(ONE_LINE, drawn, {
				status: "pressed",
				steps: [{ ...UNSTAGED, unlisted: true }],
				starts: [],
				trail,
			});
			histories.seedTrace(
				{
					path: ONE_LINE.path,
					pressed: { line: 13, text: drawn, from: 15, to: 21, trail },
				},
				{ runs: [{ text: "jitter", origin: wrote }], events: [wrote] },
			);

			await pressed(SELECTED);

			const [unstaged] = within(uncommitted()).getAllByRole("listitem");
			expect(within(uncommitted()).getAllByRole("listitem")).toHaveLength(1);
			expect(unstaged).toHaveTextContent(`Unstaged ${UNLISTED} Wrote jitter`);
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
