import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { gutterOf } from "../../__tests__/helpers/diff-lines.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import {
	nonMergeCommit,
	shiftDiffLines,
	testDiff,
} from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	flushPrefs,
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/shown-diff.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import { pathKey } from "../../lib/files/file-status.js";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel comments on a file", () => {
	it.each(["unstaged", "staged", "commit"] as const)(
		"offers a comment on a file of %s changes",
		async (diffKind) => {
			await showDiff({
				diffKind,
				repoPath: "/test/repo",
				selectedPath: pathKey("src/main.ts"),
			});

			expect(
				screen.getByRole("button", { name: "Comment File" }),
			).toBeInTheDocument();
		},
	);

	it("counts the selected file's threads by state in its header", async () => {
		const on = (id: string, path: string, state: "open" | "addressed") =>
			aThread({
				id: aThreadId(id),
				state,
				anchor: {
					commit_oid: "abc123",
					file_path: path,
					source: "Diff",
					side: "New",
					start_line: 2,
					end_line: 2,
				},
			});
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			viewComments: [
				on("t1", "src/main.ts", "open"),
				on("t2", "src/main.ts", "addressed"),
				on("t3", "src/other.ts", "open"),
			],
		});

		expect(
			screen.getByRole("img", {
				name: "2 review comments, 1 open and 1 addressed",
			}),
		).toBeInTheDocument();
	});

	it("shows no count in the header while every thread is hidden", async () => {
		const open = aThread({
			id: aThreadId("t1"),
			state: "open",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: 2,
				end_line: 2,
			},
		});
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			viewComments: [open],
			reviewFilter: "none",
		});

		expect(screen.queryByRole("img", { name: /review comment/ })).toBeNull();
	});

	it("comments on every line the file has after the change", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();

		expect(screen.getByText("Comment on this file")).toHaveAttribute(
			"title",
			"Lines 1-4",
		);
	});

	/** The comment box and the lines of the diff, in the order they appear. */
	function composerAndLines(): string[] {
		return [...document.querySelectorAll(".composer-row, .diff-line")]
			.filter((el) => !el.classList.contains("metrics-probe"))
			.map((el) => (el.classList.contains("diff-line") ? "line" : "composer"));
	}

	it("opens a comment on the whole file above the file's first line", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();

		expect(composerAndLines().slice(0, 2)).toEqual(["composer", "line"]);
	});

	it("opens a comment on the whole file above the hunks in hunk mode", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			onloadfullfile: async () => testDiff,
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();

		expect(composerAndLines().slice(0, 2)).toEqual(["composer", "line"]);
	});

	it("loads the whole file before commenting from hunk mode", async () => {
		const hunkOnlyDiff = shiftDiffLines(testDiff, 39);
		await showDiff({
			fileDiffs: [hunkOnlyDiff],
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			onloadfullfile: async (filePath) =>
				filePath === "src/main.ts" ? testDiff : null,
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();

		expect(screen.getByText("Comment on this file")).toHaveAttribute(
			"title",
			"Lines 1-4",
		);
		expect(screen.getByTitle("Show full file")).toBeInTheDocument();
	});

	it("loads the whole file while a full-mode payload is still pending", async () => {
		const hunkOnlyDiff = shiftDiffLines(testDiff, 39);
		await showDiff({
			fileDiffs: [hunkOnlyDiff],
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
			load: loadWith({ loading: true }),
			onloadfullfile: async () => testDiff,
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();

		expect(screen.getByText("Comment on this file")).toHaveAttribute(
			"title",
			"Lines 1-4",
		);
	});

	it("stretches the comment composer across the diff panel", async () => {
		const { container } = await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();
		const composer = container.querySelector(
			".comment-composer",
		) as HTMLElement;
		const style = getComputedStyle(composer);

		expect(style.width).toBe("100%");
		expect(style.boxSizing).toBe("border-box");
	});

	it("keeps the lines of a comment on a hunk when the diff reloads under it", async () => {
		const { rerender } = await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
		});
		await fireEvent.click(screen.getByRole("button", { name: "Comment Hunk" }));
		await flushPrefs();
		expect(screen.getByText("Comments on lines 2-3")).toBeInTheDocument();

		await rerender({ fileDiffs: [structuredClone(testDiff)] });
		await flushPrefs();

		expect(screen.getByText("Comments on lines 2-3")).toBeInTheDocument();
	});

	it("keeps the full-file comment anchor when the diff reloads mid-compose", async () => {
		const reloadedFile = shiftDiffLines(testDiff, 39);
		const view = await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
			contentMode: "full",
		});
		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		await flushPrefs();
		expect(screen.getByTitle("Lines 1-4")).toBeInTheDocument();

		await view.rerender({ fileDiffs: [reloadedFile] });
		await flushPrefs();

		expect(screen.getByTitle("Lines 1-4")).toBeInTheDocument();
		expect(screen.queryByTitle("Lines 40-43")).not.toBeInTheDocument();
	});

	it("blocks a retained composer after the active review changes", async () => {
		const editorStore = new ReviewEditorStore();
		const composerSession = editorStore.composer();
		const review = { activeReviewId: aReviewId("review-a"), composerSession };
		let view = await showCommitDiff(review);
		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);
		await flushPrefs();

		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "comment from review A" },
		});
		view.unmount();
		view = await showCommitDiff(review);
		expect(screen.getByRole("textbox")).toHaveValue("comment from review A");

		await view.rerender({ activeReviewId: aReviewId("review-b") });

		const submit = screen.getByRole("button", { name: "Add comment" });
		expect(submit).toBeDisabled();
		await fireEvent.click(submit);
		expect(host.commands).not.toContain("add_thread");

		await view.rerender({ activeReviewId: aReviewId("review-a") });
		expect(screen.getByRole("button", { name: "Add comment" })).toBeEnabled();
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await flushPrefs();
		expect(host.commands).toContain("add_thread");
	});

	it("blocks a retained full-file composer when comments are unavailable", async () => {
		const editorStore = new ReviewEditorStore();
		const target = {
			context: "normal" as const,
			kind: "commit" as const,
			commitOid: nonMergeCommit.oid,
			compareBaseOid: "compare-base",
			filePath: "src/main.ts",
		};
		const composerSession = editorStore.composer(target, aReviewId("review-a"));
		composerSession.openFullFile(
			"src/main.ts",
			{
				anchor: {
					commit_oid: nonMergeCommit.oid,
					file_path: "src/main.ts",
					source: "FullFile",
					side: "New",
					start_line: 2,
					end_line: 2,
				},
				cachedExcerpt: "+ const x = 2;",
				wholeFile: false,
			},
			aReviewId("review-a"),
			target,
		);
		await showCommitDiff({
			compareBaseOid: "compare-base",
			selectedPath: pathKey("src/main.ts"),
			activeReviewId: aReviewId("review-a"),
			takesComments: false,
			contentMode: "full",
			composerSession,
			composerTarget: target,
		});

		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "comment on a compare" },
		});
		const submit = screen.getByRole("button", { name: "Add comment" });
		await fireEvent.click(submit);

		expect(submit).toBeDisabled();
		expect(host.commands).not.toContain("add_thread");
	});

	it("hides a retained composer after the diff target changes", async () => {
		const editorStore = new ReviewEditorStore();
		const composerSession = editorStore.composer();
		const view = await showCommitDiff({
			activeReviewId: aReviewId("review-a"),
			composerSession,
		});
		await fireEvent.click(screen.getByRole("button", { name: "Comment Hunk" }));
		await flushPrefs();
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "comment for the first commit" },
		});

		await view.rerender({
			commitDetail: { ...nonMergeCommit, oid: "other-commit" },
		});
		await flushPrefs();

		expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
		expect(composerSession.draft.text).toBe("comment for the first commit");
	});

	it("does not close a replacement target when an older submit resolves", async () => {
		const editorStore = new ReviewEditorStore();
		const targetA = {
			context: "normal" as const,
			kind: "commit" as const,
			commitOid: nonMergeCommit.oid,
			compareBaseOid: null,
			filePath: null,
		};
		const targetB = { ...targetA, commitOid: "other-commit" };
		const sessionA = editorStore.composer(targetA);
		const sessionB = editorStore.composer(targetB);
		const submit = host.holdNextReply("add_thread");
		const view = await showCommitDiff({
			activeReviewId: aReviewId("review-a"),
			composerSession: sessionA,
			composerTarget: targetA,
		});

		await fireEvent.click(screen.getByRole("button", { name: "Comment Hunk" }));
		await flushPrefs();
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "comment for target A" },
		});
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await tick();

		sessionB.openDiff(
			{
				anchor: {
					commit_oid: "other-commit",
					file_path: "src/main.ts",
					source: "Diff",
					side: "New",
					start_line: 2,
					end_line: 2,
				},
				cachedExcerpt: "+ target B",
				wholeFile: false,
			},
			aReviewId("review-a"),
			targetB,
		);
		sessionB.draft.text = "draft for target B";
		await view.rerender({
			commitDetail: { ...nonMergeCommit, oid: "other-commit" },
			composerSession: sessionB,
			composerTarget: targetB,
		});
		await flushPrefs();

		expect(screen.getByRole("textbox")).toHaveValue("draft for target B");
		submit.release(null);
		await flushPrefs();

		expect(screen.getByRole("textbox")).toHaveValue("draft for target B");
		expect(sessionB.draft.text).toBe("draft for target B");
		view.unmount();
	});
});
