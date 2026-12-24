import type { Locator } from "playwright";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

const FILE = "src/retry.ts";

const SUBJECTS = [
	"Add retry",
	"Back off between attempts so a struggling server gets room to recover before the next request arrives",
	"Cap the attempts",
];

/** A file three commits changed, edited again in the working tree, so its
 *  history opens from the draft's diff. */
const DRAFTED: RepoSpec = {
	steps: [
		...SUBJECTS.flatMap((message, at) => [
			{
				step: "file" as const,
				path: FILE,
				content: `export const step = ${at};\n`,
			},
			{ step: "commit" as const, message },
		]),
		{ step: "file", path: FILE, content: "export const step = 3;\n" },
	],
};

/** A file moved after its first commit, edited in the working tree. */
const MOVED: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "src/backoff.ts",
			content: "export const step = 0;\n",
		},
		{ step: "commit", message: "Add retry" },
		{ step: "removeFile", path: "src/backoff.ts" },
		{ step: "file", path: FILE, content: "export const step = 0;\n" },
		{ step: "commit", message: "Move the retries to their file" },
		{ step: "file", path: FILE, content: "export const step = 1;\n" },
	],
};

describe("file history listed in the sidebar's place", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("lists the history left of the diff it was opened from", async (context) => {
		const gap = await harness.open(context, fileHistory(DRAFTED), (history) =>
			history.evaluate(measureGapToDiff),
		);

		expect(gap).toBeGreaterThanOrEqual(0);
	});

	test("sets each version's author and date on one line under its subject", async (context) => {
		const layout = await harness.open(
			context,
			fileHistory(DRAFTED),
			(history) => history.evaluate(measureLines),
		);

		expect(layout).toEqual({
			header: 0,
			versions: [
				{ author: 1, date: 1 },
				{ author: 1, date: 1 },
				{ author: 1, date: 1 },
			],
		});
	});

	test("leaves a renamed version's subject whole, over the name it had", async (context) => {
		const subject = await harness.open(context, fileHistory(MOVED), (history) =>
			history.evaluate(measureRenamed),
		);

		expect(subject).toEqual({
			text: "Move the retries to their file",
			hidden: 0,
			eventUnder: true,
		});
	});
});

/** The history of FILE opened from its draft in the working tree, which lists it
 *  left of the code. */
function fileHistory(repo: RepoSpec): Scene<Locator> {
	return async (app, signal) => {
		await app.resize(1440, 900);
		await app.openRepository(repo, signal);
		await openUnstagedFile(app.page, FILE, signal);
		await app.page
			.getByRole("button", { name: "File history", exact: true })
			.click({ signal });
		const history = app.page.getByRole("region", {
			name: "File history",
			exact: true,
		});
		await history.getByRole("option").first().waitFor({ signal });
		await app.idle(signal);

		return history;
	};
}

/** The renamed version's subject, how much of it is cut off, and whether the
 *  rename is named under it. */
function measureRenamed(history: Element) {
	const event = Array.from(
		history.querySelectorAll('[data-testid="file-change-event"]'),
	).find((found) => found.textContent?.startsWith("Renamed"));
	const subject = event?.parentElement?.querySelector(
		'[data-testid="file-change-summary"]',
	);
	if (!event || !subject) throw new Error("Missing the renamed version");

	return {
		text: subject.textContent,
		hidden: subject.scrollWidth - subject.clientWidth,
		eventUnder:
			event.getBoundingClientRect().top >=
			subject.getBoundingClientRect().bottom - 1,
	};
}

/** How far right of the history's right edge the diff's header starts, which
 *  is negative where the history lies over or beside the diff's right. */
function measureGapToDiff(history: Element) {
	const diff = document.querySelector('[data-testid="diff-path"]');
	if (!diff) throw new Error("Missing the diff's header");

	return Math.round(
		diff.getBoundingClientRect().left - history.getBoundingClientRect().right,
	);
}

/** How many lines below the file's name the Close button sits, and below each
 *  version's subject its author and its date sit, where 0 is the same line and
 *  a negative count is above it. */
function measureLines(history: Element) {
	function find(scope: Element | null, selector: string): Element {
		const match = scope?.querySelector(selector);
		if (!match) throw new Error(`Missing file history element: ${selector}`);
		return match;
	}

	function linesBelow(element: Element, line: Element) {
		const middle = (box: DOMRect) => (box.top + box.bottom) / 2;
		const box = line.getBoundingClientRect();
		const offset = middle(element.getBoundingClientRect()) - middle(box);
		return Math.round(offset / box.height);
	}

	const name = Array.from(history.querySelectorAll("span")).find(
		(span) => span.textContent === "retry.ts",
	);
	if (!name) throw new Error("Missing the file's name in its history");
	const close = find(history, 'button[aria-label="Close file history"]');
	const versions = Array.from(
		history.querySelectorAll('[role="option"]'),
	).filter((option) => option.querySelector("time") !== null);

	return {
		header: linesBelow(close, name),
		versions: versions.map((option) => {
			const subject = find(option, '[data-testid="file-change-summary"]');
			return {
				author: linesBelow(
					find(option, '[data-testid="file-change-author"]'),
					subject,
				),
				date: linesBelow(find(option, "time"), subject),
			};
		}),
	};
}
