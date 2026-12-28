import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeFileHistories } from "../../__tests__/helpers/history/fake-file-histories.js";
import {
	pressHistory,
	showHistory,
} from "../../__tests__/helpers/history/history-panel.js";
import { pressedTo } from "../../__tests__/helpers/history/press-to.js";
import {
	NEWEST,
	RETRY,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { ShownFile, ShownLines } from "../../lib/files/shown-file.js";
import type { PressTarget } from "../../lib/history/history-press.svelte.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

describe(FileHistoryPanel, () => {
	describe("on a press", () => {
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
		const AT_TIP = { ...RETRY, lines: { first: 12, last: 13 } };
		const MERGED = "5eed000000000000000000000000000000000000";
		const AT_MERGED = {
			commit: MERGED,
			path: pathKey("src/backoff.ts"),
			lines: { first: 4, last: 6 },
		};

		it("titles the versions as committed changes where the lines passed an uncommitted one", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [NEWEST]);

			await pressHistory(histories, LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Committed changes");
			expect(pane).not.toHaveTextContent("Unstaged");
		});

		it("gives the versions no title where the lines passed no uncommitted change", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP], []));
			histories.seed(AT_TIP, [NEWEST]);

			await pressHistory(histories, LINES);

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

			await pressHistory(histories, LINES);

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

			await pressHistory(histories, { kind: "file", shown: SHOWN });

			expect(screen.getByRole("status")).toHaveTextContent(
				"Multiple parents contributed. Open one side to trace it.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
		});

		it("names the lines its history follows at the commit the press reached", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await pressHistory(histories, LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("Lines 12–13");
			expect(pane).not.toHaveTextContent("Lines 12–14");
		});

		it("names the file where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressHistory(histories, LINES);

			const pane = screen.getByRole("region", { name: "Line history" });
			expect(pane).toHaveTextContent("retry.ts");
			expect(pane).toHaveTextContent("Lines 12–14");
		});

		it("lists no versions where the press reached no commit", async () => {
			histories.seedPress(SHOWN, pressedTo([]));

			await pressHistory(histories, LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"No commit holds these lines yet.",
			);
			expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
		});

		it("names no part of the file on a pressed file's history", async () => {
			histories.seedStarts(SHOWN, [{ ...RETRY, change: null }]);

			await pressHistory(histories, { kind: "file", shown: SHOWN });

			const pane = screen.getByRole("region", { name: "File history" });
			expect(within(pane).getAllByText("retry.ts").length).toBeGreaterThan(0);
			expect(pane).not.toHaveTextContent("Whole file");
		});

		it("says the file was never committed where nothing below its side was", async () => {
			await pressHistory(histories, { kind: "file", shown: SHOWN });

			expect(
				screen.getByRole("region", { name: "File history" }),
			).toBeInTheDocument();
			expect(screen.getByRole("status")).toHaveTextContent(
				"Never committed. No commit holds this file yet.",
			);
		});

		it("says why git refused to follow the file's lines", async () => {
			histories.seedPress(SHOWN, { status: "refused", reason: "binary" });

			await pressHistory(histories, LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"This file is binary, so it has no lines to credit.",
			);
			expect(
				screen.queryByRole("button", { name: "Retry" }),
			).not.toBeInTheDocument();
		});

		it("says why the press failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");

			await pressHistory(histories, LINES);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Following these lines ran past 30 seconds",
			);
		});

		it("presses again on request after a press that failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
			await pressHistory(histories, LINES);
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

			await pressHistory(histories, LINES);

			expect(screen.getByRole("listbox")).toHaveFocus();
		});

		it("leaves the focus where it is as a first commit is listed by itself", async () => {
			const file: ShownFile = { side: SHOWN.side, path: SHOWN.path };
			const visit = await pressHistory(histories, {
				kind: "file",
				shown: file,
			});
			histories.seedStarts(file, [{ ...RETRY, change: null }]);
			histories.seed(RETRY, [NEWEST]);
			const close = screen.getByRole("button", { name: "Close file history" });
			close.focus();

			await visit.readAgain();

			expect(await screen.findByRole("listbox")).toBeInTheDocument();
			expect(close).toHaveFocus();
		});
	});
});
