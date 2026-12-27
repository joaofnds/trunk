import { afterEach, describe, expect, it } from "vitest";
import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	addAnsweredNote,
	addThread,
	draftComment,
	FILE,
	focusC3InANewPlan,
	planRebaseFocusedOnC3,
	reviewDocument,
} from "./histories/focused-rebase-commit.js";

const ANCHOR = `${FILE}:L8-L8`;
const COMMENT = "keep this rebase comment on C3";
const NOTE_EDIT = "the note, edited";
const REPLY_EDIT = "the reply, edited";
const SECOND_REPLY = "a second reply";
const SECOND_NOTE = "a second note";

describe("a review of the commit focused in an interactive rebase", () => {
	afterEach(teardown);

	it("keeps a comment's draft on its line while another commit is focused", async () => {
		const app = await planRebaseFocusedOnC3();
		await draftComment(app, COMMENT);
		await app.diffPane.showFullFile();
		await waitFor("the whole file", () =>
			app.diffPane.contextLines().includes("one"),
		);

		await app.review.hideThreads(() => app.composer.draft()?.text === COMMENT);
		await app.rebaseEditor.closeDiff();
		await app.rebaseEditor.focus("C2");
		await app.rebaseEditor.focus("C3");
		await app.review.showThreads(() => true);
		await app.rebaseEditor.openFile(FILE);

		const draft = await waitFor("the kept draft", () => app.composer.draft());
		expect(draft).toEqual({ text: COMMENT, range: "Comment on line 8" });
	});

	it("saves a comment on its commit though the plan is cancelled while it is sent", async () => {
		const app = await planRebaseFocusedOnC3();
		await draftComment(app, COMMENT);
		const submission = app.holdNextCommandReply("add_thread");
		await app.composer.submit();
		await submission.entered();

		await app.rebaseEditor.closeDiff();
		await app.rebaseEditor.cancel();
		submission.release();
		await app.review.openPanel();
		await waitFor(
			"the submitted thread",
			() => app.threads.locations().length === 1,
		);

		const document = await reviewDocument(app);
		expect(app.threads.locations()).toEqual([ANCHOR]);
		expect(document).toContain(
			`${ANCHOR} (${app.repo.shaOf("C3")}, after): open`,
		);
		expect(document).toContain(COMMENT);
	});

	it("counts a thread on its file's badge only while the threads are shown", async () => {
		const app = await planRebaseFocusedOnC3();
		await addThread(app, COMMENT);
		const badge = () => app.commitDetail.fileCommentBadge(FILE);
		const shown = await waitFor("the badge of the commented file", badge);

		await app.review.hideThreads(() => badge() === null);
		await app.review.showThreads(() => badge() !== null);

		expect(shown).toEqual({ count: 1, tone: "open" });
		expect(badge()).toEqual(shown);
	});

	it("dismisses a thread met again after another commit was focused", async () => {
		const app = await planRebaseFocusedOnC3();
		await addThread(app, COMMENT);

		await app.rebaseEditor.focus("C2");
		await app.rebaseEditor.focus("C3");
		await app.rebaseEditor.openFile(FILE);
		await app.threads.dismiss(ANCHOR);
		await app.rebaseEditor.cancel();
		await app.review.openPanel();

		const document = await reviewDocument(app);
		expect(document).toContain(
			`${ANCHOR} (${app.repo.shaOf("C3")}, after): dismissed`,
		);
	});

	describe("with an edit under way in a note, its reply, a second reply and a second note", () => {
		it("keeps the four over a cancelled plan and saves them", async () => {
			const app = await planRebaseFocusedOnC3();
			await addAnsweredNote(app);
			await app.threads.startRootEdit();
			await app.threads.writeRootEdit(NOTE_EDIT);
			await app.threads.writeReply(SECOND_REPLY);
			await app.threads.startReplyEdit();
			await app.threads.writeReplyEdit(REPLY_EDIT);
			await app.commitNotes.start();
			await app.commitNotes.write(SECOND_NOTE);

			await app.review.hideThreads(() => app.threads.rootEditDraft() === null);
			await app.rebaseEditor.cancel();
			await focusC3InANewPlan(app);
			await app.review.showThreads(() => app.threads.rootEditDraft() !== null);

			expect({
				note: app.threads.rootEditDraft(),
				reply: app.threads.replyEditDraft(),
				secondReply: app.threads.replyDraft(),
				secondNote: app.commitNotes.draft(),
			}).toEqual({
				note: NOTE_EDIT,
				reply: REPLY_EDIT,
				secondReply: SECOND_REPLY,
				secondNote: SECOND_NOTE,
			});

			await app.threads.saveReplyEdit();
			await app.threads.saveRootEdit();
			await app.threads.submitReply();
			await app.commitNotes.save();
			await app.rebaseEditor.cancel();
			await app.review.openPanel();
			await waitFor(
				"both notes in the panel",
				() => app.threads.locations().length === 2,
			);

			const document = await reviewDocument(app);
			expect(document).toContain(NOTE_EDIT);
			expect(document).toContain(REPLY_EDIT);
			expect(document).toContain(SECOND_REPLY);
			expect(document).toContain(SECOND_NOTE);
		});
	});
});
