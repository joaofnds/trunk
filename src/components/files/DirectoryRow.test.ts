import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	directoryOf,
	showDirectoryRow,
} from "../../__tests__/helpers/shown-directory-row.js";
import { treeIndent } from "../../lib/chrome-heights.js";
import DirectoryRow from "./DirectoryRow.svelte";

const row = () => screen.getByRole("treeitem");
const action = () => screen.getByRole("button", { name: "Stage directory" });

describe(DirectoryRow, () => {
	it("names the directory and counts its files", () => {
		showDirectoryRow({ node: directoryOf(3) });

		expect(row()).toHaveTextContent(/^src\s*\(3\)$/);
	});

	it("indents one gutter step per level", () => {
		showDirectoryRow({ depth: 3 });

		expect(row().firstElementChild).toHaveStyle({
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

		expect(row()).toHaveAttribute("tabindex", "-1");
	});

	it("folds on a click", async () => {
		const asked = showDirectoryRow();

		await fireEvent.click(row());

		expect(asked).toEqual(["fold"]);
	});

	describe("its action", () => {
		it("runs without folding the directory", async () => {
			const asked = showDirectoryRow({ actionLabel: "+" });

			await press("Stage directory");

			expect(asked).toEqual(["act"]);
		});

		it("runs once on a double click", async () => {
			const asked = showDirectoryRow({ actionLabel: "+" });

			await fireEvent.click(action(), { detail: 1 });
			await fireEvent.click(action(), { detail: 2 });

			expect(asked).toEqual(["act"]);
		});

		it("opens the row's menu too", async () => {
			const asked = showDirectoryRow({ actionLabel: "+" });

			const onRow = await fireEvent.contextMenu(row());
			const onAction = await fireEvent.contextMenu(action());

			expect(asked).toEqual(["menu", "menu"]);
			expect([onRow, onAction]).toEqual([false, false]);
		});

		it.each([
			["a list with no action", { actionLabel: "" }],
			[
				"a list that acts on files only",
				{ actionLabel: "+", onaction: undefined },
			],
		])("is not offered in %s", (_, props) => {
			showDirectoryRow(props);

			expect(screen.queryByRole("button")).toBeNull();
		});
	});
});
