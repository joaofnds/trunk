import { describe, expect, it } from "vitest";
import { openDraft } from "../../__tests__/helpers/review/opened-draft.js";
import { DraftText } from "./draft-text.svelte.js";

describe(DraftText, () => {
	describe("save", () => {
		it("writes the text and closes once it is saved", async () => {
			const draft = openDraft("a note");
			const written: string[] = [];

			await draft.save("send", async (text) => {
				written.push(text);
				return true;
			});

			expect(written).toEqual(["a note"]);
			expect(draft.editing).toBe(false);
			expect(draft.text).toBe("");
		});

		it("names the delivery under way until the write settles", async () => {
			const draft = openDraft("a note");
			const write = Promise.withResolvers<boolean>();

			const saving = draft.save("hold", () => write.promise);

			expect(draft.busy).toBe("hold");
			write.resolve(true);
			await saving;
			expect(draft.busy).toBeNull();
		});

		it("keeps the text when the write is refused", async () => {
			const draft = openDraft("a note");

			await draft.save("send", async () => false);

			expect(draft.editing).toBe(true);
			expect(draft.text).toBe("a note");
			expect(draft.busy).toBeNull();
		});

		it("keeps the text when the write fails", async () => {
			const draft = openDraft("a note");
			const failure = new Error("offline");

			const saving = draft.save("send", () => Promise.reject(failure));

			await expect(saving).rejects.toBe(failure);
			expect(draft.text).toBe("a note");
			expect(draft.busy).toBeNull();
		});

		it("keeps text typed while the write was under way", async () => {
			const draft = openDraft("a note");
			const write = Promise.withResolvers<boolean>();
			const saving = draft.save("send", () => write.promise);

			draft.write("a second thought");
			write.resolve(true);
			await saving;

			expect(draft.text).toBe("a second thought");
		});

		it("keeps the text on screen until what it saved shows", async () => {
			const asked = Promise.withResolvers<void>();
			const shown = Promise.withResolvers<void>();
			const draft = openDraft("a note", () => {
				asked.resolve();
				return shown.promise;
			});

			const saving = draft.save("send", async () => true);
			await asked.promise;

			expect(draft.text).toBe("a note");
			expect(draft.busy).toBe("send");
			shown.resolve();
			await saving;
			expect(draft.editing).toBe(false);
		});

		it("keeps text typed while what it saved comes up", async () => {
			const asked = Promise.withResolvers<void>();
			const shown = Promise.withResolvers<void>();
			const draft = openDraft("a note", () => {
				asked.resolve();
				return shown.promise;
			});
			const saving = draft.save("send", async () => true);
			await asked.promise;

			draft.write("a second thought");
			shown.resolve();
			await saving;

			expect(draft.text).toBe("a second thought");
		});

		it("writes nothing while the text is blank", async () => {
			const draft = openDraft("   ");
			const written: string[] = [];

			await draft.save("send", async (text) => {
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

			const saving = draft.save("send", record);
			await draft.save("hold", record);
			write.resolve(true);
			await saving;

			expect(written).toEqual(["a note"]);
		});

		it.each([
			{ outcome: "closed", saved: true, closed: true },
			{ outcome: "stayed open", saved: false, closed: false },
		])("tells the caller the draft $outcome", async ({ saved, closed }) => {
			const draft = openDraft("a note");

			const result = await draft.save("send", async () => saved);

			expect(result).toBe(closed);
		});
	});
});
