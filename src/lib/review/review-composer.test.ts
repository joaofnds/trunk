import { describe, expect, it } from "vitest";
import { shownAtOnce } from "../../__tests__/helpers/review/shown-at-once.js";
import { ReviewComposerSession } from "./review-composer.svelte.js";

describe(ReviewComposerSession, () => {
	it("restores a saved draft into an untouched composer", async () => {
		const session = new ReviewComposerSession(shownAtOnce);

		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("saved comment");
	});

	it("preserves an edit followed by clearing while restoration is pending", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		const read = Promise.withResolvers<string | null>();
		const restoration = session.restoreDraft(() => read.promise);

		session.draft.write("new comment");
		session.draft.write("");
		read.resolve("saved comment");
		await restoration;

		expect(session.draft.text).toBe("");
	});

	it("preserves text that already exists when restoration starts", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		session.draft.write("current comment");

		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("current comment");
	});

	it("does not restore again after the user clears restored text", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		await session.restoreDraft(async () => "saved comment");

		session.draft.write("");
		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("");
	});

	it("does not restore again after closing and reopening", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		await session.restoreDraft(async () => "saved comment");

		session.close();
		session.draft.open();
		await session.restoreDraft(async () => "saved comment");

		expect(session.draft.text).toBe("");
	});

	it("shares a pending restoration across remounts", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		const read = Promise.withResolvers<string | null>();
		const restoration = session.restoreDraft(() => read.promise);

		const remounted = session.restoreDraft(async () => "stale comment");
		read.resolve("saved comment");
		await Promise.all([restoration, remounted]);

		expect(session.draft.text).toBe("saved comment");
	});

	it("retains a failed restoration instead of reseeding on remount", async () => {
		const session = new ReviewComposerSession(shownAtOnce);
		const failure = new Error("draft unavailable");
		const restoration = session.restoreDraft(() => Promise.reject(failure));
		await expect(restoration).rejects.toBe(failure);

		const remounted = session.restoreDraft(async () => "stale comment");

		await expect(remounted).rejects.toBe(failure);
		expect(session.draft.text).toBe("");
	});

	describe("cancel", () => {
		it("removes the saved copy and closes the draft", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("never mind");
			let saved: string | null = "never mind";

			const closed = await session.cancel(async () => {
				saved = null;
			});

			expect(closed).toBe(true);
			expect(saved).toBeNull();
			expect(session.draft.editing).toBe(false);
		});

		it("is what the session is busy with until the saved copy is gone", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("never mind");
			const removal = Promise.withResolvers<void>();

			const cancelled = session.cancel(() => removal.promise);

			expect(session.busy).toBe("cancel");
			removal.resolve();
			await cancelled;
			expect(session.busy).toBeNull();
		});

		it("keeps text typed while the saved copy is removed", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("never mind");
			const removal = Promise.withResolvers<void>();
			const cancelled = session.cancel(() => removal.promise);

			session.draft.write("on second thought");
			removal.resolve();

			await expect(cancelled).resolves.toBe(false);
			expect(session.draft.text).toBe("on second thought");
		});

		it("leaves a comment that is being submitted", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("a comment");
			void session.draft.save("send", () => new Promise(() => {}));
			let removed = false;

			const closed = await session.cancel(async () => {
				removed = true;
			});

			expect(closed).toBe(false);
			expect(removed).toBe(false);
		});
	});

	describe("discardSaved", () => {
		it("removes the saved copy only once the save under way has settled", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("half a thought");
			const save = Promise.withResolvers<void>();
			const writes: string[] = [];
			session.markAutosavePending();
			void session.writeAutosave(async () => {
				await save.promise;
				writes.push("saved");
			});

			const discarded = session.discardSaved(async () => {
				writes.push("removed");
			});
			save.resolve();
			await discarded;

			expect(writes).toEqual(["saved", "removed"]);
		});

		it("keeps the saved copy of text typed while a save settles", async () => {
			const session = new ReviewComposerSession(shownAtOnce);
			session.draft.open("half a thought");
			const save = Promise.withResolvers<void>();
			session.markAutosavePending();
			void session.writeAutosave(() => save.promise);
			let removed = false;

			const discarded = session.discardSaved(async () => {
				removed = true;
			});
			session.draft.write("a whole thought");
			save.resolve();

			await expect(discarded).resolves.toBe(false);
			expect(removed).toBe(false);
		});
	});
});
