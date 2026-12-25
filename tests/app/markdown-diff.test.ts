import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { EDITED_MARKDOWN } from "./histories/two-markdown-commits.js";

describe("the rendered markdown diff", () => {
	afterEach(teardown);

	it("renders the changed paragraphs on the sides the plain diff shows", async () => {
		const app = await setup({ repo: EDITED_MARKDOWN });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.addedLines().includes("fresh paragraph") ? true : null,
		);
		expect(app.staging.removedLines()).toContain("doomed paragraph");

		await app.diffPane.showRendered();

		await expect(
			waitFor("the green rendered block", () => {
				const blocks = app.diffPane.renderedAdded();
				return blocks.length > 0 ? blocks : null;
			}),
		).resolves.toEqual(["fresh paragraph"]);
		expect(app.diffPane.renderedRemoved()).toEqual(["doomed paragraph"]);
	});

	it("marks a clause removed from a bullet inside the item, with no wash", async () => {
		const app = await setup({
			repo: {
				steps: [
					{
						step: "file",
						path: "doc.md",
						content:
							"- On conflict, the specific rule governs. The repo's own file wins over this skill. A language file wins over this core file.\n- Resolve conflicts out loud.\n",
					},
					{ step: "commit", message: "base" },
					{
						step: "file",
						path: "doc.md",
						content:
							"- On conflict, the specific rule governs. A language file wins over this core file.\n- Resolve conflicts out loud.\n",
					},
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

		const marks = await waitFor("the del word mark", () => {
			const texts = app.diffPane.renderedWordDeleted();
			return texts.length > 0 ? texts : null;
		});

		expect(marks.join(" ")).toContain("repo's own file wins over this skill");
		expect(
			app.diffPane.renderedWashed().length,
			"no block keeps the full wash",
		).toBe(0);
	});

	it("tints the one item of a list whose only edit is markup", async () => {
		const doc = (emphasis: string) =>
			[
				"1. plain step one",
				"2. plain step two",
				`3. compare against ${emphasis}the stored baseline${emphasis} first`,
			].join("\n");
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "doc.md", content: `${doc("**")}\n` },
					{ step: "commit", message: "base" },
					{ step: "file", path: "doc.md", content: `${doc("")}\n` },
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
		expect(items.length).toBeGreaterThan(0);
		expect(items[items.length - 1]).toContain("the stored baseline");

		const tinted = await waitFor("the tinted item", () => {
			const added = app.diffPane.renderedAdded();
			return added.length > 0 ? added : null;
		});
		expect(tinted).toHaveLength(1);
		expect(tinted[0]).toContain("the stored baseline");
		expect(app.diffPane.renderedWordDeleted()).toEqual([]);
		expect(app.diffPane.renderedWordAdded()).toEqual([]);

		await app.diffPane.showFullFile();
		const full = await waitFor("the unfolded list", () => {
			const rendered = app.diffPane.renderedListItems();
			return rendered.length === 3 ? rendered : null;
		});
		expect(full[2]).toContain("the stored baseline");
	});

	it("says a rewrapped paragraph renders identically", async () => {
		const app = await setup({
			repo: {
				steps: [
					{
						step: "file",
						path: "doc.md",
						content:
							"State a finding as fact. No headline in front of it,\nand no account of how or when you found it.\n",
					},
					{ step: "commit", message: "base" },
					{
						step: "file",
						path: "doc.md",
						content:
							"State a finding as fact. No headline in\nfront of it, and no account of how or when\nyou found it.\n",
					},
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

		await expect(
			waitFor("the reflow note", () => {
				const notes = app.diffPane.renderedBlockNotes();
				return notes.length > 0 ? notes : null;
			}),
		).resolves.toEqual(["Reflowed but renders identically"]);
	});

	it("shows one merged copy per changed list, with no style to choose", async () => {
		const app = await setup({
			repo: {
				steps: [
					{
						step: "file",
						path: "doc.md",
						content: "- keep one\n- old third here\n- keep two\n",
					},
					{ step: "commit", message: "base" },
					{
						step: "file",
						path: "doc.md",
						content: "- keep one\n- new third here\n- keep two\n",
					},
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

		const dels = await waitFor("the merged del mark", () => {
			const texts = app.diffPane.renderedWordDeleted();
			return texts.length > 0 ? texts : null;
		});
		expect(dels).toEqual(["old"]);
		expect(app.diffPane.renderedWordAdded()).toEqual(["new"]);
		expect(app.diffPane.renderedRemoved()).toEqual([]);
		expect(app.diffPane.renderedAdded()).toEqual([]);
	});
});
