import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import {
	FILE,
	fileHistory,
	isOpen,
	measureGapToDiff,
	measureRenamed,
	measureVersionLines,
	pressVersion,
	scrollToOldest,
} from "./file-history-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const SUBJECTS = [
	"Add retry",
	"Back off between attempts so a struggling server gets room to recover before the next request arrives",
	"Cap the attempts",
];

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

const LONG: RepoSpec = {
	steps: [
		...Array.from({ length: 40 }, (_, at) => [
			{
				step: "file" as const,
				path: FILE,
				content: `export const step = ${at};\n`,
			},
			{ step: "commit" as const, message: `Set step ${at}` },
		]).flat(),
		{ step: "file", path: FILE, content: "export const step = 40;\n" },
	],
};

describe("file history listed in the sidebar's place", () => {
	const suite = new SuiteHarness(process.stderr);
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
			(history) => history.evaluate(measureVersionLines),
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

	test("holds its header still as a version of a long list is pressed", async (context) => {
		const slid = await harness.open(context, fileHistory(LONG), (history) =>
			pressVersion(history, "Set step 30"),
		);

		expect(slid.header).toBe(0);
	});

	test("holds a version still as it is pressed", async (context) => {
		const slid = await harness.open(context, fileHistory(LONG), (history) =>
			pressVersion(history, "Set step 30"),
		);

		expect(slid.version).toBe(0);
	});

	test("opens a version pressed at the oldest end of the list", async (context) => {
		const open = await harness.open(
			context,
			fileHistory(LONG),
			async (history) => {
				await scrollToOldest(history);
				await pressVersion(history, "Set step 3");

				return isOpen(history, "Set step 3");
			},
		);

		expect(open).toBe(true);
	});
});
