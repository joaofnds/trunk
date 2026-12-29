import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import {
	added,
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	NEWEST,
	OLDEST,
	RebasePreview,
} from "../../__tests__/helpers/repo/rebase-preview.js";
import {
	listed,
	loadedFile,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { renamedFrom } from "../../__tests__/helpers/shown-changed-files.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("a file's diff in the rebase preview", () => {
		it("is headed by what the commit did to the file before it is read", async () => {
			const plan = await new RebasePreview(host).open();
			host.seedCommit(OLDEST.oid);
			host.seedResponse("list_commit_files", [
				renamedFrom("draft.txt", "notes.txt"),
			]);
			const diff = host.holdNextReply("diff_commit_file");
			await fireEvent.click(within(plan).getByText(OLDEST.summary));

			await fireEvent.click(await screen.findByText("notes.txt"));
			await diff.entered;

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(
				getByTooltip(screen.getByTestId("diff-identity"), "Renamed"),
			).toHaveTextContent("R");
		});

		it("shows the newest options when an earlier reload is read after it", async () => {
			await new RebasePreview(host).openDiff();
			const earlier = host.holdNextReply("diff_commit_file");
			const newest = host.holdNextReply("diff_commit_file");
			host.diffPreferences.ignoreWhitespace.choose(true);
			await earlier.entered;
			await press("Show full file");
			await newest.entered;

			newest.release(loadedFile("second", "newest"));
			await screen.findByText("newest");
			earlier.release(loadedFile("second", "stale"));
			await repliesShown();

			expect(screen.getByText("newest")).toBeVisible();
			expect(screen.queryByText("stale")).toBeNull();
		});

		it("says nothing of an earlier reload that fails after the newest", async () => {
			await new RebasePreview(host).openDiff();
			const earlier = host.holdNextReply("diff_commit_file");
			const newest = host.holdNextReply("diff_commit_file");
			host.diffPreferences.ignoreWhitespace.choose(true);
			await earlier.entered;
			await press("Show full file");
			await newest.entered;
			newest.release(loadedFile("second", "newest"));
			await screen.findByText("newest");

			earlier.reject({ code: "git_error", message: "stale diff failed" });
			await repliesShown();

			expect(screen.getByText("newest")).toBeVisible();
			expect(toastsShown()).toEqual([]);
		});

		it("reloads with the graph's own open diff when the options change", async () => {
			const preview = new RebasePreview(host);
			await preview.openGraph();
			await host.openFileOf(NEWEST.oid);
			await preview.request();
			const plan = await preview.shown();
			host.seedCommit(OLDEST.oid);
			await fireEvent.click(within(plan).getByText(OLDEST.summary));
			await fireEvent.click(await screen.findByText("second.txt"));
			await screen.findByText("second file content");
			const reads = host.count("diff_commit_file");

			host.diffPreferences.ignoreWhitespace.choose(true);

			await waitFor(() =>
				expect(
					host
						.sent("diff_commit_file")
						.slice(reads)
						.map(({ filePath }) => filePath)
						.sort(),
				).toEqual(["first.txt", "second.txt"]),
			);
		});

		it("shows the failure in place of the mode it left when the new one cannot be read", async () => {
			await new RebasePreview(host).openDiff();
			host.refuses("diff_commit_file", {
				code: "git_error",
				message: "read failed",
			});

			await press("Show full file");

			expect(await screen.findByText("Could not load diff")).toBeVisible();
			expect(screen.queryByText("second file content")).toBeNull();
		});

		it("is read again when a failed read is retried", async () => {
			await new RebasePreview(host).openDiff();
			host.refuses("diff_commit_file", {
				code: "git_error",
				message: "read failed",
			});
			await press("Show full file");
			await screen.findByText("Could not load diff");
			host.seedResponse("diff_commit_file", loadedFile("second", "read again"));

			await press("Retry");

			expect(await screen.findByText("read again")).toBeVisible();
		});

		it("renders a document as the commit left it", async () => {
			host.diffPreferences.renderMode.choose("rendered");
			const plan = await new RebasePreview(host).open();
			host.seedCommit(OLDEST.oid);
			host.seedResponse("diff_commit_file", changedFile([], "second.md"));
			host.seedResponse("list_commit_files", [makeFile("second.md")]);
			const rendered = host.holdNextReply("render_markdown_diff");
			await fireEvent.click(within(plan).getByText(OLDEST.summary));

			await fireEvent.click(await screen.findByText("second.md"));

			expect(await rendered.entered).toMatchObject({
				afterRev: { type: "commit", oid: OLDEST.oid },
			});
			rendered.release({ rows: [], changedLines: [], whitespaceOnly: false });
		});

		it("shows the lines above a hunk on demand", async () => {
			const plan = await new RebasePreview(host).open();
			host.seedCommit(OLDEST.oid);
			const hunk = hunkWith("@@ -1,0 +2,1 @@", [added("line added", 2)]);
			const whole = hunkWith("@@ -1,1 +1,2 @@", [
				unchanged("line above", 1),
				...hunk.lines,
			]);
			host.seedResponse("diff_commit_file", changedFile([hunk], "second.txt"));
			await fireEvent.click(within(plan).getByText(OLDEST.summary));
			await fireEvent.click(await screen.findByText("second.txt"));
			await screen.findByText("line added");
			host.seedResponse("diff_commit_file", changedFile([whole], "second.txt"));

			await press("Show 1 unchanged line above");

			expect(await screen.findByText("line above")).toBeVisible();
		});

		it("hides the hunks it kept of a file while that whole file is read", async () => {
			const plan = await new RebasePreview(host).open();
			host.seedCommit(OLDEST.oid);
			host.seedResponse("list_commit_files", [
				listed("notes"),
				listed("other"),
			]);
			host.seedResponse("diff_commit_file", loadedFile("notes", "notes hunks"));
			await fireEvent.click(within(plan).getByText(OLDEST.summary));
			await fireEvent.click(await screen.findByText("notes.txt"));
			await screen.findByText("notes hunks");
			host.seedResponse("diff_commit_file", loadedFile("other", "other hunks"));
			await fireEvent.click(screen.getByText("other.txt"));
			await screen.findByText("other hunks");
			host.seedResponse("diff_commit_file", loadedFile("other", "other whole"));
			await press("Show full file");
			await screen.findByText("other whole");
			const whole = host.holdNextReply("diff_commit_file");

			await fireEvent.click(screen.getByText("notes.txt"));
			await whole.entered;

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(screen.queryByText("notes hunks")).toBeNull();
		});

		it("stays on screen while it reloads in the same mode", async () => {
			await new RebasePreview(host).openDiff();
			const reload = host.holdNextReply("diff_commit_file");

			host.diffPreferences.ignoreWhitespace.choose(true);
			await reload.entered;
			await repliesShown();

			expect(screen.getByText("second file content")).toBeVisible();
		});

		it("stays closed when it is read after closing", async () => {
			await new RebasePreview(host).open();
			const diff = host.holdNextReply("diff_commit_file");
			await fireEvent.click(await screen.findByText("first.txt"));
			await diff.entered;
			await screen.findByText("Loading diff…");

			await press("Close diff");
			diff.release(loadedFile("first", "read after closing"));
			await repliesShown();

			expect(screen.queryByText("read after closing")).toBeNull();
			expect(screen.queryByText("Loading diff…")).toBeNull();
		});

		it("shows the review's threads on its lines", async () => {
			new StoredReviews(host).seed("/repo", {
				review: aReview({ thread_count: 1 }),
				threads: [
					new ThreadBuilder({ text: "why this line" })
						.onLines({
							commit_oid: OLDEST.oid,
							file_path: "second.txt",
							start_line: 1,
						})
						.build(),
				],
				commits: [],
			});

			await new RebasePreview(host).openDiff();

			expect(await screen.findByText("why this line")).toBeVisible();
		});

		it("takes no comment while threads are hidden, even in review mode", async () => {
			const preview = new RebasePreview(host);
			const view = await preview.openGraph();
			await preview.request();
			await preview.shown();
			await fireEvent.click(await screen.findByText("first.txt"));
			await screen.findByRole("button", { name: "Comment file" });

			view.windowReview.setThreadsHidden(true);
			await view.setReviewing(true);

			expect(screen.queryByRole("button", { name: "Comment file" })).toBeNull();
		});
	});
});
