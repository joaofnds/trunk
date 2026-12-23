import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const FILE = "src/untouched.ts";
const REPOSITORY: RepoSpec = {
	steps: [
		{
			step: "file",
			path: FILE,
			content: "const answer = 42;\nexport { answer };\n",
		},
		{ step: "file", path: "other.txt", content: "unrelated\n" },
		{ step: "commit", message: "Add files" },
	],
};

describe("a current-file comment under the thread filter", () => {
	afterEach(teardown);

	it("retains its text and line target through hiding threads, leaving and reopening", async () => {
		const app = await setup({ repo: REPOSITORY });
		await openCurrentFile(app);
		await app.composer.selectLine(1);
		await app.composer.commentOnSelection();
		await app.composer.write("name this constant");

		await app.review.hideThreads(
			() => app.composer.draft()?.text === "name this constant",
		);
		await app.review.openPanel();
		await app.review.showThreads(() => !app.fileFinder.isOpen());
		await openCurrentFileFromPanel(app);

		expect(app.composer.draft()).toEqual({
			text: "name this constant",
			range: "Comment on line 1",
		});
		await app.composer.submit();
		await app.review.openPanel();
		const threads = await waitFor("the current-file thread", () => {
			const visible = app.threads.locations();
			return visible.length === 1 ? visible : null;
		});

		expect(threads).toEqual([`${FILE}:L1-L1`]);
		await app.review.copyDoc();
		const doc = await waitFor(
			"the copied current-file review",
			() => app.clipboard.text,
		);
		expect(doc).toContain(`${FILE}:L1-L1`);
		expect(doc).toContain("name this constant");
	});

	it("finishes an accepted submission after its editor is left", async () => {
		const app = await setup({ repo: REPOSITORY });
		await openCurrentFile(app);
		await app.composer.selectLine(2);
		await app.composer.commentOnSelection();
		await app.composer.write("seed the active review");
		await app.composer.submit();
		await app.review.openPanel();
		await waitFor("the active review seed", () =>
			app.threads.locations().length === 1 ? true : null,
		);
		await openCurrentFileFromPanel(app);
		await app.composer.selectLine(1);
		await app.composer.commentOnSelection();
		await app.composer.write("finish this hidden write");
		const write = app.holdNextCommand("add_current_file_thread");
		await app.composer.submit();
		await write.entered();

		await app.review.openPanel();
		await openFileFromPanel(app, "other");
		await app.composer.selectLine(1);
		await app.composer.commentOnSelection();
		await app.composer.write("keep this replacement draft");

		write.release();
		await app.settled();
		expect(app.composer.draft()).toEqual({
			text: "keep this replacement draft",
			range: "Comment on line 1",
		});
		await app.review.openPanel();
		const threads = await waitFor("the submitted current-file thread", () => {
			const visible = app.threads.locations();
			return visible.length === 2 ? visible : null;
		});

		expect(threads).toEqual([`${FILE}:L1-L1`, `${FILE}:L2-L2`]);
	});

	it("shows a resolved current-file thread only in its explicit finder bucket", async () => {
		const app = await setup({ repo: REPOSITORY });
		await openCurrentFile(app);
		await app.composer.selectLine(1);
		await app.composer.commentOnSelection();
		await app.composer.write("resolved current-file note");
		await app.composer.submit();
		await app.review.openPanel();
		await waitFor("the current-file thread", () =>
			app.threads.locations().length === 1 ? true : null,
		);
		await app.threads.markDone();
		await waitFor("the done current-file thread", () =>
			app.threads.states()[0] === "done" ? true : null,
		);
		await app.fileFinder.open();
		await app.fileFinder.find("untouched");
		await waitFor("the resolved file with no default badge", () =>
			app.fileFinder.rows().length === 1 && app.fileFinder.badge() === null
				? true
				: null,
		);

		await app.review.pickPreset(
			"settled",
			() => app.fileFinder.badge()?.count === 1,
		);

		expect(app.fileFinder.badge()).toEqual({
			count: 1,
			tone: "done",
		});
	});
});

type RunningApp = Awaited<ReturnType<typeof setup>>;

async function openCurrentFile(app: RunningApp): Promise<void> {
	await app.repo.open();
	await app.review.openPanel();
	await openCurrentFileFromPanel(app);
}

async function openCurrentFileFromPanel(app: RunningApp): Promise<void> {
	await openFileFromPanel(app, "untouched");
}

async function openFileFromPanel(
	app: RunningApp,
	query: string,
): Promise<void> {
	await app.fileFinder.open();
	await app.fileFinder.find(query);
	await waitFor(`the ${query} file in the finder`, () =>
		app.fileFinder.rows().length === 1 ? true : null,
	);
	await app.fileFinder.openTopRow();
	await waitFor("the current-file contents", () =>
		app.diffPane.contextLines().length > 0 ? true : null,
	);
}
