import { describe, expect, it } from "vitest";
import { composerSavedBy } from "../../__tests__/helpers/review/saved-composer.js";
import { shownAtOnce } from "../../__tests__/helpers/review/shown-at-once.js";
import { unsettledClose } from "../../__tests__/helpers/review/unsettled-close.js";
import {
	aReplyId,
	aReviewId,
	aThreadId,
} from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import type { FileLines } from "../command-replies.js";
import type { ReviewComposerTarget } from "./composer-target.js";
import type { ReviewComposerSession } from "./review-composer.svelte.js";
import { ReviewEditorStore } from "./review-editors.svelte.js";
import { restoreReviewUpdateComposer } from "./review-update-snapshot.js";

describe(ReviewEditorStore, () => {
	const diffTarget = {
		context: "normal",
		kind: "commit",
		commitOid: "commit-1",
		filePath: "src/main.ts",
	} satisfies ReviewComposerTarget;

	it("keeps thread editor state stable across remounts and filters", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);

		first.rootEdit.open("unfinished root edit");
		first.reply.open("unfinished reply");
		first.editReply(aReplyId("reply-1"), "unfinished reply edit");
		first.repliesExpanded = true;

		const remounted = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		expect(remounted).toBe(first);
		expect(remounted.rootEdit.text).toBe("unfinished root edit");
		expect(remounted.reply.text).toBe("unfinished reply");
		expect(remounted.replyEdit.text).toBe("unfinished reply edit");
		expect(remounted.editingReplyId).toBe("reply-1");
		expect(remounted.repliesExpanded).toBe(true);

		expect(
			store.thread(
				aReviewId("review-b"),
				"review-panel",
				aThreadId("thread-1"),
			),
		).not.toBe(first);
	});

	it("keeps the same thread independent between review hosts", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const panel = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		const commitNotes = store.thread(
			aReviewId("review-a"),
			"commit-notes",
			aThreadId("thread-1"),
		);
		const diff = store.thread(
			aReviewId("review-a"),
			"diff",
			aThreadId("thread-1"),
		);

		panel.rootEdit.open("panel-only edit");
		panel.repliesExpanded = true;

		expect(commitNotes).not.toBe(panel);
		expect(commitNotes.rootEdit.editing).toBe(false);
		expect(diff.repliesExpanded).toBe(false);
	});

	it("scopes add-note drafts by review, surface, and target", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.draft(aReviewId("review-a"), {
			surface: "commit-note",
			target: "commit-1",
		});
		first.open("unfinished note");

		expect(
			store.draft(aReviewId("review-a"), {
				surface: "commit-note",
				target: "commit-1",
			}),
		).toBe(first);
		expect(
			store.draft(aReviewId("review-a"), {
				surface: "commit-note",
				target: "commit-2",
			}),
		).not.toBe(first);
		expect(
			store.draft(aReviewId("review-b"), {
				surface: "commit-note",
				target: "commit-1",
			}),
		).not.toBe(first);
		expect(
			store.draft(aReviewId("review-a"), {
				surface: "review-note",
				target: "commit-1",
			}),
		).not.toBe(first);
	});

	it("keeps an add-note target and text across panel remounts", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.note(aReviewId("review-a"), "review-note");

		first.open("commit-1");
		first.draft.write("unfinished note");

		const remounted = store.note(aReviewId("review-a"), "review-note");
		expect(remounted).toBe(first);
		expect(remounted.target).toBe("commit-1");
		expect(remounted.draft.text).toBe("unfinished note");
		expect(remounted.draft.editing).toBe(true);
	});

	it("keeps the note a panel is saving across its remounts", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const note = store.note(aReviewId("review-a"), "review-note");
		note.open("commit-1");
		note.draft.write("a note");
		void note.draft.save("hold", unsettledClose);

		const remounted = store.note(aReviewId("review-a"), "review-note");

		expect(remounted.target).toBe("commit-1");
		expect(remounted.draft.busy).toBe("hold");
	});

	it("ends an add-note once its note is saved", async () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const note = store.note(aReviewId("review-a"), "review-note");
		note.open("commit-1");
		note.draft.write("a note");

		await note.draft.save("send", async () => true);

		expect(note.target).toBeNull();
	});

	it("keeps each commit's unfinished note when another is opened", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const note = store.note(aReviewId("review-a"), "review-note");
		note.open("commit-1");
		note.draft.write("first note");

		note.open("commit-2");
		note.open("commit-1");

		expect(note.target).toBe("commit-1");
		expect(note.draft.text).toBe("first note");
	});

	it("holds a reply on the edit it is saving", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const session = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		session.editReply(aReplyId("reply-1"), "first edit");
		void session.replyEdit.save("send", unsettledClose);

		session.editReply(aReplyId("reply-2"), "second edit");

		expect(session.editingReplyId).toBe("reply-1");
		expect(session.replyEdit.text).toBe("first edit");
	});

	it("drops sessions for threads removed from the raw review data", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const session = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		session.rootEdit.open("unfinished root edit");
		session.reply.open("unfinished reply");
		session.editReply(aReplyId("reply-1"), "unfinished reply edit");

		store.reconcile({
			reviewId: aReviewId("review-a"),
			threads: [],
			authoritative: true,
		});

		const remounted = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		expect(remounted).not.toBe(session);
		expect(remounted.rootEdit.editing).toBe(false);
		expect(remounted.reply.editing).toBe(false);
		expect(remounted.replyEdit.editing).toBe(false);
		expect(remounted.editingReplyId).toBeNull();
	});

	it("clears a reply editor when the raw thread no longer has that reply", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const session = store.thread(
			aReviewId("review-a"),
			"diff",
			aThreadId("thread-1"),
		);
		session.editReply(aReplyId("reply-1"), "unfinished reply edit");
		const thread = new ThreadBuilder({
			id: aThreadId("thread-1"),
			review_id: aReviewId("review-a"),
			replies: [aReply({ id: aReplyId("reply-1") })],
		}).build();

		store.reconcile({
			reviewId: aReviewId("review-a"),
			threads: [thread],
			authoritative: true,
		});
		expect(session.editingReplyId).toBe("reply-1");

		store.reconcile({
			reviewId: aReviewId("review-a"),
			threads: [{ ...thread, replies: [] }],
			authoritative: true,
		});
		expect(session.editingReplyId).toBeNull();
		expect(session.replyEdit.editing).toBe(false);
	});

	it("preserves sessions from inactive reviews and failed reads", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const session = store.thread(
			aReviewId("review-a"),
			"review-panel",
			aThreadId("thread-1"),
		);
		session.rootEdit.open("unfinished root edit");

		store.reconcile({
			reviewId: aReviewId("review-b"),
			threads: [],
			authoritative: true,
		});
		store.reconcile({
			reviewId: aReviewId("review-a"),
			threads: [],
			authoritative: false,
		});

		expect(
			store.thread(
				aReviewId("review-a"),
				"review-panel",
				aThreadId("thread-1"),
			),
		).toBe(session);
		expect(session.rootEdit.text).toBe("unfinished root edit");
	});

	it("keeps a diff composer capture and draft across panel remounts", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const capture = {
			lines: {
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 1,
				end_line: 1,
			} satisfies FileLines,
			cachedExcerpt: "+ kept line",
			wholeFile: false,
		};
		const first = store.composer(null, null);

		first.openFullFile("src/main.ts", capture, diffTarget);
		first.draft.write("unfinished diff comment");

		const remounted = store.composer(null, null);
		expect(remounted).toBe(first);
		expect(remounted.mode).toBe("full-file");
		expect(remounted.filePath).toBe("src/main.ts");
		expect(remounted.captured).toEqual(capture);
		expect(remounted.draft.text).toBe("unfinished diff comment");
	});

	it("does not retarget a dirty diff composer", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const session = store.composer(null, null);
		const capture = {
			lines: {
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: 1,
				end_line: 1,
			} satisfies FileLines,
			cachedExcerpt: "+ original line",
			wholeFile: false,
		};

		session.openDiff(capture, diffTarget);
		session.draft.write("unfinished comment");

		const opened = session.openDiff(capture, {
			...diffTarget,
			commitOid: "commit-2",
		});

		expect(opened).toBe(false);
		expect(session.captured).toEqual(capture);
		expect(session.draft.text).toBe("unfinished comment");
	});

	it("scopes diff composers by navigation target", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.composer(diffTarget, null);
		first.openDiff(
			{
				lines: {
					file_path: "src/main.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				},
				cachedExcerpt: "+ kept line",
				wholeFile: false,
			},
			diffTarget,
		);
		const second = store.composer(
			{
				...diffTarget,
				commitOid: "commit-2",
			},
			null,
		);

		expect(second).not.toBe(first);
		expect(store.composer(diffTarget, null)).toBe(first);
	});

	it.each([
		{
			action: "cancelling",
			end: (session: ReviewComposerSession) => session.cancel(async () => {}),
		},
		{
			action: "a successful submission",
			end: (session: ReviewComposerSession) =>
				session.draft.save("send", async () => true),
		},
	])(
		"keeps a draft reopened after $action across navigation",
		async ({ end }) => {
			const store = new ReviewEditorStore(shownAtOnce);
			const first = store.composer(diffTarget, null);
			const capture = {
				lines: {
					file_path: "src/main.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				} satisfies FileLines,
				cachedExcerpt: "+ kept line",
				wholeFile: false,
			};
			first.openDiff(capture, diffTarget);
			first.draft.write("original comment");
			await end(first);
			first.close();

			first.openDiff(capture, diffTarget);
			first.draft.write("reopened comment");
			store.composer({ ...diffTarget, commitOid: "commit-2" }, null);
			const returned = store.composer(diffTarget, null);

			expect(returned.draft.text).toBe("reopened comment");
			expect(returned.mode).toBe("diff");
			expect(returned.captured).toEqual(capture);
		},
	);

	it("keeps a composer that is submitting while the user navigates", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.composer(diffTarget, null);
		first.draft.write("a comment");
		void first.draft.save("hold", unsettledClose);

		store.composer({ ...diffTarget, commitOid: "commit-2" }, null);

		expect(store.composer(diffTarget, null)).toBe(first);
		expect(first.busy).toBe("hold");
	});

	it("keeps independent drafts for reviews on the same target", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.composer(diffTarget, aReviewId("review-a"));
		first.draft.open("review A comment");

		const second = store.composer(diffTarget, aReviewId("review-b"));
		second.draft.open("review B comment");

		expect(store.composer(diffTarget, aReviewId("review-a")).draft.text).toBe(
			"review A comment",
		);
		expect(store.composer(diffTarget, aReviewId("review-b")).draft.text).toBe(
			"review B comment",
		);
	});

	describe("when the first review begins", () => {
		const review = aReviewId("review-a");

		it("carries on the comment being written", () => {
			const store = new ReviewEditorStore(shownAtOnce);
			const begun = store.composer(diffTarget, null);
			begun.draft.open("begun with no review");

			expect(store.composer(diffTarget, review)).toBe(begun);
		});

		it("carries on the note being written", () => {
			const store = new ReviewEditorStore(shownAtOnce);
			const note = { surface: "commit-note", target: "commit-1" };
			const begun = store.draft(null, note);
			begun.open("begun with no review");

			expect(store.draft(review, note)).toBe(begun);
		});

		it("leaves the note open in the review panel", () => {
			const store = new ReviewEditorStore(shownAtOnce);
			const begun = store.note(null, "review-note");
			begun.open("commit-1");
			begun.draft.write("begun with no review");

			const carriedOn = store.note(review, "review-note");

			expect(carriedOn.target).toBe("commit-1");
			expect(carriedOn.draft.text).toBe("begun with no review");
		});

		it("keeps what it carried on out of the review after it", () => {
			const store = new ReviewEditorStore(shownAtOnce);
			store.composer(diffTarget, null).draft.open("begun with no review");
			store.composer(diffTarget, review);

			const next = store.composer(diffTarget, aReviewId("review-b"));

			expect(next.draft.text).toBe("");
		});
	});

	it("evicts unopened composer targets while navigating", () => {
		const store = new ReviewEditorStore(shownAtOnce);
		const first = store.composer(diffTarget, null);

		store.composer({ ...diffTarget, commitOid: "commit-2" }, null);

		expect(store.composer(diffTarget, null)).not.toBe(first);
	});

	describe("captured for an update", () => {
		it("blocks hidden unfinished replies", () => {
			const editors = new ReviewEditorStore(shownAtOnce);
			editors
				.thread(aReviewId("review-a"), "diff", aThreadId("hidden-thread"))
				.reply.write("keep this");

			expect(editors.captureUpdate().blocker).toContain("reply");
		});

		it.each(["rootEdit", "reply", "replyEdit"] as const)(
			"waits for a thread's %s while it saves",
			(editor) => {
				const editors = new ReviewEditorStore(shownAtOnce);
				const draft = editors.thread(
					aReviewId("review-a"),
					"review-panel",
					aThreadId("thread-1"),
				)[editor];
				draft.open("a thought");
				void draft.save("send", unsettledClose);

				expect(editors.captureUpdate().blocker).toContain(
					"Wait for the review save",
				);
			},
		);

		it("waits for a note while it saves", () => {
			const editors = new ReviewEditorStore(shownAtOnce);
			const draft = editors.draft(aReviewId("review-a"), {
				surface: "commit-note",
				target: "commit-1",
			});
			draft.open("a note");
			void draft.save("hold", unsettledClose);

			expect(editors.captureUpdate().blocker).toContain(
				"Wait for the review save",
			);
		});

		it("captures one normal composer with its generation and location", () => {
			const editors = new ReviewEditorStore(shownAtOnce);
			const target = {
				context: "normal",
				kind: "commit",
				commitOid: "abc",
				filePath: "a.ts",
			} as const;
			const session = editors.composer(target, aReviewId("review-a"));
			const captured = {
				lines: {
					file_path: "a.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 2,
				} as const,
				cachedExcerpt: "text",
				wholeFile: false,
			};
			session.openDiff(captured, target);
			session.draft.write("keep this comment");

			const snapshot = editors.captureUpdate();

			expect(snapshot.blocker).toBeNull();
			expect(snapshot.composer).toEqual({
				target,
				captured,
				mode: "diff",
				reviewId: "review-a",
				text: "keep this comment",
			});
			session.draft.write("changed");
			expect(editors.captureUpdate().generation).not.toBe(snapshot.generation);
		});

		it("blocks multiple retained composers instead of overwriting one draft row", () => {
			const editors = new ReviewEditorStore(shownAtOnce);
			editors.composer(null, aReviewId("review-a")).draft.open("first");
			editors.composer(null, aReviewId("review-b")).draft.open("second");

			expect(editors.captureUpdate().blocker).toContain("multiple");
		});
	});
});

describe(restoreReviewUpdateComposer, () => {
	it("restores the captured text into the same target after a new store is created", async () => {
		const oldEditors = new ReviewEditorStore(shownAtOnce);
		const target = {
			context: "normal",
			kind: "commit",
			commitOid: "abc",
			filePath: "a.ts",
		} as const;
		const oldSession = oldEditors.composer(target, aReviewId("review-a"));
		oldSession.openDiff(
			{
				lines: {
					file_path: "a.ts",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 2,
				},
				cachedExcerpt: "text",
				wholeFile: false,
			},
			target,
		);
		oldSession.draft.write("unfinished comment");
		const saved = composerSavedBy(oldEditors);

		const newEditors = new ReviewEditorStore(shownAtOnce);

		await restoreReviewUpdateComposer(newEditors, saved, aReviewId("review-a"));

		const restored = newEditors.composer(target, aReviewId("review-a"));
		expect(restored.draft.text).toBe("unfinished comment");
		expect(restored.captured).toEqual(oldSession.captured);
		expect(restored.restoreSettled).toBe(true);
		expect(newEditors.captureUpdate().composer).toEqual(saved);
	});
});
