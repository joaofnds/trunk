import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { linesShownIn } from "../../__tests__/helpers/file-counts.js";
import {
	directoryAction,
	directoryHiding,
	directoryOf,
	directoryRow,
	showDirectoryRow,
} from "../../__tests__/helpers/files/shown-directory-row.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { treeIndent } from "../../lib/chrome-heights.js";
import { lineCountsOf } from "../../lib/files/line-counts.js";
import DirectoryRow from "./DirectoryRow.svelte";

describe(DirectoryRow, () => {
	it("names the directory and counts its files", () => {
		showDirectoryRow({ node: directoryOf(3) });

		expect(directoryRow()).toHaveTextContent(/^src\s*\(3\)$/);
	});

	it("indents one gutter step per level", () => {
		showDirectoryRow({ depth: 3 });

		expect(directoryRow().firstElementChild).toHaveStyle({
			paddingLeft: treeIndent(3),
		});
	});

	it.each([true, false])("states that it is expanded: %s", (expanded) => {
		showDirectoryRow({ expanded });

		expect(screen.getByRole("treeitem", { expanded })).toBeInTheDocument();
	});

	it("marks the row the list's cursor is on and states its level", () => {
		showDirectoryRow({ depth: 1, selected: true });

		expect(screen.getByRole("treeitem", { selected: true })).toHaveAttribute(
			"aria-level",
			"2",
		);
	});

	it("stays out of the Tab order", () => {
		showDirectoryRow();

		expect(directoryRow()).toHaveAttribute("tabindex", "-1");
	});

	it("folds on a click", async () => {
		const asked = showDirectoryRow();

		await fireEvent.click(directoryRow());

		expect(asked).toEqual(["fold"]);
	});

	it("adds up the whitespace changes its files hide while it is folded", () => {
		showDirectoryRow({ node: directoryHiding(1, 2), expanded: false });

		expect(
			screen.getByRole("img", { name: "3 whitespace changes are hidden" }),
		).toBeInTheDocument();
	});

	it("leaves the whitespace changes to its files while it is open", () => {
		showDirectoryRow({ node: directoryHiding(1, 2), expanded: true });

		expect(screen.queryByRole("img")).toBeNull();
	});

	it.each([true, false])(
		"adds up the lines its files gained and lost, expanded: %s",
		(expanded) => {
			showDirectoryRow({
				node: directoryOf(2),
				expanded,
				lineCounts: lineCountsOf([
					{ path: "src/file0.ts", insertions: 10, deletions: 4870 },
					{ path: "src/file1.ts", insertions: 4, deletions: 4 },
				]),
			});

			expect(linesShownIn(directoryRow())).toEqual({
				added: "+14",
				removed: "−4874",
			});
		},
	);

	describe("its action", () => {
		it("runs without folding the directory", async () => {
			const asked = showDirectoryRow();

			await press("Stage directory");

			expect(asked).toEqual(["act"]);
		});

		it("runs once on a double click", async () => {
			const asked = showDirectoryRow();

			await fireEvent.click(directoryAction(), { detail: 1 });
			await fireEvent.click(directoryAction(), { detail: 2 });

			expect(asked).toEqual(["act"]);
		});

		it("opens the row's menu too", async () => {
			const asked = showDirectoryRow();

			const onRow = await fireEvent.contextMenu(directoryRow());
			const onAction = await fireEvent.contextMenu(directoryAction());

			expect(asked).toEqual(["menu", "menu"]);
			expect([onRow, onAction]).toEqual([false, false]);
		});

		it("stays in place and ignores a press while the directory is busy", async () => {
			const asked = showDirectoryRow({ isLoading: true });

			await fireEvent.click(directoryAction(), { detail: 1 });

			expect(asked).toEqual([]);
		});

		it("is not offered on a list that stages nothing", () => {
			showDirectoryRow({ staging: null });

			expect(screen.queryByRole("button")).toBeNull();
		});
	});
});
