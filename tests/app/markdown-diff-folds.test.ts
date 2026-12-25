import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

describe("the folds of a rendered markdown diff", () => {
	afterEach(teardown);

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

		await expect(
			waitFor("the full list", () => {
				const rendered = app.diffPane.renderedListItems();
				return rendered.length === 20 ? rendered : null;
			}),
		).resolves.toContain("item 0");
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
		expect(items.join(" ")).toContain("NINE");
		expect(app.diffPane.renderedWordAdded()).toEqual(["NINE"]);
		expect(app.diffPane.renderedFoldNotes().length).toBeGreaterThan(0);

		await app.diffPane.showFullFile();
		const full = await waitFor("the unfolded quote", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length === 20 ? rendered : null;
		});
		expect(full[9]).toContain("NINE");
	});

	it("spans a table row with the fold note", async () => {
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
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${table("old")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${table("new")}\n` },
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
		const spans = notes.map((note) => note.querySelector("td")?.colSpan);
		expect(spans).toEqual([2, 2]);
	});
});
