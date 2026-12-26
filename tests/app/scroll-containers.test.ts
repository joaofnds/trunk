import { afterEach, describe, expect, it } from "vitest";
import {
	DIFF_LINE,
	RENDERED_BLOCK,
	SPLIT_HALF,
} from "../../src/__tests__/helpers/diff-parts.js";

import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { openEditedMarkdown } from "./histories/edited-markdown.js";

describe("the diff pane has exactly one vertical scroll container above its content", () => {
	afterEach(teardown);

	it("in the inline hunk view", async () => {
		const app = await openEditedMarkdown();
		expect(app.diffPane.verticalScrollersAbove(DIFF_LINE)).toHaveLength(1);
	});

	it("in the inline full-file view", async () => {
		const app = await openEditedMarkdown();
		await app.diffPane.showFullFile();
		await waitFor("the full file's lines", () =>
			app.staging.addedLines().includes("fresh paragraph") ? true : null,
		);
		await app.settled();
		expect(app.diffPane.verticalScrollersAbove(DIFF_LINE)).toHaveLength(1);
	});

	it("in the side-by-side view", async () => {
		const app = await openEditedMarkdown();
		await app.diffPane.showSideBySide();
		await waitFor("the split view's lines", () =>
			document.querySelector(SPLIT_HALF) ? true : null,
		);
		await app.settled();
		expect(app.diffPane.verticalScrollersAbove(DIFF_LINE)).toHaveLength(1);
	});

	it("in the rendered markdown view", async () => {
		const app = await openEditedMarkdown();
		await app.diffPane.showRendered();
		await waitFor("the rendered blocks", () =>
			app.diffPane.renderedAdded().length > 0 ? true : null,
		);
		await app.settled();
		expect(app.diffPane.verticalScrollersAbove(RENDERED_BLOCK)).toHaveLength(1);
	});
});
