import { afterEach, describe, expect, it } from "vitest";
import { showRenderedDoc } from "./drivers/rendered-doc.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor, waitForSome } from "./harness/wait.js";
import { EDITED_LONG_LIST, editedDoc } from "./histories/edited-doc.js";

describe("the folds of a rendered markdown diff", () => {
	afterEach(teardown);

	it("hides a long list's unchanged items in hunk mode, and shows them all in full mode", async () => {
		const app = await setup({ repo: EDITED_LONG_LIST });
		await showRenderedDoc(app);

		const items = await waitForSome("the rendered list", () =>
			app.diffPane.renderedListItems(),
		);
		expect(items).toEqual([
			"item 7",
			"item 8",
			"item 9",
			"item 10 old new",
			"item 11",
			"item 12",
			"item 13",
		]);
		expect(app.diffPane.renderedFoldNotes()).toEqual([
			"7 items hidden",
			"6 items hidden",
		]);
		const notes = app.diffPane.renderedFoldNoteElements();
		expect(notes.map((note) => note.tagName)).toEqual(["LI", "LI"]);

		await app.diffPane.showFullFile();

		await waitFor(
			"the full list",
			() => app.diffPane.renderedListItems().length === 20,
		);
		expect(app.diffPane.renderedListItems()).toContain("item 0");
		expect(app.diffPane.renderedFoldNotes()).toEqual([]);
	});

	it("keeps the heading above an edited list, while the paragraph between it and the list folds away", async () => {
		const doc = (third: string) =>
			[
				"# Severity",
				"",
				Array.from(
					{ length: 12 },
					(_, i) => `Filler sentence ${i} that is not part of the list.`,
				).join("\n\n"),
				"",
				...Array.from({ length: 12 }, (_, i) => `- item ${i}`).with(
					6,
					`- item 6 ${third}`,
				),
			].join("\n");
		const app = await setup({
			repo: editedDoc({ before: doc("old"), after: doc("new") }),
		});
		await showRenderedDoc(app);

		await waitForSome("the rendered list", () =>
			app.diffPane.renderedListItems(),
		);

		const unchanged = app.diffPane.renderedUnchanged();
		expect(unchanged).toContain("Severity");
		// Every filler paragraph is more than three source lines from the
		// change, so none of them survives. If one did, the heading might be on
		// screen for its sake rather than by the heading rule.
		expect(unchanged.filter((t) => t.startsWith("Filler sentence"))).toEqual(
			[],
		);
	});

	it("folds a long list inside a blockquote", async () => {
		const doc = (ninth: string) =>
			Array.from({ length: 20 }, (_, i) => `> - item ${i}`)
				.with(9, `> - item ${ninth}`)
				.join("\n");
		const app = await setup({
			repo: editedDoc({ before: doc("nine"), after: doc("NINE") }),
		});
		await showRenderedDoc(app);

		const items = await waitForSome("the rendered quote", () =>
			app.diffPane.renderedListItems(),
		);
		expect(items.length).toBeLessThan(20);
		expect(items.join(" ")).toContain("NINE");
		expect(app.diffPane.renderedWordAdded()).toEqual(["NINE"]);
		expect(app.diffPane.renderedFoldNotes().length).toBeGreaterThan(0);

		await app.diffPane.showFullFile();
		await waitFor(
			"the unfolded quote",
			() => app.diffPane.renderedListItems().length === 20,
		);
		const full = app.diffPane.renderedListItems();
		expect(full[9]).toContain("NINE");
	});

	it("folds a table's rows under its header, in a note as wide as the table", async () => {
		const table = (tenth: string) =>
			[
				"| a | b |",
				"| --- | --- |",
				...Array.from({ length: 20 }, (_, row) => `| r${row} | v |`).with(
					10,
					`| r10 | ${tenth} |`,
				),
			].join("\n");
		const app = await setup({
			repo: editedDoc({ before: table("old"), after: table("new") }),
		});
		await showRenderedDoc(app);

		const notes = await waitForSome("the table fold notes", () =>
			app.diffPane.renderedFoldNoteElements(),
		);
		const spans = notes.map((note) => note.querySelector("td")?.colSpan);
		expect(spans).toEqual([2, 2]);
		expect(app.diffPane.renderedFoldNotes()).toEqual([
			"7 rows hidden",
			"6 rows hidden",
		]);
		expect(app.diffPane.renderedColumns()).toEqual(["a", "b"]);
	});
});
