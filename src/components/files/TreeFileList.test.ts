import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	directoryNamed,
	fileTree,
	flatList,
	showFileList,
} from "../../__tests__/helpers/shown-file-list.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import TreeFileList from "./TreeFileList.svelte";

describe(TreeFileList, () => {
	// The list builds only the rows in view, and jsdom lays nothing out, so it is
	// given a viewport tall enough to hold every row.
	beforeEach(() => stubLayout({ width: 300, height: 4000 }));
	afterEach(restoreLayout);

	describe("when flat", () => {
		it("is a listbox of options", () => {
			showFileList(["src/a.ts", "README.md"]);

			expect(within(flatList()).getAllByRole("option")).toHaveLength(2);
		});

		it("shows the filename before its directory", () => {
			showFileList(["src/a.ts"]);

			expect(screen.getByTitle("src/a.ts")).toHaveTextContent(/a\.ts\s*src/);
		});

		it("lifts its cursor's row in the neutral key fill while it holds the focus", () => {
			showFileList(["src/a.ts"]);

			expect(flatList()).toHaveClass("keyed-list");
		});
	});

	describe("as a tree", () => {
		it("lists each directory over its files", () => {
			showFileList(["src/a.ts", "README.md"], { treeMode: true });

			const items = within(fileTree()).getAllByRole("treeitem");
			expect(
				items.map((item) => item.getAttribute("data-path") ?? "a directory"),
			).toEqual(["a directory", "src/a.ts", "README.md"]);
		});

		it("joins directories that hold nothing but each other", () => {
			showFileList(["src/lib/utils.ts", "src/lib/types.ts"], {
				treeMode: true,
			});

			expect(screen.getByText("src/lib")).toBeInTheDocument();
		});

		it("opens where a filename looks like a directory's key", async () => {
			const list = showFileList(["docs/a.ts", "dir:docs"]);

			await list.given({ treeMode: true });

			expect(directoryNamed("docs")).toBeVisible();
			expect(screen.getByTitle("dir:docs")).toBeVisible();
		});

		it("lifts its cursor's row in the neutral key fill while it holds the focus", () => {
			showFileList(["src/a.ts"], { treeMode: true });

			expect(fileTree()).toHaveClass("keyed-list");
		});

		it("adds up a folded directory's comments by state", async () => {
			showFileList(["src/a.ts", "src/b.ts"], {
				treeMode: true,
				commentTallies: new Map<string, ReviewTally>([
					["src/a.ts", { addressed: 1 }],
					["src/b.ts", { open: 2 }],
				]),
			});

			await fireEvent.click(directoryNamed("src"));

			const [open, addressed, ...others] = directoryNamed(
				"src",
			).querySelectorAll(".comment-badge-pill");
			expect(open).toHaveTextContent("2");
			expect(open).toHaveClass("tone-open");
			expect(addressed).toHaveTextContent("1");
			expect(addressed).toHaveClass("tone-addressed");
			expect(others).toEqual([]);
		});
	});

	describe("opening and staging", () => {
		it("opens a clicked file", async () => {
			const { asked } = showFileList(["src/a.ts"]);

			await fireEvent.click(screen.getByRole("option"));

			expect(asked).toEqual(["open src/a.ts"]);
		});

		it("stages a file from its action without opening it", async () => {
			const { asked } = showFileList(["src/a.ts"]);

			await press("Stage file");

			expect(asked).toEqual(["stage src/a.ts"]);
		});

		it("stages a directory from its action without folding it", async () => {
			const { asked } = showFileList(["src/a.ts"], { treeMode: true });

			await press("Stage directory");

			expect(asked).toEqual(["stage src/"]);
			expect(directoryNamed("src")).toHaveAttribute("aria-expanded", "true");
		});

		it.each([
			["withholds", "a file in it", "src/a.ts", 0],
			["offers", "a file outside it", "README.md", 1],
		])("%s a directory's action while %s is busy", (_, __, busy, offered) => {
			showFileList(["src/a.ts", "src/b.ts", "README.md"], {
				treeMode: true,
				loadingFiles: new Set([busy]),
			});

			expect(
				screen.queryAllByRole("button", { name: "Stage directory" }),
			).toHaveLength(offered);
		});
	});
});
