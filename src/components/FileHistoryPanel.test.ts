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
import { pressTo } from "../__tests__/helpers/press-to.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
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
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import type { PressTarget } from "../lib/history-press.svelte.js";
import type { ShownFile, ShownLines } from "../lib/shown-file.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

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
	let host: RepositoryReadHost;
	const histories = new FakeFileHistories();
	let revealed: readonly Element[] = [];

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		onshowcommit.mockClear();
		histories.reset();
		histories.seed(RETRY, [NEWEST, RENAME, OLDEST]);
		revealed = recordReveals();
	});

	afterEach(() => {
		restoreReveals();
	});

	const onshowcommit = vi.fn();

	async function opened({
		over = "diff",
	}: {
		over?: string | null;
	} = {}): Promise<FileHistoryVisit> {
		const visit = new FileHistoryVisit({ histories, diff: () => over });
		await visit.press(pressTo(histories, RETRY));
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

		expect(host.clipboard.text).toBe(RENAME.commit);
		expect(visit.version).toBeNull();
	});

	it("names the commit the history starts from as plain text", async () => {
		await opened();

		const pane = screen.getByRole("region", { name: "File history" });
		expect(pane).toHaveTextContent("From c0ffee0");
		expect(
			screen.queryByRole("button", { name: /where the history starts/ }),
		).not.toBeInTheDocument();
	});

	it("offers no Back or Forward between the versions read", async () => {
		const visit = await opened();
		await visit.show(NEWEST);

		await visit.show(RENAME);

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

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(changes()).getAllByRole("option")[1],
				),
			);
		});

		it("brings a version chosen elsewhere into view", async () => {
			const visit = await opened();

			await visit.show(OLDEST);

			await waitFor(() =>
				expect(revealed.at(-1)).toBe(
					within(changes()).getAllByRole("option")[2],
				),
			);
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
			await opened({ over: null });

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

	it("names the file with its whole path on hover, offering no other file", async () => {
		await opened();

		expect(screen.getByTitle("src/retry.ts")).toHaveTextContent("retry.ts");
		expect(
			screen.queryByRole("button", { name: /^retry\.ts/ }),
		).not.toBeInTheDocument();
	});

	describe("a history opened from a diff", () => {
		const LOCAL = {
			side: { type: "workingTree" },
			path: RETRY.path,
		} as const;
		const COMMITTED = {
			side: { type: "commit", oid: RENAME.commit },
			path: RETRY.path,
		} as const;

		beforeEach(() => {
			histories.seedStarts(LOCAL, [{ ...RETRY, change: null }]);
			histories.seedStarts(COMMITTED, [{ ...RETRY, change: RENAME.commit }]);
		});

		async function openedFrom(shown: ShownFile, uncommittedLabel?: string) {
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			await visit.press({ kind: "file", shown });
			render(FileHistoryPanel, { visit, uncommittedLabel, onshowcommit });
			return visit;
		}

		function marked(): (string | null)[] {
			return within(changes())
				.getAllByRole("option", { selected: true })
				.map((row) => row.textContent?.trim() ?? null);
		}

		it("marks the commit the diff shows", async () => {
			await openedFrom(COMMITTED);

			expect(marked()).toEqual([expect.stringContaining(RENAME.summary)]);
		});

		it("marks the uncommitted changes the diff shows, above the commits", async () => {
			await openedFrom(LOCAL, "Uncommitted changes");

			expect(marked()).toEqual(["Uncommitted changes"]);
			expect(within(changes()).getAllByRole("option")).toHaveLength(4);
		});

		it("leads from a version back to the uncommitted changes, with the history kept", async () => {
			const visit = await openedFrom(LOCAL, "Uncommitted changes");
			await visit.show(NEWEST);

			await fireEvent.click(
				screen.getByRole("option", { name: "Uncommitted changes" }),
			);

			expect(visit.version).toBeNull();
			expect(marked()).toEqual(["Uncommitted changes"]);
		});
	});

	describe("a history followed from another file", () => {
		const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };

		beforeEach(() => {
			histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
			histories.seedStarts(
				{ side: { type: "commit", oid: TIP }, path: RETRY_TEST.path },
				[{ ...RETRY_TEST, change: TIP }],
			);
			histories.seedFiles(TIP, [
				aChangedFile(RETRY.path),
				aChangedFile(RETRY_TEST.path),
			]);
		});

		async function followed(): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			await visit.press(pressTo(histories, RETRY));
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
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			await visit.press(pressTo(histories, scope));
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
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			const reading = visit.press(pressTo(histories, RETRY_LINES));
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
		const UNSTAGED: PressStep = { change: "unstaged" };
		const AT_TIP = { ...RETRY, lines: { first: 12, last: 13 } };
		const MERGED = "5eed000000000000000000000000000000000000";
		const AT_MERGED = {
			commit: MERGED,
			path: "src/backoff.ts",
			lines: { first: 4, last: 6 },
		};

		/** A press that reached `starts`. */
		function pressedTo(
			starts: readonly HistoryScope[],
			steps: readonly PressStep[] = [UNSTAGED],
		): Pressed {
			return {
				status: "pressed",
				steps,
				starts: starts.map(
					({ commit, path, lines }): PressStart => ({
						commit,
						path,
						lines: lines ?? null,
					}),
				),
			};
		}

		async function pressed(target: PressTarget): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			render(FileHistoryPanel, { visit, onshowcommit });
			await visit.press(target);
			return visit;
		}

		it("titles the versions as committed changes where the lines passed an uncommitted one", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Committed changes");
			expect(pane).not.toHaveTextContent("Unstaged");
		});

		it("gives the versions no title where the lines passed no uncommitted change", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP], []));
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			expect(
				screen.getByRole("listbox", {
					name: "Versions of lines 12–13 of src/retry.ts",
				}),
			).toBeInTheDocument();
			expect(
				screen.getByRole("region", { name: "Line history" }),
			).not.toHaveTextContent("Committed changes");
		});

		it("lists no history where a merge brought the lines from several commits", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP, AT_MERGED], []));
			histories.seed(AT_TIP, [NEWEST]);

			await pressed(LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Multiple parents contributed. Open one side to trace it.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
		});

		it("lists no history where a merge brought the file from several commits", async () => {
			histories.seedStarts(SHOWN, [
				{ ...RETRY, change: null },
				{ ...RETRY, commit: MERGED, change: null },
			]);
			histories.seed(RETRY, [NEWEST]);

			await pressed({ kind: "file", shown: SHOWN });

			expect(screen.getByRole("status")).toHaveTextContent(
				"Multiple parents contributed. Open one side to trace it.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
		});

		it("names the lines its history follows at the commit the press reached", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await pressed(LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Lines 12–13");
			expect(pane).not.toHaveTextContent("Lines 12–14");
		});

		it("names the file where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressed(LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("retry.ts");
			expect(pane).toHaveTextContent("Lines 12–14");
		});

		it("lists no versions where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressed(LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"No commit holds these lines yet.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
		});

		it("names no part of the file on a pressed file's history", async () => {
			histories.seedStarts(SHOWN, [{ ...RETRY, change: null }]);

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
				await screen.findByText("No commit holds these lines yet."),
			).toBeInTheDocument();
		});

		it("says it is reading while the press is under way", async () => {
			histories.hold();
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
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
			const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
			await visit.press(pressTo(histories, RETRY));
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
