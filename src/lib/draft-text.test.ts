import { describe, expect, it } from "vitest";
import { DraftText } from "./draft-text.svelte.js";

function openDraft(text: string): DraftText {
	const draft = new DraftText();
	draft.open(text);
	return draft;
}

describe("DraftText", () => {
	describe("send", () => {
		it("writes the text and closes once it is saved", async () => {
			const draft = openDraft("a note");
			const written: string[] = [];

			await draft.send("submit", async (text) => {
				written.push(text);
				return true;
			});

			expect(written).toEqual(["a note"]);
			expect(draft.editing).toBe(false);
			expect(draft.text).toBe("");
		});

		it("names the action under way until the write settles", async () => {
			const draft = openDraft("a note");
			const write = Promise.withResolvers<boolean>();

			const sent = draft.send("hold", () => write.promise);

			expect(draft.sending).toBe("hold");
			write.resolve(true);
			await sent;
			expect(draft.sending).toBeNull();
		});

		it("keeps the text when the write is refused", async () => {
			const draft = openDraft("a note");

			await draft.send("submit", async () => false);

			expect(draft.editing).toBe(true);
			expect(draft.text).toBe("a note");
			expect(draft.sending).toBeNull();
		});

		it("keeps the text when the write fails", async () => {
			const draft = openDraft("a note");
			const failure = new Error("offline");

			const sent = draft.send("submit", () => Promise.reject(failure));

			await expect(sent).rejects.toBe(failure);
			expect(draft.text).toBe("a note");
			expect(draft.sending).toBeNull();
		});

		it("keeps text typed while the write was under way", async () => {
			const draft = openDraft("a note");
			const write = Promise.withResolvers<boolean>();
			const sent = draft.send("submit", () => write.promise);

			draft.text = "a second thought";
			write.resolve(true);
			await sent;

			expect(draft.text).toBe("a second thought");
		});

		it("writes nothing while the text is blank", async () => {
			const draft = openDraft("   ");
			const written: string[] = [];

			await draft.send("submit", async (text) => {
				written.push(text);
				return true;
			});

			expect(written).toEqual([]);
			expect(draft.editing).toBe(true);
		});

		it("writes once while a write is under way", async () => {
			const draft = openDraft("a note");
			const write = Promise.withResolvers<boolean>();
			const written: string[] = [];
			const record = (text: string) => {
				written.push(text);
				return write.promise;
			};

			const sent = draft.send("submit", record);
			await draft.send("hold", record);
			write.resolve(true);
			await sent;

			expect(written).toEqual(["a note"]);
		});

		it.each([
			{ outcome: "closed", saved: true, closed: true },
			{ outcome: "stayed open", saved: false, closed: false },
		])("tells the caller the draft $outcome", async ({ saved, closed }) => {
			const draft = openDraft("a note");

			const result = await draft.send("submit", async () => saved);

			expect(result).toBe(closed);
		});
	});
});
