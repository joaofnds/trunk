import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	renderedInline,
	renderedSideBySide,
} from "./markdown-wrapping-driver.js";

const FILE = "guide.md";
const PARAGRAPH = "Every sentence of this guide sits on one line. ".repeat(12);
const HEADINGS = Array.from({ length: 24 }, () => "Configuration").join(" | ");
const RULES = Array.from({ length: 24 }, () => "---").join(" | ");
const COMMAND = `deploy ${"--with-a-long-option ".repeat(24)}`;

const NEW_GUIDE: RepoSpec = {
	steps: [
		{ step: "file", path: "initial.txt", content: "base\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `${PARAGRAPH}

| ${HEADINGS} |
| ${RULES} |

\`\`\`
${COMMAND}
\`\`\`
`,
		},
	],
};

describe("long lines of rendered Markdown", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	describe.for([
		{ layout: "inline", opened: renderedInline },
		{ layout: "side by side", opened: renderedSideBySide },
	])("$layout", ({ opened }) => {
		test("wraps a paragraph inside its pane", async (context) => {
			const overrun = await harness.open(
				context,
				opened(NEW_GUIDE, FILE),
				(guide) => guide.paragraphOverrun(),
			);

			expect(overrun).toBe(0);
		});

		test("scrolls a wide table and a long line of code each by itself", async (context) => {
			const scrolls = await harness.open(
				context,
				opened(NEW_GUIDE, FILE),
				(guide) => guide.scrollsSideways(),
			);

			expect(scrolls).toEqual({ pane: false, table: true, code: true });
		});

		test("wraps the code too once the reader wraps lines", async (context) => {
			const scrolls = await harness.open(
				context,
				opened(NEW_GUIDE, FILE),
				async (guide) => {
					await guide.wrapLines();

					return guide.scrollsSideways();
				},
			);

			expect(scrolls).toEqual({ pane: false, table: true, code: false });
		});
	});
});
