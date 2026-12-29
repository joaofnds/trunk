import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import {
	openComposerOnAddedLine,
	submitComposer,
} from "../../__tests__/helpers/diff/comment-on-added-line.js";
import {
	fullFileGutterOf,
	gutterOf,
	pressLine,
	selectionComment,
	selectLines,
} from "../../__tests__/helpers/diff/diff-lines.js";
import { mergeCommit } from "../../__tests__/helpers/diff/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff/diff-panel-host.js";
import {
	flushPrefs,
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/diff/shown-diff.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { FileDiff } from "../../lib/command-replies.js";
import DiffPanel from "./DiffPanel.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const addedFileDiff: FileDiff = {
	...changedFile(
		[
			hunkWith("@@ -0,0 +1,2 @@", [
				added("export const a = 1;", 1),
				added("export const b = 2;", 2),
			]),
		],
		"src/new-file.ts",
	),
	status: "New",
};

describe(DiffPanel, () => {
	describe("comments on lines", () => {
		it("offers a comment on the lines selected in a commit", async () => {
			await showCommitDiff();

			await fireEvent.mouseDown(gutterOf("const x = 2;"));
			await tick();

			const commentButton = screen.getByRole("button", {
				name: /^Comment lines \(/,
			}) as HTMLButtonElement;
			expect(commentButton).toBeEnabled();
		});

		it("says why a merge commit's hunks take no comment", async () => {
			await showDiff({
				commitDetail: mergeCommit,
				kind: "commit",
				repoPath: "/repo",
			});

			await fireEvent.mouseDown(gutterOf("const x = 2;"));
			await tick();

			const commentButton = screen.getByRole("button", {
				name: /^Comment lines \(/,
			}) as HTMLButtonElement;
			expect(commentButton).toBeDisabled();
			expect(commentButton).toHaveAccessibleDescription(
				"Diff comments aren't available on merge commits",
			);
		});

		it("offers a comment on lines of a merge commit's whole file", async () => {
			await showDiff({
				commitDetail: mergeCommit,
				kind: "commit",
				repoPath: "/repo",
				contentMode: "full",
			});

			await fireEvent.click(fullFileGutterOf("const x = 2;"));
			await tick();

			const commentButton = screen.getByRole("button", {
				name: /^Comment on \d+ Lines?$/,
			}) as HTMLButtonElement;
			expect(commentButton).toBeEnabled();
		});

		it.each(["commit", "unstaged", "staged", "current_file"] as const)(
			"opens a comment on a line of a %s file shown whole",
			async (kind) => {
				await showCommitDiff({ kind, contentMode: "full" });
				await fireEvent.click(fullFileGutterOf("const x = 2;"));

				await press("Comment on 1 Line");

				expect(screen.getByRole("textbox", { name: "Comment" })).toBeVisible();
			},
		);

		it("offers a comment on the lines of an added file", async () => {
			await showCommitDiff({
				file: addedFileDiff,
			});

			await fireEvent.mouseDown(gutterOf("export const a = 1;"));
			await tick();

			const commentButton = screen.getByRole("button", {
				name: /^Comment lines \(/,
			}) as HTMLButtonElement;
			expect(commentButton).toBeEnabled();
		});

		it("asks before switching a dirty comment to a new range, and keeps the comment when the user cancels", async () => {
			await showCommitDiff();

			await fireEvent.mouseDown(gutterOf("const x = 2;"));
			await tick();
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment lines \(/ }),
			);
			await tick();
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "unsaved note" },
			});

			await fireEvent.mouseDown(gutterOf("const y = 3;"));

			await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
			expect(screen.getByRole("textbox")).toHaveValue("unsaved note");
		});

		it("deletes the saved draft of a comment the user discards for another range", async () => {
			host.dialog.confirms();
			await showCommitDiff();
			await fireEvent.mouseDown(gutterOf("const x = 2;"));
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment lines \(/ }),
			);
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "unsaved note" },
			});

			await fireEvent.mouseDown(gutterOf("const y = 3;"));

			await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
			expect(host.sent("delete_draft")).toContainEqual({ path: "/repo" });
		});

		it("keeps an open comment's draft while review threads are hidden", async () => {
			const view = await showCommitDiff();
			await pressLine("const x = 2;");
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment lines \(/ }),
			);
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "unsaved note" },
			});

			await view.rerender({ review: { filter: "none" } });

			expect(screen.getByRole("textbox")).toHaveValue("unsaved note");
		});

		it("extends the comment's range on a shift-press, keeping the text", async () => {
			await showCommitDiff();
			await pressLine("const x = 2;");
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment lines \(/ }),
			);
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "keep me" },
			});

			await fireEvent.mouseDown(gutterOf("const y = 3;"), { shiftKey: true });
			await fireEvent.mouseUp(window);

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
			expect(screen.getByRole("textbox")).toHaveValue("keep me");
			expect(host.dialog.questions).toEqual([]);
		});

		it("offers the shift extension only on a comment opened from selected lines", async () => {
			await showCommitDiff();

			await fireEvent.click(
				screen.getByRole("button", { name: "Comment hunk" }),
			);
			expect(await screen.findByRole("textbox")).toBeTruthy();
			expect(screen.queryByText(/to extend/)).toBeNull();

			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
			await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
			await pressLine("const x = 2;");
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment lines \(/ }),
			);

			expect(await screen.findByText(/to extend/)).toBeTruthy();
		});

		it("extends a full-file comment's range on a shift-click, keeping the text", async () => {
			await showDiff({
				kind: "unstaged",
				repoPath: "/test/repo",
				contentMode: "full",
			});
			await fireEvent.click(fullFileGutterOf("const x = 2;"));
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment on \d+ Lines?$/ }),
			);
			await fireEvent.input(await screen.findByRole("textbox"), {
				target: { value: "keep me" },
			});
			expect(screen.getByText(/to extend/)).toBeTruthy();

			await fireEvent.click(fullFileGutterOf("const y = 3;"), {
				shiftKey: true,
			});

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
			expect(screen.getByRole("textbox")).toHaveValue("keep me");
		});

		it("names a whole-file comment as on the file and offers no extension", async () => {
			await showDiff({
				kind: "unstaged",
				repoPath: "/test/repo",
				contentMode: "full",
			});

			await fireEvent.click(
				screen.getByRole("button", { name: "Comment file" }),
			);
			await flushPrefs();

			expect(screen.getByText("Comment on this file")).toBeInTheDocument();
			expect(screen.queryByText(/to extend/)).toBeNull();
		});

		it("draws no comment control on a line", async () => {
			await showCommitDiff();

			expect(
				screen.queryAllByRole("button", {
					name: /^Comment on (removed )?line/,
					hidden: true,
				}),
			).toEqual([]);
		});

		it("comments on the selection from the action on its last line", async () => {
			await showCommitDiff();
			await selectLines("const x = 2;", "const y = 3;");

			await fireEvent.click(selectionComment());

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
		});

		it("names only the new-side line when a comment covers a replacement", async () => {
			await showCommitDiff();
			await selectLines("const x = 1;", "const x = 2;");

			expect(selectionComment()).toHaveAccessibleName("Comment on 1 Line");
		});

		it("counts the lines between separately picked endpoints", async () => {
			await showCommitDiff();

			await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });
			await fireEvent.keyDown(gutterOf("export { x };"), { key: "Enter" });

			expect(selectionComment()).toHaveAccessibleName("Comment on 3 Lines");
		});

		it("counts on the hunk's heading the lines the comment lands on", async () => {
			await showCommitDiff();

			await selectLines("const x = 1;", "const x = 2;");

			expect(
				screen.getByRole("button", { name: "Comment lines (1)" }),
			).toBeInTheDocument();
		});

		it("keeps the heading's count while the comment on the selection is open", async () => {
			await showCommitDiff();
			await selectLines("const x = 1;", "const x = 2;");

			await fireEvent.click(selectionComment());

			await screen.findByRole("textbox");
			expect(
				screen.getByRole("button", { name: "Comment lines (1)" }),
			).toBeInTheDocument();
		});

		it("opens a comment on the selection when C is pressed", async () => {
			await showCommitDiff();
			await selectLines("const x = 2;", "const y = 3;");

			await fireEvent.keyDown(window, { key: "c" });

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
		});

		it("opens no comment when C is pressed without a selection", async () => {
			await showCommitDiff();

			await fireEvent.keyDown(window, { key: "c" });
			await tick();

			expect(screen.queryByRole("textbox")).toBeNull();
		});

		it("extends the comment's range onto a context line on a shift-press, keeping the text", async () => {
			await showCommitDiff();
			await selectLines("const x = 2;", "const x = 2;");
			await fireEvent.click(selectionComment());
			await fireEvent.input(await screen.findByRole("textbox"), {
				target: { value: "keep me" },
			});

			await fireEvent.mouseDown(gutterOf("export { x };"), { shiftKey: true });
			await fireEvent.mouseUp(window);

			expect(await screen.findByText("Comment on lines 2–4")).toBeTruthy();
			expect(screen.getByRole("textbox")).toHaveValue("keep me");
			expect(host.dialog.questions).toEqual([]);
		});

		it("shrinks the comment's range on a shift-press of a line inside it, keeping the text", async () => {
			await showCommitDiff();
			await selectLines("const x = 2;", "export { x };");
			await fireEvent.click(selectionComment());
			await fireEvent.input(await screen.findByRole("textbox"), {
				target: { value: "keep me" },
			});

			await fireEvent.mouseDown(gutterOf("const y = 3;"), { shiftKey: true });
			await fireEvent.mouseUp(window);

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
			expect(screen.getByRole("textbox")).toHaveValue("keep me");
		});

		it("measures the comment's new range from the line clicked first, not the last shift-press", async () => {
			await showCommitDiff();
			await pressLine("const x = 2;");
			await fireEvent.mouseDown(gutterOf("export { x };"), { shiftKey: true });
			await fireEvent.mouseUp(window);
			await fireEvent.click(selectionComment());

			await fireEvent.mouseDown(gutterOf("const y = 3;"), { shiftKey: true });
			await fireEvent.mouseUp(window);

			expect(await screen.findByText("Comment on lines 2–3")).toBeTruthy();
		});

		it("creates no review when the composer opens", async () => {
			await showCommitDiff();

			await openComposerOnAddedLine();

			expect(screen.getByRole("textbox")).toBeTruthy();
			expect(host.commands).toEqual(
				expect.not.arrayContaining([
					"create_review",
					"add_thread",
					"add_commit_thread",
				]),
			);
		});

		it("creates the review by submitting the comment", async () => {
			await showCommitDiff();
			await openComposerOnAddedLine();

			await submitComposer("first note");

			expect(host.commands).toContain("add_thread");
		});

		it("submits a comment while review threads are hidden", async () => {
			await showCommitDiff({ review: { filter: "none" } });
			await openComposerOnAddedLine();

			await submitComposer("note while hidden");

			expect(host.commands).toContain("add_thread");
		});
	});
});
