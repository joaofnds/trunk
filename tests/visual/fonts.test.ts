import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { CODE, INTERFACE, TEXT } from "./font-driver.js";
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

describe("the text font", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("sets a commit's message", async (context) => {
		const families = await harness.readFonts(REPO, context, (app) =>
			app.commit(SUBJECT),
		);

		expect(families).toEqual({ summary: TEXT, body: TEXT });
	});

	test("sets the message being written, and not the button under it", async (context) => {
		const families = await harness.readFonts(REPO, context, (app) =>
			app.commitForm(),
		);

		expect(families).toEqual({
			summary: TEXT,
			description: TEXT,
			submit: INTERFACE,
		});
	});

	test("sets a review's comments and the replies being written", async (context) => {
		const families = await harness.readFonts(REPO, context, (app) =>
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
		const families = await harness.readFonts(REPO, context, (app) =>
			app.renderedMarkdown(GUIDE, "Run the script.", "just dev"),
		);

		expect(families).toEqual({ paragraph: TEXT, code: CODE });
	});
});
