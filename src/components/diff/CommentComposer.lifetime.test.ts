import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import DiffPanel from "../../__tests__/helpers/diff/controlled-diff-panel.svelte";
import { DraftHost } from "../../__tests__/helpers/diff/draft-host.js";
import {
	composerProps,
	mountComposer,
} from "../../__tests__/helpers/diff/mounted-composer.js";
import {
	draftOn,
	linesTaken,
} from "../../__tests__/helpers/diff/shown-composer.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import { ReviewComposerSession } from "../../lib/review/review-composer.svelte.js";

describe("composer operation lifetime", () => {
	let host: DraftHost;
	let scheduler: FakeScheduler;
	beforeEach(() => {
		host = DraftHost.untilTestEnds();
		scheduler = new FakeScheduler();
	});

	it("keeps a newer empty edit when a disk read arrives", async () => {
		host.draft = draftOn(linesTaken(1), "old disk text");
		const release = host.hold("get_draft");
		mountComposer(scheduler);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "new text" },
		});
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "" },
		});

		release();
		await repliesShown();

		expect(screen.getByRole("textbox")).toHaveValue("");
	});

	it("does not seed an already restored editor again after remount", async () => {
		host.draft = draftOn(linesTaken(1), "old disk text");
		const p = composerProps();
		const view = mountComposer(scheduler, p);
		await waitFor(() =>
			expect(screen.getByRole("textbox")).toHaveValue("old disk text"),
		);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "" },
		});
		view.unmount();

		mountComposer(scheduler, p);
		await repliesShown();

		expect(screen.getByRole("textbox")).toHaveValue("");
	});

	it("saves the pending edit when the rendered composer moves from footer to block", async () => {
		const p = composerProps();
		const footer = { ...p, placement: "footer" as const };
		const block = { ...p, placement: "block" as const };
		const view = mountComposer(scheduler, footer);
		await repliesShown();
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "typed while Markdown loads" },
		});
		view.unmount();
		mountComposer(scheduler, block);

		scheduler.flush();
		await repliesShown();

		expect(host.draft).toEqual(
			draftOn(linesTaken(1), "typed while Markdown loads"),
		);
	});

	it("waits for the footer's save before the block composer cancels the draft", async () => {
		const p = composerProps();
		const footer = { ...p, placement: "footer" as const };
		const block = { ...p, placement: "block" as const };
		const view = mountComposer(scheduler, footer);
		await repliesShown();
		const release = host.hold("save_draft");
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "typed while Markdown loads" },
		});
		scheduler.flush();
		await waitFor(() => expect(host.entered.has("save_draft")).toBe(true));
		view.unmount();
		mountComposer(scheduler, block);

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
		const cancelledWhileSaving = host.entered.has("delete_draft");
		release();

		await waitFor(() => expect(host.entered.has("delete_draft")).toBe(true));
		expect(cancelledWhileSaving).toBe(false);
		expect(host.draft).toBeNull();
	});

	it("keeps the new editor autosaving after an older restore finishes", async () => {
		const release = host.hold("get_draft");
		const view = mountComposer(scheduler);
		await waitFor(() => expect(host.entered.has("get_draft")).toBe(true));
		const replacement = composerProps();
		await view.rerender(replacement);
		await repliesShown();

		release();
		await repliesShown();
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "save replacement" },
		});
		scheduler.flush();

		await waitFor(() =>
			expect(host.draft).toEqual(draftOn(linesTaken(1), "save replacement")),
		);
	});

	it("finishes cancel against its original editor after navigation", async () => {
		const original = composerProps();
		const view = mountComposer(scheduler, original);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "discard me" },
		});
		const release = host.hold("delete_draft");
		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
		await waitFor(() => expect(host.entered.has("delete_draft")).toBe(true));
		const replacement = composerProps();
		replacement.composerSession.draft.write("keep replacement");
		await view.rerender(replacement);

		release();
		await waitFor(() => expect(original.composerSession.draft.text).toBe(""));

		expect(screen.getByRole("textbox")).toHaveValue("keep replacement");
	});

	it("keeps its text when another review becomes active before the draft is saved", async () => {
		const p = {
			...composerProps(),
			activeReview: aReview({ id: aReviewId("review-a") }),
		};
		const view = mountComposer(scheduler, p);
		await repliesShown();
		const release = host.hold("save_draft");
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "belongs to a" },
		});
		scheduler.flush();
		await waitFor(() => expect(host.entered.has("save_draft")).toBe(true));
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await view.rerender({
			...p,
			activeReview: aReview({ id: aReviewId("review-b") }),
		});

		release();
		await waitFor(() => expect(p.composerSession.submitting).toBe(false));

		expect(host.threads).toEqual([]);
		expect(screen.getByRole("textbox")).toHaveValue("belongs to a");
	});

	it("goes into the first review that becomes active before the draft is saved", async () => {
		const p = composerProps();
		const view = mountComposer(scheduler, p);
		await repliesShown();
		const release = host.hold("save_draft");
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "begun with no review" },
		});
		scheduler.flush();
		await waitFor(() => expect(host.entered.has("save_draft")).toBe(true));
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await view.rerender({
			...p,
			activeReview: aReview({ id: aReviewId("review-a") }),
		});

		release();
		await waitFor(() => expect(p.composerSession.submitting).toBe(false));

		expect(host.threads).toHaveLength(1);
		expect(p.composerSession.draft.text).toBe("");
	});

	it("submits to the captured commit when navigation occurs during autosave", async () => {
		const file: FileDiff = {
			...changedFile([hunkWith("@@ -0,0 +1 @@", [added("a", 1)])], "a.ts"),
			status: "New",
		};
		const commit: CommitDetail = {
			oid: "commit-a",
			short_oid: "commit-a",
			summary: "A",
			body: null,
			message: "A",
			author_name: "Test",
			author_email: "test@example.com",
			author_timestamp: 0,
			committer_name: "Test",
			committer_email: "test@example.com",
			committer_timestamp: 0,
			parent_oids: [],
			is_stash: false,
		};
		const session = new ReviewComposerSession();
		const p = {
			file: file,
			commitDetail: commit,
			kind: "commit" as const,
			repoPath: "/repo",
			review: { composer: session },
			contentMode: "full" as const,
			keysActive: true,
			onclose: () => {},
		};
		const view = render(DiffPanel, {
			props: p,
			context: clockContext(scheduler),
		});
		await fireEvent.click(
			await screen.findByRole("button", { name: "Comment File" }),
		);
		await repliesShown();
		const release = host.hold("save_draft");
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "belongs to commit a" },
		});
		scheduler.flush();
		await waitFor(() => expect(host.entered.has("save_draft")).toBe(true));
		await fireEvent.click(screen.getByRole("button", { name: "Add comment" }));
		await view.rerender({ ...p, commitDetail: { ...commit, oid: "commit-b" } });

		release();
		await waitFor(() => expect(host.threads).toHaveLength(1));

		expect(host.threads[0]).toMatchObject({
			text: "belongs to commit a",
			anchor: {
				commit_oid: "commit-a",
				file_path: "a.ts",
				source: "FullFile",
				start_line: 1,
				end_line: 1,
			},
		});
	});
});
