import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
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

const ABC = ["a.ts", "b.ts", "c.ts"];

describe(TreeFileList, () => {
	beforeEach(() => stubLayout({ width: 300, height: 4000 }));

	describe("the cursor", () => {
		it("moves with the arrow keys", async () => {
			showFileList(ABC);

			await pressKey(flatList(), "ArrowDown");
			flatList().focus();
			await tick();

			expect(cursorRow()).toHaveTextContent("b.ts");
		});

		it("moves to a clicked file", async () => {
			showFileList(ABC);
			flatList().focus();

			await fireEvent.click(screen.getByText("c.ts"));

			expect(cursorRow()).toHaveTextContent("c.ts");
		});

		it("moves on from a clicked file with the arrow keys, opening each", async () => {
			const { asked } = showFileList(ABC);
			flatList().focus();
			await fireEvent.click(screen.getByText("c.ts"));

			await pressKey(flatList(), "ArrowUp");

			expect(asked).toEqual(["open c.ts", "open b.ts"]);
			expect(cursorRow()).toHaveTextContent("b.ts");
		});

		it("leaves Space on a file to the list's scroll", async () => {
			const { asked } = showFileList(["a.ts"]);

			const unhandled = await pressKey(flatList(), " ");

			expect(unhandled).toBe(true);
			expect(asked).toEqual([]);
		});
	});

	it("takes the focus back from a file's button", () => {
		showFileList(["a.ts"]);

		screen.getByRole("option").focus();

		expect(flatList()).toHaveFocus();
	});

	describe("when its parent selects a file", () => {
		it("marks no file while none is open and the list is not focused", () => {
			showFileList(ABC, { selectedPath: null });

			expect(screen.queryByRole("option", { selected: true })).toBeNull();
		});

		it("marks its cursor while the list holds the focus", async () => {
			showFileList(ABC, { selectedPath: null });

			flatList().focus();
			await tick();

			expect(cursorRow()).toHaveTextContent("a.ts");
		});

		it("keeps the open file marked once the list lets go of the focus", async () => {
			showFileList(ABC, { selectedPath: "b.ts" });
			flatList().focus();
			await pressKey(flatList(), "ArrowDown");

			flatList().blur();
			await tick();

			expect(cursorRow()).toHaveTextContent("b.ts");
		});

		it("moves the cursor to it from a row still shown", async () => {
			const list = showFileList(ABC, { selectedPath: "a.ts" });

			await list.given({ selectedPath: "c.ts" });

			expect(cursorRow()).toHaveTextContent("c.ts");
		});

		it("keeps the cursor on it when the list becomes a tree", async () => {
			const list = showFileList(ABC, { selectedPath: "c.ts" });

			await list.given({ treeMode: true });

			expect(cursorRow()).toHaveTextContent("c.ts");
		});

		it("moves the cursor to a file selected again after the selection was dropped", async () => {
			const list = showFileList(ABC, { selectedPath: "c.ts" });
			await list.given({ selectedPath: null });
			await pressKey(flatList(), "ArrowUp");

			await list.given({ selectedPath: "c.ts" });

			expect(cursorRow()).toHaveTextContent("c.ts");
		});
	});

	describe("when a directory folds over the open file", () => {
		const props = { treeMode: true, selectedPath: "src/lib/a.ts" };
		const paths = [props.selectedPath, "src/main.ts", "tests/b.ts"];

		it("marks the directory that hides it", async () => {
			showFileList(paths, props);

			await fireEvent.click(directoryNamed("src"));
			directoryNamed("src").blur();
			await tick();

			expect(cursorRow()).toBe(directoryNamed("src"));
		});

		it("marks the file again once the directory unfolds", async () => {
			showFileList(paths, props);
			await fireEvent.click(directoryNamed("src"));

			await fireEvent.click(directoryNamed("src"));
			directoryNamed("src").blur();
			await tick();

			expect(cursorRow()).toHaveAttribute("data-path", props.selectedPath);
		});

		it("puts the cursor on the directory when every one folds", async () => {
			const expansion = new FileTreeExpansion(
				() => true,
				() => "",
			);
			showFileList(["docs/b.ts", ...paths], { ...props, expansion });

			expansion.setAll(false);
			await tick();
			fileTree().focus();
			await tick();

			expect(cursorRow()).toBe(directoryNamed("src"));
		});
	});

	describe("on a directory", () => {
		const paths = ["src/a.ts", "README.md"];

		it("leaves the focus on it once clicked", async () => {
			showFileList(paths, { treeMode: true });

			await fireEvent.click(directoryNamed("src"));

			expect(directoryNamed("src")).toHaveFocus();
			expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "false");
		});

		it("moves into it with ArrowRight", async () => {
			showFileList(paths, { treeMode: true });
			directoryNamed("src").focus();

			await pressKey(directoryNamed("src"), "ArrowRight");

			expect(cursorRow()).toHaveTextContent("a.ts");
		});

		it("opens the child the keys moved to, and leaves it unfolded", async () => {
			const { asked } = showFileList(paths, { treeMode: true });
			directoryNamed("src").focus();
			await pressKey(directoryNamed("src"), "ArrowRight");

			await pressKey(document.activeElement ?? document.body, "Enter");

			expect(asked).toEqual(["open src/a.ts"]);
			expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "true");
		});

		it.each(["Enter", " "])(
			"leaves %j to a directory that holds the focus",
			async (key) => {
				const { asked } = showFileList(paths, {
					treeMode: true,
					selectedPath: "README.md",
				});
				await fireEvent.click(directoryNamed("src"));

				const unhandled = await pressKey(directoryNamed("src"), key);

				expect(unhandled).toBe(true);
				expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "false");
				expect(asked).toEqual([]);
			},
		);

		it.each(["README.md", "docs/a.ts"])(
			"stays on the selected %s when a directory is clicked",
			async (selectedPath) => {
				showFileList(["src/a.ts", selectedPath], {
					treeMode: true,
					selectedPath,
				});

				await fireEvent.click(directoryNamed("src"));

				expect(cursorRow()).toHaveAttribute("data-path", selectedPath);
			},
		);

		it("stays on the one the keys fold while another file is open", async () => {
			showFileList(["docs/a.ts", "src/b.ts"], {
				treeMode: true,
				selectedPath: "src/b.ts",
			});
			fileTree().focus();
			await pressKey(fileTree(), "ArrowLeft");
			await pressKey(fileTree(), "ArrowUp");
			await pressKey(fileTree(), "ArrowUp");

			await pressKey(fileTree(), "ArrowLeft");

			expect(cursorRow()).toBe(directoryNamed("docs"));
		});

		it.each(["Enter", " ", "ArrowRight"])("unfolds it on %j", async (key) => {
			showFileList(["src/a.ts"], { treeMode: true });
			await fireEvent.click(directoryNamed("src"));

			await pressKey(fileTree(), key);

			expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "true");
		});

		it.each(["Enter", " ", "ArrowLeft"])("folds it on %j", async (key) => {
			showFileList(["src/a.ts"], { treeMode: true });

			await pressKey(fileTree(), key);

			expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "false");
		});
	});
});
