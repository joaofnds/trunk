import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeFile, makeMergeSides } from "../../__tests__/helpers/factories.js";
import { insideInert } from "../../__tests__/helpers/inert.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	diffScroller,
	RepoViewFiles,
	unchangedFile,
} from "../../__tests__/helpers/repo/repo-view-files.js";
import { loadedFile } from "../../__tests__/helpers/repo-view-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import {
	type StoredReview,
	StoredReviews,
} from "../../__tests__/helpers/stored-reviews.js";
import { toasts } from "../../lib/toast.svelte.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import RepoView from "./RepoView.svelte";

const EMPTY_REVIEW: StoredReview = {
	review: aReview(),
	threads: [],
	commits: [],
};

let host: RepoViewFiles;

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
});

describe(RepoView, () => {
	describe("file finder", () => {
		beforeEach(() => new StoredReviews(host).seed("/repo", EMPTY_REVIEW));
		afterEach(() => {
			setUpdateFrozen(false);
			for (const dialog of document.querySelectorAll("body > dialog")) {
				dialog.remove();
			}
		});
		const file = loadedFile("notes", "file behind the finder");

		it("keeps the file the finder was opened over when Escape dismisses the finder", async () => {
			const view = await host.openRepository({ reviewActive: true });
			await host.pickTrackedFile(file);
			await view.pressReview();
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			const input = await screen.findByLabelText(
				"Find a tracked file to comment on",
			);
			expect(screen.getByRole("dialog")).toBeVisible();

			await fireEvent.keyDown(input, { key: "Escape" });
			expect(screen.queryByRole("dialog")).toBeNull();
			await view.setReviewing(false);

			expect(await screen.findByText("file behind the finder")).toBeVisible();
		});

		it("opens the file history finder in the tab the reader looks at", async () => {
			await host.openRepository();
			host.seedResponse("list_tracked_files", []);

			await host.emit("file-history-find", null);

			expect(
				await screen.findByRole("dialog", { name: "File History" }),
			).toBeVisible();
		});

		it("leaves the file history finder shut in a tab the reader is not looking at", async () => {
			const { rerender } = await host.openRepository();
			await rerender({ tabActive: false });
			host.seedResponse("list_tracked_files", []);

			await host.emit("file-history-find", null);
			await tick();

			expect(screen.queryByRole("dialog", { name: "File History" })).toBeNull();
		});

		it("answers the file history command with nothing while an update holds the window", async () => {
			await host.openRepository();
			host.seedResponse("list_tracked_files", []);
			setUpdateFrozen(true);

			await host.emit("file-history-find", null);
			await repliesShown();

			expect(screen.queryByRole("dialog", { name: "File History" })).toBeNull();
			expect(toasts.items).toEqual([]);
		});

		it("leaves the file history finder shut over another dialog", async () => {
			await host.openRepository();
			host.seedResponse("list_tracked_files", []);
			const other = document.body.appendChild(document.createElement("dialog"));
			other.setAttribute("open", "");
			other.appendChild(document.createElement("button")).focus();

			await host.emit("file-history-find", null);
			await tick();

			expect(screen.queryByRole("dialog", { name: "File History" })).toBeNull();
		});

		it("closes the file on Escape with no overlay up", async () => {
			await host.openRepository({ reviewActive: true });
			await host.pickTrackedFile(file);

			await fireEvent.keyDown(window, { key: "Escape" });

			expect(screen.queryByText("file behind the finder")).toBeNull();
		});
	});

	describe("current file opened over a staging file", () => {
		const files = {
			edited: loadedFile("src/edited", "let count = 1;"),
			untouched: unchangedFile({
				name: "src/untouched",
				content: "const answer = 42;",
			}),
			neighbor: makeFile("src/other.txt"),
		};
		beforeEach(() => new StoredReviews(host).seed("/repo", EMPTY_REVIEW));

		it("keeps the full-file view without requesting a diff when the content mode changes", async () => {
			const { rerender } = await host.showTrackedFileOverStagingFile({
				...files,
				contentMode: "full",
			});
			const before = host.requests.length;

			await rerender({ contentMode: "hunk" });
			await repliesShown();

			expect(document.querySelector('[data-pane="full"]')).not.toBeNull();
			expect(screen.getByText("const answer = 42;")).toBeVisible();
			expect(
				host.requests.slice(before).map(({ cmd }) => cmd),
			).not.toContainEqual(
				expect.stringMatching(
					/^diff_(unstaged|staged|commit_file|compare_file)$/,
				),
			);
		});

		it("withholds the old mode's staging hunks after leaving the view", async () => {
			const { rerender } = await host.showTrackedFileOverStagingFile({
				...files,
				contentMode: "hunk",
			});
			await rerender({ contentMode: "full" });
			const reload = host.holdNextReply("diff_unstaged");

			await fireEvent.click(getByTooltip(document.body, files.edited.path));
			expect(await reload.entered).toMatchObject({
				filePath: files.edited.path,
				options: { showFullFile: true },
			});

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(screen.queryByText("let count = 1;")).toBeNull();

			reload.release(loadedFile("src/edited", "updated file"));
			expect(await screen.findByText("updated file")).toBeVisible();
		});

		it("withholds the earlier staging file's hunks while the next one loads", async () => {
			await host.showTrackedFileOverStagingFile({
				...files,
				contentMode: "hunk",
			});
			const reload = host.holdNextReply("diff_unstaged");

			await fireEvent.click(getByTooltip(document.body, files.neighbor.path));
			expect(await reload.entered).toMatchObject({
				filePath: files.neighbor.path,
			});

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(screen.queryByText("let count = 1;")).toBeNull();

			reload.release(loadedFile("src/other", "neighbor content"));
			expect(await screen.findByText("neighbor content")).toBeVisible();
		});
	});

	describe("review panel", () => {
		it("returns to the diff where it was left", async () => {
			const view = await host.openUnstagedFile(
				loadedFile("notes", "initial content"),
				{ reviewActive: true },
			);
			const scroller = diffScroller();
			scroller.scrollTop = 120;
			await fireEvent.scroll(scroller);

			await view.pressReview();
			expect(insideInert(scroller)).toBe(true);
			await view.setReviewing(false);

			expect(diffScroller()).toBe(scroller);
			expect(scroller.scrollTop).toBe(120);
			expect(insideInert(scroller)).toBe(false);
		});

		it("keeps the diff through an Escape on the panel", async () => {
			const view = await host.openUnstagedFile(
				loadedFile("notes", "initial content"),
				{ reviewActive: true },
			);
			const scroller = diffScroller();
			await view.pressReview();

			await fireEvent.keyDown(window, { key: "Escape" });
			await view.setReviewing(false);

			expect(diffScroller()).toBe(scroller);
			expect(screen.getByText("initial content")).toBeVisible();
		});

		it("leaves the diff's keys to the panel while the panel shows", async () => {
			const file = loadedFile("notes", "first hunk");
			const [second] = loadedFile("notes", "second hunk").hunks;
			const next = {
				...second,
				header: "@@ -40,0 +40,1 @@",
				old_start: 40,
				new_start: 40,
				lines: [{ ...second.lines[0], new_lineno: 40 }],
			};
			const view = await host.openUnstagedFile(
				{ ...file, hunks: [...file.hunks, next] },
				{ reviewActive: true },
			);
			const scroller = diffScroller();
			await view.pressReview();

			await fireEvent.keyDown(window, { key: "]" });
			expect(scroller.scrollTop).toBe(0);
			await view.setReviewing(false);
			await fireEvent.keyDown(window, { key: "]" });

			expect(scroller.scrollTop).toBeGreaterThan(0);
		});

		it("keeps the merge editor mounted under the panel", async () => {
			host.seedStatus({ conflicted: [makeFile("notes.txt", "Conflicted")] });
			host.seedResponse("get_merge_sides", makeMergeSides());
			const view = await host.openRepository({ reviewActive: true });
			await fireEvent.click(await screen.findByText("notes.txt"));
			await screen.findAllByText("our change");
			const editor = await screen.findByRole("button", {
				name: "Close merge editor",
			});

			await view.pressReview();

			expect(editor.isConnected).toBe(true);
			expect(insideInert(editor)).toBe(true);
		});
	});
});
