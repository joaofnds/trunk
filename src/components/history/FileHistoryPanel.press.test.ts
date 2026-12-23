import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeFileHistories } from "../../__tests__/helpers/fake-file-histories.js";
import { showHistory } from "../../__tests__/helpers/history-panel.js";
import {
	NEWEST,
	RETRY,
	visitFrom,
} from "../../__tests__/helpers/retry-histories.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { ShownLines } from "../../lib/files/shown-file.js";
import type {
	HistoryScope,
	Pressed,
	PressStart,
	PressStep,
} from "../../lib/history/file-history.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import type { PressTarget } from "../../lib/history/history-press.svelte.js";

describe("FileHistoryPanel on a press", () => {
	const histories = new FakeFileHistories();

	beforeEach(() => {
		histories.reset();
	});

	const SHOWN: ShownLines = {
		side: { type: "workingTree" },
		path: pathKey("src/retry.ts"),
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
		path: pathKey("src/backoff.ts"),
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
		const visit = visitFrom(histories, "diff");
		showHistory(visit);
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
		const visit = visitFrom(histories, "diff");
		showHistory(visit);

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
