import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor, waitForSome } from "./harness/wait.js";
import { RENAMED_WITH_ONE_EDIT } from "./histories/renamed-file.js";

const REFLOWED_PARAGRAPH: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "core.md",
			content:
				"- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n" +
				"  wins over this skill. A language file wins over this core file. The doctrine holds\n" +
				"  the reasons at principle level and wins where this skill seems to differ from it.\n",
		},
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: "core.md",
			content:
				"- On conflict, the more specific rule governs. A language file wins over this core\n" +
				"  file. The doctrine holds the reasons at principle level and wins where this skill\n" +
				"  seems to differ from it.\n",
		},
	],
};

/** A rename left uncommitted: `git add -A` is what pairs a rename in
 *  the first place, so this is the smallest fixture that reaches the staged
 *  section with `old_path` set. */
const RENAMED_UNCOMMITTED: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: "export const value = 1;\n" },
		{ step: "commit", message: "add util" },
		{ step: "removeFile", path: "src/util.ts" },
		{
			step: "file",
			path: "src/math-util.ts",
			content: "export const value = 1;\n",
		},
	],
};

const TWO_EDITED_FILES: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "file", path: "b.txt", content: "b\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "a.txt", content: "a\nalpha\n" },
		{ step: "file", path: "b.txt", content: "b\nbeta\n" },
	],
};

const ENDINGS_CHANGED: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "notes.txt", content: "one\r\ntwo\nthree" },
	],
};

describe("the diff surfaces", () => {
	afterEach(teardown);

	it("says at a line's end what changed about its line break", async () => {
		const app = await setup({ repo: ENDINGS_CHANGED });
		await app.repo.open();
		await app.staging.open();

		await app.staging.openFile("notes.txt");

		await expect(
			waitForSome("the notes", () => app.diffPane.endingNotes()),
		).resolves.toEqual([
			{ line: "one", note: "LF" },
			{ line: "one", note: "CRLF" },
			{ line: "three", note: "No newline at end of file" },
		]);
	});

	it("shows the working-tree edit unstaged and, once staged, the staged side", async () => {
		const app = await setup({ repo: TWO_EDITED_FILES });
		await app.repo.open();
		await app.staging.open();

		await app.staging.openFile("b.txt");

		await expect(
			waitForSome("the unstaged diff of b.txt", () => app.staging.addedLines()),
		).resolves.toEqual(["beta"]);

		await app.staging.stageFile("a.txt");
		await app.staging.openStagedFile("a.txt");

		await waitFor(
			"the staged diff of a.txt",
			() => app.staging.addedLines()[0] === "alpha",
		);
		expect(app.staging.addedLines()).toEqual(["alpha"]);
	});

	it("emphasizes only the removed sentence when a deletion reflows a paragraph", async () => {
		const app = await setup({ repo: REFLOWED_PARAGRAPH });
		await app.repo.open();
		await app.staging.open();

		await app.staging.openFile("core.md");
		await waitForSome("the core.md diff", () => app.staging.removedLines());

		const removedWords = app.staging
			.emphasizedRemoved()
			.join(" ")
			.split(/\s+/)
			.filter(Boolean)
			.join(" ");
		expect(removedWords).toBe(
			"The repo's own AGENTS.md or CLAUDE.md wins over this skill.",
		);
		expect(app.staging.emphasizedAdded()).toEqual([]);
	});

	it("lists a renamed file once, naming both paths, and diffs only the changed line", async () => {
		const app = await setup({ repo: RENAMED_WITH_ONE_EDIT });
		await app.repo.open();

		await app.repo.selectCommit("rename a file and edit one line");

		await expect(
			waitForSome("the commit's file list", () => app.commitDetail.files()),
		).resolves.toEqual(["R util.ts → math-util.ts src"]);

		await app.commitDetail.openFile("src/math-util.ts");

		await expect(
			waitForSome("the renamed file's diff", () => app.staging.addedLines()),
		).resolves.toEqual(["export const value7 = 7 + offset;"]);
		expect(app.staging.removedLines()).toEqual(["export const value7 = 7;"]);
	});

	it("offers both of a renamed file's paths in its context menu", async () => {
		const app = await setup({ repo: RENAMED_WITH_ONE_EDIT });
		await app.repo.open();

		await app.repo.selectCommit("rename a file and edit one line");
		await app.commitDetail.openFileMenu("src/math-util.ts");

		expect(app.contextMenu.items().map((item) => item.label)).toEqual([
			"Show File History",
			"Copy Relative Path",
			"Copy Absolute Path",
			"Copy Old Relative Path",
			"Copy Old Absolute Path",
		]);

		app.contextMenu.choose("Copy Old Relative Path");
		expect(app.clipboard.text).toBe("src/util.ts");
	});

	it("confirms a path copied from a commit's file", async () => {
		const app = await setup({ repo: RENAMED_WITH_ONE_EDIT });
		await app.repo.open();
		await app.repo.selectCommit("rename a file and edit one line");
		await app.commitDetail.openFileMenu("src/math-util.ts");

		app.contextMenu.choose("Copy Old Relative Path");

		await waitFor("the copy's confirmation", () =>
			app.toasts().includes("Copied src/util.ts"),
		);
	});

	it("tells the user when the clipboard refuses a commit file's path", async () => {
		const app = await setup({ repo: RENAMED_WITH_ONE_EDIT });
		await app.repo.open();
		await app.repo.selectCommit("rename a file and edit one line");
		await app.commitDetail.openFileMenu("src/math-util.ts");
		app.clipboard.refuseWrites("clipboard is locked");

		app.contextMenu.choose("Copy Old Relative Path");

		await waitFor("the failure's toast", () =>
			app.toasts().includes("Could not copy: clipboard is locked"),
		);
	});

	it("tells the user when the clipboard refuses a staged file's path", async () => {
		const app = await setup({ repo: RENAMED_UNCOMMITTED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.stageEverything();
		await app.staging.stagedFileContextMenu("src/math-util.ts");
		app.clipboard.refuseWrites("clipboard is locked");

		app.contextMenu.choose("Copy Old Relative Path");

		await waitFor("the failure's toast", () =>
			app.toasts().includes("Could not copy: clipboard is locked"),
		);
	});

	it("offers both of a staged renamed file's paths in its context menu", async () => {
		const app = await setup({ repo: RENAMED_UNCOMMITTED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.stageEverything();

		await app.staging.stagedFileContextMenu("src/math-util.ts");

		expect(app.contextMenu.items().map((item) => item.label)).toEqual([
			"Show File History",
			"Copy Relative Path",
			"Copy Absolute Path",
			"Copy Old Relative Path",
			"Copy Old Absolute Path",
			"Unstage File",
		]);

		app.contextMenu.choose("Copy Old Relative Path");
		expect(app.clipboard.text).toBe("src/util.ts");
	});
});
