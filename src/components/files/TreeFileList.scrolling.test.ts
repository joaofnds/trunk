import { fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	paneAroundList,
	scrollTo,
} from "../../__tests__/helpers/files/scrolling-pane.js";
import {
	cursorRow,
	directoryNamed,
	fileTree,
	flatList,
	pressKey,
	showFileList,
} from "../../__tests__/helpers/files/shown-file-list.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { FileTreeExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import TreeFileList from "./TreeFileList.svelte";

const ROW = 28;
const VIEWPORT = 10 * ROW;
const paths = Array.from(
	{ length: 500 },
	(_, i) => `file-${String(i).padStart(3, "0")}.ts`,
);

describe(TreeFileList, () => {
	describe("with more files than its viewport holds", () => {
		beforeEach(() => stubLayout({ width: 300, height: VIEWPORT }));

		it("builds the rows in view and a viewport either side, not all of them", () => {
			showFileList(paths);

			const built = screen.getAllByRole("option").length;
			expect(built).toBeGreaterThanOrEqual(VIEWPORT / ROW);
			expect(built).toBeLessThanOrEqual((3 * VIEWPORT) / ROW + 1);
		});

		it("builds the rows a scroll brings into view", async () => {
			showFileList(paths);

			await scrollTo(flatList(), 300 * ROW);

			expect(screen.getByText("file-300.ts")).toBeInTheDocument();
			expect(screen.queryByText("file-000.ts")).toBeNull();
		});

		it("builds the rows in sight when the pane around it scrolls instead", async () => {
			const pane = paneAroundList(VIEWPORT, paths.length * ROW);
			showFileList(paths, {}, pane);

			await scrollTo(pane, 300 * ROW);

			expect(screen.getByText("file-300.ts")).toBeInTheDocument();
			expect(screen.queryByText("file-000.ts")).toBeNull();
		});

		it("scrolls to keep the cursor in sight as the arrow keys move it down", async () => {
			showFileList(paths, { selectedPath: "file-009.ts" });
			await tick();

			await pressKey(flatList(), "ArrowDown");
			flatList().focus();
			await tick();

			expect(flatList().scrollTop).toBe(11 * ROW - VIEWPORT);
			expect(cursorRow()).toHaveTextContent("file-010.ts");
		});

		it("scrolls to the file its parent selects", async () => {
			showFileList(paths, { selectedPath: "file-400.ts" });

			await tick();

			expect(flatList().scrollTop).toBe(401 * ROW - VIEWPORT);
			expect(screen.getByText("file-400.ts")).toBeInTheDocument();
		});

		it("stays put when a sibling folds a directory it does not hold", async () => {
			const expansion = new FileTreeExpansion(
				() => true,
				() => "",
			);
			const inTree = { treeMode: true, expansion };
			const staged = showFileList(
				["docs/readme.md", "notes/guide.md", ...paths],
				inTree,
			);
			showFileList(["work/task.md"], inTree);
			await fireEvent.click(directoryNamed("notes"));
			await staged.given({ selectedPath: "file-499.ts" });
			const tree = within(staged.container).getByRole("tree");
			await scrollTo(tree, 0);

			await fireEvent.click(directoryNamed("work"));

			expect(tree.scrollTop).toBe(0);
			expect(getByTooltip(tree, "file-000.ts")).toBeVisible();
		});

		describe("when a nested file is selected", () => {
			const selectedPath = "src/review/threads/index.ts";
			const files = [
				...paths.map((path) => `${path}/index.ts`),
				"src/review/comments/index.ts",
				selectedPath,
			].map((path) => makeFile(path));

			it("stays where it was as the list becomes a tree and a list again", async () => {
				const list = showFileList([], { files, selectedPath });
				await scrollTo(flatList(), 0);

				await list.given({ treeMode: true });
				const asTree = fileTree().scrollTop;
				await list.given({ treeMode: false });

				expect([asTree, flatList().scrollTop]).toEqual([0, 0]);
			});

			it("keeps the reader's place as the list becomes a tree", async () => {
				const list = showFileList([], { files, selectedPath });
				await scrollTo(flatList(), 300 * ROW);

				await list.given({ treeMode: true });

				expect(fileTree().scrollTop).toBe(300 * ROW);
			});

			it("stays where it was as a directory above it folds and unfolds", async () => {
				showFileList([], { files, selectedPath, treeMode: true });
				await scrollTo(fileTree(), 0);

				await fireEvent.click(directoryNamed("file-000.ts"));
				const folded = fileTree().scrollTop;
				await fireEvent.click(directoryNamed("file-000.ts"));

				expect([folded, fileTree().scrollTop]).toEqual([0, 0]);
			});

			it("stays where it was as every directory folds and unfolds", async () => {
				const expansion = new FileTreeExpansion(
					() => true,
					() => "",
				);
				showFileList([], { files, selectedPath, treeMode: true, expansion });
				await scrollTo(fileTree(), 0);

				expansion.setAll(false);
				await tick();
				const folded = fileTree().scrollTop;
				expansion.setAll(true);
				await tick();

				expect([folded, fileTree().scrollTop]).toEqual([0, 0]);
			});

			it("stays where it was as files join the list above it", async () => {
				const list = showFileList([], { files, selectedPath });
				await scrollTo(flatList(), 0);

				await list.given({ files: [makeFile("another.ts"), ...files] });

				expect(flatList().scrollTop).toBe(0);
			});
		});
	});
});
