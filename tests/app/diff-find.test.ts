import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

describe("find in a diff", () => {
	afterEach(teardown);

	it("finds the passage being read while the commit's diff stays open", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "notes.txt", content: "value in the diff\n" },
					{
						step: "commit",
						message: "Change notes\n\nWhy this change matters",
					},
				],
			},
		});
		await app.repo.open();
		await app.repo.selectCommit("Change notes");
		await app.commitDetail.openFile("notes.txt");
		await waitFor(
			"the committed diff",
			() => app.diffPane.selectedPath() === "notes.txt" || null,
		);
		await app.events.searchToggle();
		await app.search.query("value");
		await waitFor(
			"the highlighted code",
			() => app.diffPane.markedLine() === "value in the diff" || null,
		);
		await app.commitDetail.readBody();
		await app.events.searchToggle();
		await app.search.query("this change");
		await expect(
			waitFor("the exact marked passage", () =>
				app.commitDetail.markedPassage(),
			),
		).resolves.toBe("this change");
		await app.search.escapeFromNavigation();
		await app.settled();
		expect(app.commitDetail.markedPassage()).toBeNull();
		expect(app.diffPane.markedLine()).toBe("value in the diff");
		expect(app.diffPane.selectedPath()).toBe("notes.txt");
	});

	it("opens while the commit's diff loads and searches it once it arrives", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "notes.txt", content: "value in the diff\n" },
					{ step: "commit", message: "Change notes" },
				],
			},
		});
		await app.repo.open();
		await app.repo.selectCommit("Change notes");
		const diff = app.holdNextCommandReply("diff_commit_file");
		await app.commitDetail.openFile("notes.txt");
		await diff.entered();

		await app.events.searchToggle();
		await app.search.query("value");
		diff.release();

		await expect(
			waitFor("the marked line", () => app.diffPane.markedLine()),
		).resolves.toBe("value in the diff");
	});

	it("closes when the diff that arrives has no text to search", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "bundle.zip", content: "PK\u0000\u0001" },
					{ step: "commit", message: "Add bundle" },
				],
			},
		});
		await app.repo.open();
		await app.repo.selectCommit("Add bundle");
		const diff = app.holdNextCommandReply("diff_commit_file");
		await app.commitDetail.openFile("bundle.zip");
		await diff.entered();

		await app.events.searchToggle();
		await app.search.query("PK");
		diff.release();

		await expect(
			waitFor("the search bar to close", () => !app.search.isOpen() || null),
		).resolves.toBe(true);
	});

	it("searches the open working-tree diff from the native Find command", async () => {
		const added = Array.from(
			{ length: 400 },
			(_, line) => `added line ${line}`,
		).join("\n");
		const app = await setup({
			viewportHeight: 240,
			repo: {
				steps: [
					{ step: "file", path: "notes.txt", content: "old needle\n" },
					{ step: "commit", message: "base" },
					{
						step: "file",
						path: "notes.txt",
						content: `${added}\nnew needle\n`,
					},
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("notes.txt");
		await waitFor(
			"the working-tree diff",
			() => app.staging.addedLines().includes("added line 0") || null,
		);

		expect(app.staging.addedLines()).not.toContain("new needle");
		await app.events.searchToggle();
		await app.search.query("NEEDLE");

		await expect(
			waitFor("the diff match count", () => app.search.matchCount()),
		).resolves.toBe("1 of 2");
		await expect(
			waitFor("the marked deletion", () => app.diffPane.markedLine()),
		).resolves.toBe("old needle");
		await app.search.step(true);
		await waitFor(
			"the offscreen addition after backward wrap",
			() => app.diffPane.markedLine() === "new needle" || null,
		);
		expect(app.search.matchCount()).toBe("2 of 2");

		await app.search.step();
		await waitFor(
			"the deletion after forward wrap",
			() => app.diffPane.markedLine() === "old needle" || null,
		);
		expect(app.search.matchCount()).toBe("1 of 2");
	});

	it("goes back to a match that is alone once the reader scrolls away", async () => {
		const lines = Array.from({ length: 400 }, (_, line) => `line ${line}`);
		const app = await setup({
			viewportHeight: 240,
			repo: {
				steps: [
					{
						step: "file",
						path: "notes.txt",
						content: [...lines, "a needle\n"].join("\n"),
					},
					{ step: "commit", message: "Add notes" },
				],
			},
		});
		await app.repo.open();
		await app.repo.selectCommit("Add notes");
		await app.commitDetail.openFile("notes.txt");
		await app.events.searchToggle();
		await app.search.query("needle");
		await waitFor("the marked line", () => app.diffPane.markedLine());
		app.diffPane.scrollToTop();
		await waitFor(
			"the marked line to leave the window",
			() => app.diffPane.markedLine() === null || null,
		);

		await app.search.step();

		await expect(
			waitFor("the marked line again", () => app.diffPane.markedLine()),
		).resolves.toBe("a needle");
	});
});
