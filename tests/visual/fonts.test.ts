import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { CODE, fonts, INTERFACE, TEXT } from "./font-driver.js";
import { fontSettings } from "./font-settings-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const SUBJECT = "Explain the release";
const FILE = "notes.txt";
const GUIDE = "README.md";
const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "one\n" },
		{ step: "commit", message: `${SUBJECT}\n\nIt goes out on Friday.` },
		{ step: "file", path: FILE, content: "two\n" },
		{ step: "file", path: GUIDE, content: "Run the script.\n\n`just dev`\n" },
	],
};

const LONG = "long.txt";
const LONG_LINE = "0123456789".repeat(100);
const FITTED: RepoSpec = {
	steps: [
		{ step: "file", path: LONG, content: "one\n" },
		{ step: "commit", message: "Add a file" },
		{ step: "branch", name: "fix/icon" },
		{ step: "file", path: LONG, content: "two\n" },
		{ step: "commit", message: "Change it" },
		{ step: "file", path: LONG, content: `${LONG_LINE}\n`.repeat(3) },
	],
};

describe("the text font", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("sets a commit's message", async (context) => {
		const families = await harness.open(context, fonts(REPO), (app) =>
			app.commit(SUBJECT),
		);

		expect(families).toEqual({ summary: TEXT, body: TEXT });
	});

	test("sets the message being written, and not the button under it", async (context) => {
		const families = await harness.open(context, fonts(REPO), (app) =>
			app.commitForm(),
		);

		expect(families).toEqual({
			summary: TEXT,
			description: TEXT,
			submit: INTERFACE,
		});
	});

	test("sets a review's comments and the replies being written", async (context) => {
		const families = await harness.open(context, fonts(REPO), (app) =>
			app.review(FILE, "Is this right?", "It is."),
		);

		expect(families).toEqual({
			comment: TEXT,
			reply: TEXT,
			field: TEXT,
			preview: TEXT,
			action: INTERFACE,
		});
	});

	test("sets rendered Markdown, and leaves its code in the monospace font", async (context) => {
		const families = await harness.open(context, fonts(REPO), (app) =>
			app.renderedMarkdown(GUIDE, "Run the script.", "just dev"),
		);

		expect(families).toEqual({ paragraph: TEXT, code: CODE });
	});
});

describe("a font chosen in Settings", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("resizes the graph's open branch labels to their text", async (context) => {
		const room = await harness.open(
			context,
			fontSettings(FITTED),
			async (app) => {
				await app.choose("Interface", "Courier New");

				return app.labelRoom();
			},
		);

		expect(room).toEqual([
			{ label: "main", spare: 0 },
			{ label: "fix/icon", spare: 0 },
		]);
	});

	test("moves the end of the open diff with its last wrapped line", async (context) => {
		const room = await harness.open(
			context,
			fontSettings(FITTED),
			async (app) => {
				await app.openWrapped(LONG);
				const before = await app.roomPastLastLine();
				await app.choose("Monospace", "Arial");

				return { before, after: await app.roomPastLastLine() };
			},
		);

		expect(room.after).toBe(room.before);
	});
});
