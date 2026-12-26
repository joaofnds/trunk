import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	aFileChange,
	FakeFileHistories,
} from "../../__tests__/helpers/history/fake-file-histories.js";
import {
	lineVersions,
	openLineHistory,
	showHistory,
} from "../../__tests__/helpers/history/history-panel.js";
import { pressTo } from "../../__tests__/helpers/history/press-to.js";
import {
	RETRY,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import FileHistoryPanel from "./FileHistoryPanel.svelte";

describe(FileHistoryPanel, () => {
	describe("on a run of the file's lines", () => {
		const histories = new FakeFileHistories();

		beforeEach(() => {
			histories.reset();
			recordReveals();
		});

		const RETRY_LINES = { ...RETRY, lines: { first: 12, last: 14 } };

		it("names itself for the lines it follows", async () => {
			await openLineHistory(histories, RETRY_LINES.lines);

			const pane = screen.getByRole("region", { name: "Line history" });

			expect(pane).toHaveTextContent("Lines 12–14");
		});

		it("names a single line on its own", async () => {
			await openLineHistory(histories, { first: 12, last: 12 });

			const pane = screen.getByRole("region", { name: "Line history" });

			expect(pane).toHaveTextContent("Line 12");
		});

		it("shows the line that stands for what a change wrote", async () => {
			await openLineHistory(histories, RETRY_LINES.lines);

			const newest = lineVersions()[0];

			expect(newest).toHaveTextContent("return retry(jitter(delay));");
		});

		it("numbers the first line a change wrote and counts the rest", async () => {
			const WROTE_TWO = aFileChange(TIP, {
				summary: "Retry with jitter",
				lines: { number: 13, text: "return retry(jitter(delay));", written: 2 },
			});
			await openLineHistory(histories, RETRY_LINES.lines, [WROTE_TWO]);

			const newest = lineVersions()[0];

			expect(newest).toHaveTextContent("Line 13");
			expect(newest).toHaveTextContent("and 1 more line");
		});

		it("says a change that wrote none of the lines removed some", async () => {
			await openLineHistory(histories, RETRY_LINES.lines);

			const removal = lineVersions()[1];

			expect(removal).toHaveTextContent("Removed lines");
			expect(removal).not.toHaveTextContent("backoff(attempt)");
		});

		it("says nothing of the lines on a merge that took them from a parent", async () => {
			const merge = aFileChange(TIP, {
				summary: "Merge the retry work",
				lines: null,
			});
			await openLineHistory(histories, RETRY_LINES.lines, [merge]);

			const joined = lineVersions()[0];

			expect(joined).not.toHaveTextContent("Removed lines");
		});

		it("says it is reading the lines' history", async () => {
			histories.hold();
			const visit = visitFrom(histories, "diff");
			const reading = visit.press(pressTo(histories, RETRY_LINES));
			showHistory(visit);

			const status = screen.getByRole("status");

			expect(status).toHaveTextContent("Reading the lines' history…");
			histories.release();
			await reading;
		});

		it("says when no commit changed the lines", async () => {
			await openLineHistory(histories, RETRY_LINES.lines, []);

			expect(screen.getByRole("status")).toHaveTextContent(
				"No commit changed these lines.",
			);
		});

		it("marks where the lines' history begins once every change is read", async () => {
			await openLineHistory(histories, RETRY_LINES.lines);

			expect(screen.getByText("Beginning of line history")).toBeInTheDocument();
		});

		it("closes as the line history", async () => {
			await openLineHistory(histories, RETRY_LINES.lines);

			expect(
				screen.getByRole("button", { name: "Close line history" }),
			).toBeInTheDocument();
		});
	});
});
