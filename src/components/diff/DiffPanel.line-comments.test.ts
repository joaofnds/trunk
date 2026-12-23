import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	fullFileGutterOf,
	gutterOf,
	pressLine,
	selectionComment,
	selectLines,
} from "../../__tests__/helpers/diff-lines.js";
import { mergeCommit } from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	flushPrefs,
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/shown-diff.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const addedFileDiff: FileDiff = {
	path: "src/new-file.ts",
	old_path: null,
	status: "Added",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -0,0 +1,2 @@",
			old_start: 0,
			old_lines: 0,
			new_start: 1,
			new_lines: 2,
			lines: [
				{
					origin: "Add",
					content: "export const a = 1;",
					old_lineno: null,
					new_lineno: 1,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "export const b = 2;",
					old_lineno: null,
					new_lineno: 2,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

describe("DiffPanel comments on lines", () => {
	it("offers a comment on the lines selected in a commit", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();

		const commentBtn = screen.getByRole("button", {
			name: /^Comment Lines \(/,
		}) as HTMLButtonElement;
		expect(commentBtn).toBeTruthy();
		expect(commentBtn.disabled).toBe(false);
	});

	it("says why a merge commit's hunks take no comment", async () => {
		await showDiff({
			commitDetail: mergeCommit,
			diffKind: "commit",
			repoPath: "/repo",
		});

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();

		const commentBtn = screen.getByRole("button", {
			name: /^Comment Lines \(/,
		}) as HTMLButtonElement;
		expect(commentBtn).toHaveAttribute("aria-disabled", "true");
		expect(commentBtn).toHaveAccessibleDescription(
			"Diff comments aren't available on merge commits",
		);
	});

	it("offers a comment on lines of a merge commit's whole file", async () => {
		await showDiff({
			commitDetail: mergeCommit,
			diffKind: "commit",
			repoPath: "/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});

		await fireEvent.click(fullFileGutterOf("const x = 2;"));
		await tick();

		const commentBtn = screen.getByRole("button", {
			name: /^Comment on \d+ lines?$/,
		}) as HTMLButtonElement;
		expect(commentBtn.disabled).toBe(false);
	});

	it("offers a comment on the lines of an added file", async () => {
		await showCommitDiff({
			fileDiffs: [addedFileDiff],
		});

		await fireEvent.mouseDown(gutterOf("export const a = 1;"));
		await tick();

		const commentBtn = screen.getByRole("button", {
			name: /^Comment Lines \(/,
		}) as HTMLButtonElement;
		expect(commentBtn.disabled).toBe(false);
	});

	it("asks before switching a dirty comment to a new range, and keeps the comment when the user cancels", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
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
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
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
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "unsaved note" },
		});

		await view.rerender({ reviewFilter: "none" });

		expect(screen.getByRole("textbox")).toHaveValue("unsaved note");
	});

	it("extends the comment's range on a shift-press, keeping the text", async () => {
		await showCommitDiff();
		await pressLine("const x = 2;");
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "keep me" },
		});

		await fireEvent.mouseDown(gutterOf("const y = 3;"), { shiftKey: true });
		await fireEvent.mouseUp(window);

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
		expect(screen.getByRole("textbox")).toHaveValue("keep me");
		expect(host.dialog.questions).toEqual([]);
	});

	it("offers the shift extension only on a comment opened from selected lines", async () => {
		await showCommitDiff();

		await fireEvent.click(screen.getByRole("button", { name: "Comment Hunk" }));
		expect(await screen.findByRole("textbox")).toBeTruthy();
		expect(screen.queryByText(/to extend/)).toBeNull();

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
		await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
		await pressLine("const x = 2;");
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);

		expect(await screen.findByText(/to extend/)).toBeTruthy();
	});

	it("extends a full-file comment's range on a shift-click, keeping the text", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});
		await fireEvent.click(fullFileGutterOf("const x = 2;"));
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment on \d+ lines?$/ }),
		);
		await fireEvent.input(await screen.findByRole("textbox"), {
			target: { value: "keep me" },
		});
		expect(screen.getByText(/to extend/)).toBeTruthy();

		await fireEvent.click(fullFileGutterOf("const y = 3;"), { shiftKey: true });

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
		expect(screen.getByRole("textbox")).toHaveValue("keep me");
	});

	it("names a whole-file comment as on the file and offers no extension", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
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

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
	});

	it("names only the new-side line when a comment covers a replacement", async () => {
		await showCommitDiff();
		await selectLines("const x = 1;", "const x = 2;");

		expect(selectionComment()).toHaveAccessibleName("Comment on 1 line");
	});

	it("counts the lines between separately picked endpoints", async () => {
		await showCommitDiff();

		await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });
		await fireEvent.keyDown(gutterOf("export { x };"), { key: "Enter" });

		expect(selectionComment()).toHaveAccessibleName("Comment on 3 lines");
	});

	it("opens a comment on the selection when C is pressed", async () => {
		await showCommitDiff();
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.keyDown(window, { key: "c" });

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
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

		expect(await screen.findByText("Comments on lines 2-4")).toBeTruthy();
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

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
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

		expect(await screen.findByText("Comments on lines 2-3")).toBeTruthy();
	});

	async function openComposerOnAddLine() {
		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);
		await tick();
	}

	async function submitComposer(note: string) {
		const textarea = screen.getByRole("textbox") as HTMLTextAreaElement;
		await fireEvent.input(textarea, { target: { value: note } });
		await tick();
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await flushPrefs();
	}

	it("creates no review when the composer opens", async () => {
		await showCommitDiff();

		await openComposerOnAddLine();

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
		await openComposerOnAddLine();

		await submitComposer("first note");

		expect(host.commands).toContain("add_thread");
	});

	it("submits a comment while review threads are hidden", async () => {
		await showCommitDiff({ reviewFilter: "none" });
		await openComposerOnAddLine();

		await submitComposer("note while hidden");

		expect(host.commands).toContain("add_thread");
	});
});
