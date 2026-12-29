import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	countsShown,
	linesShownIn,
} from "../../__tests__/helpers/file-counts.js";
import { directoryNamed } from "../../__tests__/helpers/files/shown-file-list.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import {
	filesListed,
	marksIn,
	renamedFrom,
	ShownChangedFiles,
} from "../../__tests__/helpers/shown-changed-files.js";
import { pathKey } from "../../lib/files/file-status.js";
import { lineCountsOf } from "../../lib/files/line-counts.js";
import ChangedFileList from "./ChangedFileList.svelte";

const main = makeFile("src/main.ts");
const guide = makeFile("docs/guide.md");
const foo = renamedFrom("old/Foo.ts", "lib/new.ts");

describe(ChangedFileList, () => {
	beforeEach(() => stubLayout({ width: 300, height: 4000 }));

	it("opens a clicked file", async () => {
		const list = new ShownChangedFiles([main]);

		await fireEvent.click(getByTooltip(document.body, "src/main.ts"));

		expect(list.opened).toEqual(["src/main.ts"]);
	});

	describe("counting the lines that changed", () => {
		const lineCounts = lineCountsOf([
			{ path: "src/main.ts", insertions: 14, deletions: 0 },
			{ path: "src/old.ts", insertions: 0, deletions: 90 },
			{ path: "docs/guide.md", insertions: 0, deletions: 4784 },
		]);
		const files = [main, makeFile("src/old.ts"), guide];

		it("shows which folder holds the added lines", () => {
			new ShownChangedFiles(files, { lineCounts });

			expect(countsShown()).toEqual({
				files: "3 files changed",
				added: "+14",
				removed: "−4874",
			});
			expect(linesShownIn(directoryNamed("src"))).toEqual({
				added: "+14",
				removed: "−90",
			});
			expect(linesShownIn(directoryNamed("docs"))).toEqual({
				removed: "−4784",
			});
		});

		it("counts in a folder only the files the filter leaves", async () => {
			const list = new ShownChangedFiles(files, { lineCounts });

			await list.filterBy("main");

			expect(linesShownIn(directoryNamed("src"))).toEqual({ added: "+14" });
		});
	});

	describe("filtering its files", () => {
		it("starts from / in the tree, with the keys in the filter", async () => {
			const list = new ShownChangedFiles([main]);
			list.tree.focus();

			await fireEvent.keyDown(list.tree, { key: "/" });

			expect(list.filter).toHaveFocus();
		});

		it("finds a renamed file by the path it had, and opens nothing", async () => {
			const list = new ShownChangedFiles([main, foo], {
				selectedFile: pathKey("src/main.ts"),
			});

			await list.filterBy("old/foo");

			expect(filesListed()).toEqual(["lib/new.ts"]);
			expect(
				marksIn(getByTooltip(document.body, "old/Foo.ts → lib/new.ts")),
			).toEqual(["Foo", "old/"]);
			expect(screen.getByText("1 of 2 files changed")).toBeVisible();
			expect(list.opened).toEqual([]);
		});

		it("marks a path across its folder and its name", async () => {
			const list = new ShownChangedFiles([makeFile("scripts/drive/native.ts")]);

			await list.filterBy("dnv");

			expect(marksIn(directoryNamed("scripts/drive"))).toEqual(["d"]);
			expect(
				marksIn(getByTooltip(document.body, "scripts/drive/native.ts")),
			).toEqual(["n", "v"]);
		});

		it("sets a folder's name back while the filter marks only its files", async () => {
			const list = new ShownChangedFiles([makeFile("scripts/drive/native.ts")]);
			const folder = screen.getByText("scripts/drive");
			const weighty = folder.classList.contains("font-medium");

			await list.filterBy("native");

			expect(weighty).toBe(true);
			expect(screen.getByText("scripts/drive")).not.toHaveClass("font-medium");
		});

		it("shows a match in a folder the user had folded", async () => {
			const list = new ShownChangedFiles([main, foo]);
			await fireEvent.click(directoryNamed("lib"));

			await list.filterBy("new");

			expect(filesListed()).toEqual(["lib/new.ts"]);
		});

		it("folds and shows its matches without letting go of the filter", async () => {
			const list = new ShownChangedFiles([main, foo]);
			await list.filterBy("new");

			await fireEvent.click(list.foldAll);
			const whileFolded = filesListed();
			await fireEvent.click(list.foldAll);

			expect(whileFolded).toEqual([]);
			expect(filesListed()).toEqual(["lib/new.ts"]);
			expect(screen.getByText("1 of 2 files changed")).toBeVisible();
		});

		it("shows the next matches where the last ones were folded", async () => {
			const list = new ShownChangedFiles([main, foo]);
			await list.filterBy("new");
			await fireEvent.click(list.foldAll);

			await list.filterBy("main");

			expect(filesListed()).toEqual(["src/main.ts"]);
		});

		it("shows its matches again when a flat list becomes a tree", async () => {
			const list = new ShownChangedFiles([main, guide]);
			await list.filterBy("main");
			await fireEvent.click(list.foldAll);

			await list.given({ treeViewEnabled: false });
			await list.given({ treeViewEnabled: true });

			expect(filesListed()).toEqual(["src/main.ts"]);
		});
	});

	describe("leaving the filter with Escape", () => {
		it("puts the tree back as the user had folded it, with the keys", async () => {
			const list = new ShownChangedFiles([main, foo]);
			await fireEvent.click(directoryNamed("lib"));
			list.tree.focus();
			await fireEvent.keyDown(list.tree, { key: "/" });
			await list.filterBy("new");
			list.foldAll.focus();

			await fireEvent.keyDown(list.foldAll, { key: "Escape" });

			expect(filesListed()).toEqual(["src/main.ts"]);
			expect(screen.getByText("2 files changed")).toBeVisible();
			expect(list.tree).toHaveFocus();
		});

		it("gives the keys back to a control that went off meanwhile", async () => {
			const list = new ShownChangedFiles([main]);
			list.foldAll.focus();
			await fireEvent.keyDown(list.foldAll, { key: "/" });
			await list.given({ files: [makeFile("README.md")] });
			const { filter } = list;

			await fireEvent.keyDown(filter, { key: "Escape" });

			expect(list.foldAll).toBeDisabled();
			expect(list.foldAll).toHaveFocus();
		});
	});
});
