import { describe, expect, it } from "vitest";
import { aReply, aThread } from "../__tests__/helpers/thread-fixture.js";
import type { Anchor } from "./command-replies.js";
import {
	createReviewComposerSession,
	createReviewEditorStore,
	type ReviewComposerTarget,
} from "./review-editors.svelte.js";

describe("review editor store", () => {
	const diffTarget = {
		context: "normal",
		kind: "commit",
		commitOid: "commit-1",
		compareBaseOid: null,
		filePath: "src/main.ts",
	} satisfies ReviewComposerTarget;

	it("keeps thread editor state stable across remounts and filters", () => {
		const store = createReviewEditorStore();
		const first = store.thread("review-a", "review-panel", "thread-1");

		first.rootEdit.open("unfinished root edit");
		first.reply.open("unfinished reply");
		first.replyEdit.open("unfinished reply edit");
		first.setEditingReply("reply-1");
		first.setRepliesExpanded(true);

		const remounted = store.thread("review-a", "review-panel", "thread-1");
		expect(remounted).toBe(first);
		expect(remounted.rootEdit.text).toBe("unfinished root edit");
		expect(remounted.reply.text).toBe("unfinished reply");
		expect(remounted.replyEdit.text).toBe("unfinished reply edit");
		expect(remounted.editingReplyId).toBe("reply-1");
		expect(remounted.repliesExpanded).toBe(true);

		expect(store.thread("review-b", "review-panel", "thread-1")).not.toBe(
			first,
		);
	});

	it("keeps the same thread independent between review hosts", () => {
		const store = createReviewEditorStore();
		const panel = store.thread("review-a", "review-panel", "thread-1");
		const commitNotes = store.thread("review-a", "commit-notes", "thread-1");
		const diff = store.thread("review-a", "diff", "thread-1");

		panel.rootEdit.open("panel-only edit");
		panel.setRepliesExpanded(true);

		expect(commitNotes).not.toBe(panel);
		expect(commitNotes.rootEdit.editing).toBe(false);
		expect(diff.repliesExpanded).toBe(false);
	});

	it("scopes add-note drafts by review, surface, and target", () => {
		const store = createReviewEditorStore();
		const first = store.draft("review-a", "commit-note", "commit-1");
		first.open("unfinished note");

		expect(store.draft("review-a", "commit-note", "commit-1")).toBe(first);
		expect(store.draft("review-a", "commit-note", "commit-2")).not.toBe(first);
		expect(store.draft("review-b", "commit-note", "commit-1")).not.toBe(first);
		expect(store.draft("review-a", "review-note", "commit-1")).not.toBe(first);
	});

	it("keeps an add-note target and text across panel remounts", () => {
		const store = createReviewEditorStore();
		const first = store.note("review-a", "review-note");

		first.open("commit-1");
		first.draft.text = "unfinished note";

		const remounted = store.note("review-a", "review-note");
		expect(remounted).toBe(first);
		expect(remounted.target).toBe("commit-1");
		expect(remounted.draft.text).toBe("unfinished note");
		expect(remounted.draft.editing).toBe(true);
	});

	it("keeps the action an add-note has under way across panel remounts", () => {
		const store = createReviewEditorStore();
		store.note("review-a", "review-note").setBusy("hold");

		const remounted = store.note("review-a", "review-note");

		expect(remounted.busy).toBe("hold");
		expect(remounted.saving).toBe(true);
	});

	it("keeps the action a reply has under way across remounts", () => {
		const store = createReviewEditorStore();
		store.thread("review-a", "review-panel", "thread-1").setReplyBusy("hold");

		const remounted = store.thread("review-a", "review-panel", "thread-1");

		expect(remounted.replyBusy).toBe("hold");
		expect(remounted.replySaving).toBe(true);
	});

	it("drops sessions for threads removed from the raw review data", () => {
		const store = createReviewEditorStore();
		const session = store.thread("review-a", "review-panel", "thread-1");
		session.rootEdit.open("unfinished root edit");
		session.reply.open("unfinished reply");
		session.replyEdit.open("unfinished reply edit");
		session.setEditingReply("reply-1");

		store.reconcile({
			reviewId: "review-a",
			threads: [],
			authoritative: true,
		});

		const remounted = store.thread("review-a", "review-panel", "thread-1");
		expect(remounted).not.toBe(session);
		expect(remounted.rootEdit.editing).toBe(false);
		expect(remounted.reply.editing).toBe(false);
		expect(remounted.replyEdit.editing).toBe(false);
		expect(remounted.editingReplyId).toBeNull();
	});

	it("clears a reply editor when the raw thread no longer has that reply", () => {
		const store = createReviewEditorStore();
		const session = store.thread("review-a", "diff", "thread-1");
		session.replyEdit.open("unfinished reply edit");
		session.setEditingReply("reply-1");
		const thread = aThread({
			id: "thread-1",
			review_id: "review-a",
			replies: [aReply({ id: "reply-1" })],
		});

		store.reconcile({
			reviewId: "review-a",
			threads: [thread],
			authoritative: true,
		});
		expect(session.editingReplyId).toBe("reply-1");

		store.reconcile({
			reviewId: "review-a",
			threads: [{ ...thread, replies: [] }],
			authoritative: true,
		});
		expect(session.editingReplyId).toBeNull();
		expect(session.replyEdit.editing).toBe(false);
	});

	it("preserves sessions from inactive reviews and failed reads", () => {
		const store = createReviewEditorStore();
		const session = store.thread("review-a", "review-panel", "thread-1");
		session.rootEdit.open("unfinished root edit");

		store.reconcile({
			reviewId: "review-b",
			threads: [],
			authoritative: true,
		});
		store.reconcile({
			reviewId: "review-a",
			threads: [],
			authoritative: false,
		});

		expect(store.thread("review-a", "review-panel", "thread-1")).toBe(session);
		expect(session.rootEdit.text).toBe("unfinished root edit");
	});

	it("keeps a diff composer capture and draft across panel remounts", () => {
		const store = createReviewEditorStore();
		const capture = {
			anchor: {
				commit_oid: "commit-1",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 1,
				end_line: 1,
			} satisfies Anchor,
			cachedExcerpt: "+ kept line",
		};
		const first = store.composer();

		first.openFullFile("src/main.ts", capture, "review-a", diffTarget);
		first.draft.text = "unfinished diff comment";

		const remounted = store.composer();
		expect(remounted).toBe(first);
		expect(remounted.mode).toBe("full-file");
		expect(remounted.filePath).toBe("src/main.ts");
		expect(remounted.captured).toEqual(capture);
		expect(remounted.originatingReviewId).toBe("review-a");
		expect(remounted.draft.text).toBe("unfinished diff comment");
	});

	it("does not retarget a dirty diff composer", () => {
		const store = createReviewEditorStore();
		const session = store.composer();
		const capture = {
			anchor: {
				commit_oid: "commit-1",
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: 1,
				end_line: 1,
			} satisfies Anchor,
			cachedExcerpt: "+ original line",
		};

		session.openDiff(capture, "review-a", diffTarget);
		session.draft.text = "unfinished comment";

		const opened = session.openDiff(
			{
				...capture,
				anchor: { ...capture.anchor, commit_oid: "commit-2" },
			},
			"review-a",
			{ ...diffTarget, commitOid: "commit-2" },
		);

		expect(opened).toBe(false);
		expect(session.captured).toEqual(capture);
		expect(session.draft.text).toBe("unfinished comment");
	});

	it("scopes diff composers by navigation target", () => {
		const store = createReviewEditorStore();
		const first = store.composer(diffTarget);
		first.openDiff(
			{
				anchor: {
					commit_oid: "commit-1",
					file_path: "src/main.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				},
				cachedExcerpt: "+ kept line",
			},
			"review-a",
			diffTarget,
		);
		const second = store.composer({
			...diffTarget,
			commitOid: "commit-2",
		});

		expect(second).not.toBe(first);
		expect(store.composer(diffTarget)).toBe(first);
	});

	it.each([
		{ action: "cancel", busy: "cancel" },
		{ action: "successful submission", busy: "submit" },
	] as const)(
		"keeps a reopened draft after $action and navigation",
		({ busy }) => {
			const store = createReviewEditorStore();
			const first = store.composer(diffTarget);
			const capture = {
				anchor: {
					commit_oid: "commit-1",
					file_path: "src/main.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				} satisfies Anchor,
				cachedExcerpt: "+ kept line",
			};
			first.openDiff(capture, "review-a", diffTarget);
			first.draft.text = "original comment";
			first.setBusy(busy);
			first.close();
			first.setBusy(null);

			first.openDiff(capture, "review-a", diffTarget);
			first.draft.text = "reopened comment";
			store.composer({ ...diffTarget, commitOid: "commit-2" });
			const returned = store.composer(diffTarget);

			expect(returned.draft.text).toBe("reopened comment");
			expect(returned.mode).toBe("diff");
			expect(returned.captured).toEqual(capture);
		},
	);

	it("keeps the action a composer has under way across remounts", () => {
		const store = createReviewEditorStore();
		const first = store.composer(diffTarget);
		first.setBusy("hold");

		expect(store.composer(diffTarget).busy).toBe("hold");
		expect(store.composer(diffTarget).submitting).toBe(true);

		first.setBusy(null);
		expect(store.composer(diffTarget).busy).toBeNull();
		expect(store.composer(diffTarget).submitting).toBe(false);
	});

	it("keeps independent drafts for reviews on the same target", () => {
		const store = createReviewEditorStore();
		const first = store.composer(diffTarget, "review-a");
		first.draft.open("review A comment");

		const second = store.composer(diffTarget, "review-b");
		second.draft.open("review B comment");

		expect(store.composer(diffTarget, "review-a").draft.text).toBe(
			"review A comment",
		);
		expect(store.composer(diffTarget, "review-b").draft.text).toBe(
			"review B comment",
		);
	});

	it("evicts unopened composer targets while navigating", () => {
		const store = createReviewEditorStore();
		const first = store.composer(diffTarget);

		store.composer({ ...diffTarget, commitOid: "commit-2" });

		expect(store.composer(diffTarget)).not.toBe(first);
	});
});

describe("review composer session", () => {
	it("restores a saved draft into an untouched composer", async () => {
		const session = createReviewComposerSession();

		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("saved comment");
	});

	it("preserves an edit followed by clearing while restoration is pending", async () => {
		const session = createReviewComposerSession();
		const read = Promise.withResolvers<string | null>();
		const restoration = session.restoreDraft(() => read.promise);

		session.draft.text = "new comment";
		session.draft.text = "";
		read.resolve("saved comment");
		await restoration;

		expect(session.draft.text).toBe("");
	});

	it("preserves text that already exists when restoration starts", async () => {
		const session = createReviewComposerSession();
		session.draft.text = "current comment";

		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("current comment");
	});

	it("does not restore again after the user clears restored text", async () => {
		const session = createReviewComposerSession();
		await session.restoreDraft(async () => "saved comment");

		session.draft.text = "";
		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("");
	});

	it("does not restore again after closing and reopening", async () => {
		const session = createReviewComposerSession();
		await session.restoreDraft(async () => "saved comment");

		session.close();
		session.draft.open();
		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("");
	});

	it("shares a pending restoration across remounts", async () => {
		const session = createReviewComposerSession();
		const read = Promise.withResolvers<string | null>();
		const restoration = session.restoreDraft(() => read.promise);

		const remounted = session.restoreDraft(async () => "stale comment");
		read.resolve("saved comment");
		await Promise.all([restoration, remounted]);

		expect(session.draft.text).toBe("saved comment");
	});

	it("retains a failed restoration instead of reseeding on remount", async () => {
		const session = createReviewComposerSession();
		const failure = new Error("draft unavailable");
		const restoration = session.restoreDraft(() => Promise.reject(failure));
		await expect(restoration).rejects.toBe(failure);

		const remounted = session.restoreDraft(async () => "stale comment");

		await expect(remounted).rejects.toBe(failure);
		expect(session.draft.text).toBe("");
	});
});

describe("review update capture", () => {
	it("blocks hidden unfinished replies", () => {
		const editors = createReviewEditorStore();
		editors.thread("review-a", "diff", "hidden-thread").reply.text =
			"keep this";

		expect(editors.captureUpdate().blocker).toContain("reply");
	});

	it.each(["setRootEditSaving", "setReplyEditSaving"] as const)(
		"waits for a thread save in flight through %s",
		(setSaving) => {
			const editors = createReviewEditorStore();
			editors.thread("review-a", "review-panel", "thread-1")[setSaving](true);

			expect(editors.captureUpdate().blocker).toContain(
				"Wait for the review save",
			);
		},
	);

	it("waits for a reply in flight", () => {
		const editors = createReviewEditorStore();
		editors.thread("review-a", "review-panel", "thread-1").setReplyBusy("hold");

		expect(editors.captureUpdate().blocker).toContain(
			"Wait for the review save",
		);
	});

	it("captures one normal composer with its generation and location", () => {
		const editors = createReviewEditorStore();
		const target = {
			context: "normal",
			kind: "commit",
			commitOid: "abc",
			compareBaseOid: null,
			filePath: "a.ts",
		} as const;
		const session = editors.composer(target, "review-a");
		const captured = {
			anchor: {
				commit_oid: "abc",
				file_path: "a.ts",
				source: "Diff",
				side: "New",
				start_line: 1,
				end_line: 2,
			} as const,
			cachedExcerpt: "text",
		};
		session.openDiff(captured, "review-a", target);
		session.draft.text = "keep this comment";

		const snapshot = editors.captureUpdate();

		expect(snapshot.blocker).toBeNull();
		expect(snapshot.composer).toEqual({
			target,
			captured,
			mode: "diff",
			reviewId: "review-a",
			text: "keep this comment",
		});
		session.draft.text = "changed";
		expect(editors.captureUpdate().generation).not.toBe(snapshot.generation);
	});

	it("blocks multiple retained composers instead of overwriting one draft row", () => {
		const editors = createReviewEditorStore();
		editors.composer().draft.open("first");
		editors.composer(undefined, "another-review").draft.open("second");

		expect(editors.captureUpdate().blocker).toContain("multiple");
	});
});

describe("review update recovery", () => {
	it("restores the captured text into the same target after a new store is created", async () => {
		const { readReviewUpdateSnapshot, restoreReviewUpdateComposer } =
			await import("./updates-review.js");
		const oldEditors = createReviewEditorStore();
		const target = {
			context: "normal",
			kind: "commit",
			commitOid: "abc",
			compareBaseOid: null,
			filePath: "a.ts",
		} as const;
		const oldSession = oldEditors.composer(target, "review-a");
		oldSession.openDiff(
			{
				anchor: {
					commit_oid: "abc",
					file_path: "a.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 2,
				},
				cachedExcerpt: "text",
			},
			"review-a",
			target,
		);
		oldSession.draft.text = "unfinished comment";
		const saved = readReviewUpdateSnapshot(
			JSON.parse(JSON.stringify(oldEditors.captureUpdate().composer)),
		);
		expect(saved).not.toBeNull();
		if (!saved) throw new Error("fixture snapshot missing");
		const newEditors = createReviewEditorStore();

		await restoreReviewUpdateComposer(newEditors, saved);

		const restored = newEditors.composer(target, "review-a");
		expect(restored.draft.text).toBe("unfinished comment");
		expect(restored.captured).toEqual(oldSession.captured);
		expect(restored.restoreSettled).toBe(true);
		expect(newEditors.captureUpdate().composer).toEqual(saved);
	});

	it("rejects malformed recovery data instead of deleting it", async () => {
		const { readReviewUpdateSnapshot } = await import("./updates-review.js");

		expect(() => readReviewUpdateSnapshot({ text: "keep this" })).toThrow(
			"retained for recovery",
		);
	});
});
