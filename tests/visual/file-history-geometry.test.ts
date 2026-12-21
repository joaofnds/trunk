import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const FILE = "src/retry.ts";

const SUBJECTS = [
	"Add retry",
	"Back off between attempts so a struggling server gets room to recover before the next request arrives",
	"Cap the attempts",
];

/** A file three commits changed, edited again in the working tree, so its
 *  history docks below the code. */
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

describe("file history docked below a draft", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("sets each version's author and date on its subject's line in a wide dock", async (context) => {
		const layout = await harness.inspectFileHistory(
			DRAFTED,
			FILE,
			{ width: 1440, height: 900 },
			context,
			measureLines,
		);

		expect(layout).toEqual({
			header: 0,
			versions: [
				{ author: 0, date: 0 },
				{ author: 0, date: 0 },
				{ author: 0, date: 0 },
			],
		});
	});

	test("drops each version's author and keeps its date on its subject's line in a narrow dock", async (context) => {
		const layout = await harness.inspectFileHistory(
			DRAFTED,
			FILE,
			{ width: 900, height: 900 },
			context,
			measureLines,
		);

		expect(layout).toEqual({
			header: 0,
			versions: [
				{ author: "hidden", date: 0 },
				{ author: "hidden", date: 0 },
				{ author: "hidden", date: 0 },
			],
		});
	});
});

/** A file no commit holds yet, so a history of its characters finds no
 *  commit and says so under the change that holds them. */
const UNTRACKED: RepoSpec = {
	steps: [
		{ step: "file", path: "README.md", content: "# Notes\n" },
		{ step: "commit", message: "Start the notes" },
		{ step: "file", path: "notes.txt", content: "alpha beta\n" },
	],
};

describe("character history of text no commit holds", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("insets its status as the change above it is inset", async (context) => {
		const inset = await harness.inspectCharacterHistory(
			UNTRACKED,
			"notes.txt",
			{ line: "alpha beta", text: "beta" },
			context,
			measureStatusInset,
		);

		expect(inset).toBe(0);
	});
});

/** How far right of the title over the uncommitted changes the status
 *  sentence starts. */
function measureStatusInset(history: Element) {
	const title = [...history.querySelectorAll("span")].find(
		(span) => span.textContent === "Not committed",
	);
	const status = history.querySelector('[role="status"]');
	if (!title || !status) throw new Error("Missing the title or the status");

	const left = (element: Element) => {
		const text = document.createRange();
		text.selectNodeContents(element);
		return text.getBoundingClientRect().left;
	};
	return Math.round(left(status) - left(title));
}

/** How many lines below the file's name the Close button sits, and below each
 *  version's subject its author and its date sit, where 0 is the same line, a
 *  negative count is above it, and "hidden" is an element the dock draws no
 *  box for. */
function measureLines(history: Element) {
	function find(scope: Element | null, selector: string): Element {
		const match = scope?.querySelector(selector);
		if (!match) throw new Error(`Missing file history element: ${selector}`);
		return match;
	}

	function linesBelow(element: Element, line: Element) {
		if (element.getClientRects().length === 0) return "hidden";
		const middle = (box: DOMRect) => (box.top + box.bottom) / 2;
		const box = line.getBoundingClientRect();
		const offset = middle(element.getBoundingClientRect()) - middle(box);
		return Math.round(offset / box.height);
	}

	const name = [...history.querySelectorAll("span")].find(
		(span) => span.textContent === "retry.ts",
	);
	if (!name) throw new Error("Missing the file's name in its history");
	const close = find(history, 'button[aria-label="Close file history"]');

	return {
		header: linesBelow(close, name),
		versions: [...history.querySelectorAll('[role="option"]')].map((option) => {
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
