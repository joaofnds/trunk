import { screen } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { added, removed } from "../../__tests__/helpers/changed-file.js";
import { pressLine } from "../../__tests__/helpers/diff/diff-lines.js";
import { testDiff } from "../../__tests__/helpers/diff/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff/diff-panel-host.js";
import { FakeWorkingTree } from "../../__tests__/helpers/diff/fake-working-tree.svelte.js";
import { showDiff } from "../../__tests__/helpers/diff/shown-diff.js";
import { hunkOf } from "../../__tests__/helpers/hunk-of.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { FileDiff } from "../../lib/command-replies.js";
import DiffPanel from "./DiffPanel.svelte";

const PATH = "src/main.ts";
const NOTHING_DONE =
	"src/main.ts changed since its diff was shown, so nothing was done.";
const STALE = `${NOTHING_DONE} The diff now shows the file as it is.`;

const fileWith = (...hunks: FileDiff["hunks"]): FileDiff => ({
	...testDiff,
	hunks,
});

const rewrite = {
	...hunkOf("@@ -20,1 +20,1 @@"),
	fingerprint: "rewrite",
	lines: [removed("old twenty", 20), added("new twenty", 20)],
};
const oneHunk = fileWith(rewrite);
const anotherFile = {
	...fileWith({
		...hunkOf("@@ -30,0 +30,1 @@"),
		fingerprint: "another",
		lines: [added("new thirty", 30)],
	}),
	path: "src/other.ts",
};
const twoHunks = fileWith(
	{
		...hunkOf("@@ -1,1 +1,1 @@"),
		fingerprint: "first",
		lines: [added("first hunk", 1)],
	},
	{
		...hunkOf("@@ -20,1 +20,1 @@"),
		fingerprint: "second",
		lines: [added("second hunk", 20)],
	},
);

const hunkActions = [
	["Stage Hunk", "unstaged", "stage_hunk", "stage"],
	["Unstage Hunk", "staged", "unstage_hunk", "unstage"],
	["Discard Hunk", "unstaged", "discard_hunk", "discard"],
] as const;

const lineActions = [
	["Stage Lines (1)", "unstaged", "stage_lines", "stage"],
	["Unstage Lines (1)", "staged", "unstage_lines", "unstage"],
	["Discard Lines (1)", "unstaged", "discard_lines", "discard"],
] as const;

describe(DiffPanel, () => {
	let host: RepositoryReadHost;
	let tree: FakeWorkingTree;

	beforeEach(() => {
		host = diffPanelHost();
		host.dialog.confirms();
		tree = new FakeWorkingTree();
	});

	const showWork = (kind: "unstaged" | "staged", file = oneHunk) =>
		showDiff({
			file: file,
			kind,
			repoPath: "/test/repo",
			workingTree: tree,
		});

	const pressOnHunk = async (name: string, at: number) => {
		screen.getAllByRole("button", { name })[at].click();
		await repliesShown();
	};

	describe.each(hunkActions)("%s", (name, side, command, action) => {
		it("sends the hunk it was pressed on", async () => {
			await showWork(side, twoHunks);

			await pressOnHunk(name, 1);

			expect(host.sent(command)).toEqual([
				expect.objectContaining({
					path: "/test/repo",
					filePath: PATH,
					hunk: { old_start: 20, fingerprint: "second" },
				}),
			]);
		});

		it("takes no second press until the diff is read again", async () => {
			tree.holdReading();
			await showWork(side, twoHunks);
			await pressOnHunk(name, 0);

			await pressOnHunk(name, 1);

			expect(host.count(command)).toBe(1);
		});

		it("takes another press once the diff is read again", async () => {
			const answer = tree.holdReading();
			await showWork(side, twoHunks);
			await pressOnHunk(name, 0);
			await answer();

			await pressOnHunk(name, 1);

			expect(host.count(command)).toBe(2);
		});

		it("stays on a file it leaves a change in", async () => {
			host.seedResponse(command, { file_still_changed: true });
			await showWork(side);

			await press(name);

			expect(tree.landed).toEqual([{ path: PATH, side, emptiedBy: undefined }]);
		});

		it("moves on from a file it leaves no change in", async () => {
			host.seedResponse(command, { file_still_changed: false });
			await showWork(side);

			await press(name);

			expect(tree.landed).toEqual([{ path: PATH, side, emptiedBy: action }]);
		});

		it("has the diff read again and says nothing was done on a file that changed since", async () => {
			host.refuses(command, { code: "stale_hunk", message: "stale" });
			await showWork(side);

			await press(name);

			expect(tree.landed).toHaveLength(1);
			expect(errorsShown()).toEqual([STALE]);
		});
	});

	describe.each(lineActions)("%s", (name, side, command, action) => {
		it("stays on a file it leaves a change in", async () => {
			host.seedResponse(command, { file_still_changed: true });
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(tree.landed).toEqual([{ path: PATH, side, emptiedBy: undefined }]);
		});

		it("moves on from a file it leaves no change in", async () => {
			host.seedResponse(command, { file_still_changed: false });
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(tree.landed).toEqual([{ path: PATH, side, emptiedBy: action }]);
		});

		it("lets go of the lines it acted on", async () => {
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(screen.queryByRole("button", { name })).toBeNull();
		});

		it("keeps the lines selected for another try when it fails", async () => {
			host.refuses(command, {
				code: "git_error",
				message: "index.lock exists",
			});
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(errorsShown()).toEqual(["index.lock exists"]);
			expect(screen.getByRole("button", { name })).toBeInTheDocument();
		});

		it("has the diff read again, lets go of the lines and says nothing was done on a file that changed since", async () => {
			host.refuses(command, { code: "stale_hunk", message: "stale" });
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(tree.landed).toHaveLength(1);
			expect(errorsShown()).toEqual([STALE]);
			expect(screen.queryByRole("button", { name })).toBeNull();
		});

		it("does not claim to show a file that changed since once another is open", async () => {
			const refused = host.holdNextReply(command);
			await showWork(side);
			await pressLine("new twenty");
			await press(name);
			tree.showAnotherFile();

			refused.reject({ code: "stale_hunk", message: "stale" });
			await repliesShown();

			expect(errorsShown()).toEqual([NOTHING_DONE]);
		});

		it("lets go of the lines once it is done", async () => {
			await showWork(side);
			await pressLine("new twenty");

			await press(name);

			expect(screen.queryByRole("button", { name })).toBeNull();
		});

		it("keeps the lines selected in another file while it ran", async () => {
			const reply = host.holdNextReply(command);
			const view = await showWork(side);
			await pressLine("new twenty");
			await press(name);
			await view.rerender({ file: anotherFile });
			await pressLine("new thirty");

			reply.release({ file_still_changed: true });
			await repliesShown();

			expect(screen.getByRole("button", { name })).toBeInTheDocument();
		});
	});

	describe("when the diff is read again while the user is asked to confirm", () => {
		// An editor inserted a line at the top, so the hunk the user saw is now the
		// second one, a line further down.
		const readAgain = fileWith(
			{ ...hunkOf("@@ -0,0 +1,1 @@"), lines: [added("new one", 1)] },
			{
				...rewrite,
				...hunkOf("@@ -20,1 +21,1 @@"),
				lines: [removed("old twenty", 20), added("new twenty", 21)],
			},
		);
		const shownHunk = { old_start: 20, fingerprint: "rewrite" };

		it("discards the hunk it showed", async () => {
			const view = await showWork("unstaged");
			host.dialog.whileAsking(() => {
				void view.rerender({ file: readAgain });
				flushSync();
			});

			await press("Discard Hunk");

			expect(host.sent("discard_hunk")).toEqual([
				expect.objectContaining({ hunk: shownHunk }),
			]);
		});

		it("discards the lines it counted, on the side they were pressed on", async () => {
			const view = await showWork("unstaged");
			await pressLine("new twenty");
			host.dialog.whileAsking(() => {
				void view.rerender({ kind: "staged", file: readAgain });
				flushSync();
			});

			await press("Discard Lines (1)");

			expect(host.sent("discard_lines")).toEqual([
				expect.objectContaining({ hunk: shownHunk, lineIndices: [1] }),
			]);
			expect(tree.landed).toEqual([
				{ path: PATH, side: "unstaged", emptiedBy: undefined },
			]);
		});
	});
});
