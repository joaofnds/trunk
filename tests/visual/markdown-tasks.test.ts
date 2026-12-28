import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { renderedTasks } from "./markdown-tasks-driver.js";

const FILE = "tasks.md";
const DONE = "Update the changelog";
const OPEN = "Watch the release build ".repeat(12).trim();
const PLAIN = "A plain item";
const LOOSE = "Tell everyone who asked for it";

const NEW_TASKS: RepoSpec = {
	steps: [
		{ step: "file", path: "initial.txt", content: "base\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `- [x] ${DONE}
- [ ] ${OPEN}
- ${PLAIN}

After the release:

- [ ] ${LOOSE}

- [ ] Close the milestone
`,
		},
	],
};

describe("task lists of rendered Markdown", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("starts a task's text where a plain item's starts", async (context) => {
		const starts = await harness.open(
			context,
			renderedTasks(NEW_TASKS, FILE),
			async (tasks) => ({
				task: await tasks.lineStarts(DONE),
				plain: await tasks.lineStarts(PLAIN),
			}),
		);

		expect(starts.task).toEqual(starts.plain);
	});

	test("lines a wrapped task up with its own first line", async (context) => {
		const starts = await harness.open(
			context,
			renderedTasks(NEW_TASKS, FILE),
			(tasks) => tasks.lineStarts(OPEN),
		);

		expect(starts.length).toBeGreaterThan(1);
		expect(new Set(starts).size).toBe(1);
	});

	test.for([
		{ list: "a tight", text: DONE },
		{ list: "a loose", text: LOOSE },
	])(
		"keeps the box on the line of its text in $list list",
		async ({ text }, context) => {
			const offset = await harness.open(
				context,
				renderedTasks(NEW_TASKS, FILE),
				(tasks) => tasks.boxOffLine(text),
			);

			expect(offset).toBeLessThanOrEqual(1);
		},
	);

	test("shows the page through the box of a task still open", async (context) => {
		const colors = await harness.open(
			context,
			renderedTasks(NEW_TASKS, FILE),
			async (tasks) => ({
				inside: await tasks.colorInsideBox(LOOSE),
				beside: await tasks.colorLeftOfBox(LOOSE),
			}),
		);

		expect(colors.inside).toBe(colors.beside);
	});
});
