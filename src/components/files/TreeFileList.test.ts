import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { commentPills } from "../../__tests__/helpers/comment-pills.js";
import {
	directoryNamed,
	fileTree,
	flatList,
	showFileList,
} from "../../__tests__/helpers/files/shown-file-list.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { type FileKey, pathKey } from "../../lib/files/file-status.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import TreeFileList from "./TreeFileList.svelte";

describe(TreeFileList, () => {
	// The list builds only the rows in view, and jsdom lays nothing out, so it is
	// given a viewport tall enough to hold every row.
	beforeEach(() => stubLayout({ width: 300, height: 4000 }));

	describe("when flat", () => {
		it("is a listbox of options", () => {
			showFileList(["src/a.ts", "README.md"]);

			expect(within(flatList()).getAllByRole("option")).toHaveLength(2);
		});

		it("shows the filename before its directory", () => {
			showFileList(["src/a.ts"]);

			expect(getByTooltip(document.body, "src/a.ts")).toHaveTextContent(
				/a\.ts\s*src/,
			);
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
			expect(getByTooltip(document.body, "dir:docs")).toBeVisible();
		});

		it("lifts its cursor's row in the neutral key fill while it holds the focus", () => {
			showFileList(["src/a.ts"], { treeMode: true });

			expect(fileTree()).toHaveClass("keyed-list");
		});

		it("adds up a folded directory's comments by state", async () => {
			showFileList(["src/a.ts", "src/b.ts"], {
				treeMode: true,
				commentTallies: new Map<FileKey, ReviewTally>([
					[pathKey("src/a.ts"), { addressed: 1 }],
					[pathKey("src/b.ts"), { open: 2 }],
				]),
			});

			await fireEvent.click(directoryNamed("src"));

			expect(commentPills(directoryNamed("src"))).toEqual([
				"2 open",
				"1 addressed",
			]);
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
			["holds", "a file in it", "src/a.ts", true],
			["offers", "a file outside it", "README.md", false],
		])("%s a directory's action while %s is busy", (_, __, busy, held) => {
			showFileList(["src/a.ts", "src/b.ts", "README.md"], {
				treeMode: true,
				busy: [busy],
			});

			expect(
				screen.getByRole("button", { name: "Stage directory", busy: held }),
			).toBeInTheDocument();
		});
	});
});
