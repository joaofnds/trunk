import { screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	aFileChange,
	FakeFileHistories,
} from "../../__tests__/helpers/fake-file-histories.js";
import { showHistory } from "../../__tests__/helpers/history-panel.js";
import { pressTo } from "../../__tests__/helpers/press-to.js";
import {
	RETRY,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/retry-histories.js";
import {
	recordReveals,
	restoreReveals,
} from "../../__tests__/helpers/reveal-recorder.js";
import type { LineSpan } from "../../lib/history/file-history.js";

describe("FileHistoryPanel on a run of the file's lines", () => {
	const histories = new FakeFileHistories();

	beforeEach(() => {
		histories.reset();
		recordReveals();
	});

	afterEach(() => {
		restoreReveals();
	});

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
		const visit = visitFrom(histories, "diff");
		await visit.press(pressTo(histories, scope));
		showHistory(visit);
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
		const visit = visitFrom(histories, "diff");
		const reading = visit.press(pressTo(histories, RETRY_LINES));
		showHistory(visit);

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
