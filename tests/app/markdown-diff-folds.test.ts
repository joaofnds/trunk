import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

describe("the folds of a rendered markdown diff", () => {
	afterEach(teardown);

	// The pane opens in hunk mode, so this is the default reading of a rules
	// document whose body is one long list.
	it("hides a long list's unchanged items in hunk mode, and shows them all in full mode", async () => {
		const list = (third: string) =>
			Array.from({ length: 20 }, (_, i) =>
				i === 10 ? `- item ${i} ${third}` : `- item ${i}`,
			).join("\n");
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${list("old")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${list("new")}\n` },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.removedLines().length > 0 ? true : null,
		);
		await app.diffPane.showRendered();

		const items = await waitFor("the rendered list", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length > 0 ? rendered : null;
		});
		// One-line items, so the default 3-line context window reaches three
		// whole neighbours each side of the change — not all twenty. The
		// changed item reads "old new": the merged copy carries the del and the
		// ins together, which is the whole point of the inline view.
		expect(items).toEqual([
			"item 7",
			"item 8",
			"item 9",
			"item 10 old new",
			"item 11",
			"item 12",
			"item 13",
		]);
		// Two gaps — items 0-6 above the window, items 14-19 below it — so two
		// notes rather than one summary count.
		expect(app.diffPane.renderedFoldNotes()).toEqual([
			"7 items hidden",
			"6 items hidden",
		]);
		// The note is a real <li> inside the <ul>, not a document-level aside.
		// jsdom does not implement list-marker rendering, so the no-bullet half
		// of this (AC #5) is a claim to observe on screen, not to assert here.
		for (const note of app.diffPane.renderedFoldNoteElements()) {
			expect(note.tagName).toBe("LI");
		}

		await app.diffPane.showFullFile();

		await expect(
			waitFor("the full list", () => {
				const rendered = app.diffPane.renderedListItems();
				return rendered.length === 20 ? rendered : null;
			}),
		).resolves.toContain("item 0");
		expect(app.diffPane.renderedFoldNotes()).toEqual([]);
	});

	// João, 2026-09-07: "I still want the block level heading on the hunk view,
	// so if I'm editing a huge list of items under a heading, the heading shows
	// as context so I can know where that list is." The heading sits far
	// outside the context window — the filler paragraph between it and the list
	// is itself dropped — so only the heading exception puts it on screen.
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
				...Array.from({ length: 12 }, (_, i) =>
					i === 6 ? `- item ${i} ${third}` : `- item ${i}`,
				),
			].join("\n");
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${doc("old")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${doc("new")}\n` },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.removedLines().length > 0 ? true : null,
		);
		await app.diffPane.showRendered();

		await waitFor("the rendered list", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length > 0 ? rendered : null;
		});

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
			Array.from({ length: 20 }, (_, i) =>
				i === 9 ? `> - item ${ninth}` : `> - item ${i}`,
			).join("\n");
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${doc("nine")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${doc("NINE")}\n` },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.removedLines().length > 0 ? true : null,
		);
		await app.diffPane.showRendered();

		const items = await waitFor("the rendered quote", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length > 0 ? rendered : null;
		});
		expect(items.length).toBeLessThan(20);
		// The merged copy shows the word that left beside the one that arrived.
		expect(items.join(" ")).toContain("NINE");
		expect(app.diffPane.renderedWordAdded()).toEqual(["NINE"]);
		expect(app.diffPane.renderedFoldNotes().length).toBeGreaterThan(0);

		// And the whole quote is there when the reader asks for it.
		await app.diffPane.showFullFile();
		const full = await waitFor("the unfolded quote", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length === 20 ? rendered : null;
		});
		expect(full[9]).toContain("NINE");
	});

	// A table is the other container kind, and its rows are leaves too:
	// the note's cell must carry a colspan that reaches
	// every column, so it draws as a seam across the row rather than a label
	// stranded in the row's first cell with empty cells beside it.
	it("spans a table row with the fold note", async () => {
		const table = (changedAt: number, text: string) => {
			const rows = ["| a | b |", "| --- | --- |"];
			for (let i = 0; i < 20; i++)
				rows.push(i === changedAt ? `| r${i} | ${text} |` : `| r${i} | v |`);
			return rows.join("\n");
		};
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${table(10, "old")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${table(10, "new")}\n` },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.removedLines().length > 0 ? true : null,
		);
		await app.diffPane.showRendered();

		const notes = await waitFor("the table fold notes", () => {
			const found = app.diffPane.renderedFoldNoteElements();
			return found.length > 0 ? found : null;
		});
		expect(notes.length).toBeGreaterThan(0);
		for (const note of notes) {
			const cell = note.querySelector("td");
			expect(cell?.colSpan).toBe(2);
		}
	});
});
