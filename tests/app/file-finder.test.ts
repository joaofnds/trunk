import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const UNTOUCHED = "src/untouched.ts";
const EDITED = "src/edited.ts";
const UNTRACKED = "src/scratch.ts";

const UNTOUCHED_BODY = "const answer = 42;\nexport { answer };\n";

/** One committed file left alone and one carrying an uncommitted edit: the
 *  finder's whole point is that the first is reachable and no diff shows it. */
const ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: UNTOUCHED, content: UNTOUCHED_BODY },
		{ step: "file", path: EDITED, content: "let count = 0;\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: EDITED, content: "let count = 1;\n" },
		{ step: "file", path: UNTRACKED, content: "throwaway\n" },
	],
};

describe("reaching a file no pending change touches", () => {
	afterEach(teardown);

	it("opens its current content from the review panel's finder", async () => {
		const app = await setup({ repo: ONE_EDIT });
		await app.repo.open();
		await app.review.openPanel();

		await app.review.openFileFinder();

		const rows = await waitFor("the finder's rows", () => {
			const listed = app.review.finderRows();
			return listed.length > 0 ? listed : null;
		});
		expect(rows).toEqual([`${EDITED}, changed`, UNTOUCHED]);

		await app.review.findFile("untouched");
		await waitFor("the narrowed list", () =>
			app.review.finderRows().length === 1 ? true : null,
		);
		await app.review.openTopFinderRow();

		const shown = await waitFor("the file's content in the pane", () => {
			const lines = app.diffPane.contextLines();
			return lines.length > 0 ? lines : null;
		});
		expect(shown).toEqual(["const answer = 42;", "export { answer };"]);
	});

	it("opens no history beside the file picked to comment on", async () => {
		const app = await setup({ repo: ONE_EDIT });
		await app.repo.open();
		await app.review.openPanel();
		await app.review.openFileFinder();
		await app.review.findFile("untouched");
		await waitFor("the narrowed list", () =>
			app.review.finderRows().length === 1 ? true : null,
		);

		await app.review.openTopFinderRow();

		await waitFor("the file's content in the pane", () =>
			app.diffPane.contextLines().length > 0 ? true : null,
		);
		expect(app.fileHistory.listed()).toBe(false);
	});

	it("offers no comment gesture until a line is selected", async () => {
		const app = await setup({ repo: ONE_EDIT });
		await app.repo.open();
		await app.review.openPanel();
		await app.review.openFileFinder();
		await app.review.findFile("untouched");
		await waitFor("the narrowed list", () =>
			app.review.finderRows().length === 1 ? true : null,
		);
		await app.review.openTopFinderRow();
		await waitFor("the file's content in the pane", () => {
			const lines = app.diffPane.contextLines();
			return lines.length > 0 ? lines : null;
		});

		// The review panel stays mounted, hidden, under the diff, and a hidden
		// control offers nothing.
		const commentButtons = [...document.querySelectorAll("button")].filter(
			(button) =>
				button.closest("[hidden]") === null &&
				/comment/i.test(button.textContent ?? ""),
		);
		expect(commentButtons).toEqual([]);
	});
});

/** A file changed by a later commit than the one that added it, so its
 *  history lists two changes, beside an edit that keeps the finder from
 *  listing one file alone. */
const TUNED_LATER: RepoSpec = {
	steps: [
		{ step: "file", path: UNTOUCHED, content: UNTOUCHED_BODY },
		{ step: "file", path: EDITED, content: "let count = 0;\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: UNTOUCHED,
			content: "const answer = 43;\nexport { answer };\n",
		},
		{ step: "commit", message: "tune the answer" },
		{ step: "file", path: EDITED, content: "let count = 1;\n" },
	],
};

describe("finding a file's history by name", () => {
	afterEach(teardown);

	it("lists the history of the file the reader picks, outside review", async () => {
		const app = await setup({ repo: TUNED_LATER });
		await app.repo.open();

		await app.events.fileHistoryChosen();
		await app.fileHistory.findFile("untouched");

		const changes = await app.fileHistory.changes();
		expect(changes.map((change) => change.summary)).toEqual([
			"tune the answer",
			"base",
		]);
	});

	it("shows the picked file's current content beside its history", async () => {
		const app = await setup({ repo: TUNED_LATER });
		await app.repo.open();

		await app.events.fileHistoryChosen();
		await app.fileHistory.findFile("untouched");

		const shown = await waitFor("the file's content in the pane", () => {
			const lines = app.diffPane.contextLines();
			return lines.length > 0 ? lines : null;
		});
		expect(shown).toEqual(["const answer = 43;", "export { answer };"]);
	});

	it("lists the history of the file the reader picks while a review holds the window", async () => {
		const app = await setup({ repo: TUNED_LATER });
		await app.repo.open();
		await app.review.openPanel();

		await app.events.fileHistoryChosen();
		await app.fileHistory.findFile("untouched");

		const changes = await app.fileHistory.changes();
		expect(changes.map((change) => change.summary)).toEqual([
			"tune the answer",
			"base",
		]);
	});

	it("stays shut while the rebase preview covers the view", async () => {
		const app = await setup({ repo: TUNED_LATER });
		await app.repo.open();
		await app.repo.contextMenu("base");
		app.contextMenu.choose("Interactive Rebase...");
		await app.rebaseEditor.rows();

		await app.events.fileHistoryChosen();
		// Find, chosen after it, opens only once the earlier command has been
		// heard, so its field on screen means the finder had its chance.
		await app.events.searchToggle();
		await app.search.query("tune");

		expect(app.fileHistory.finderOpen()).toBe(false);
	});
});
