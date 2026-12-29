import { fireEvent, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";

import { makeFile } from "../../__tests__/helpers/factories.js";
import { linesShownIn } from "../../__tests__/helpers/file-counts.js";
import {
	fileAction,
	fileOption,
	labelText,
	markedUnder,
	marksUnder,
	renamed,
	showFileRow,
} from "../../__tests__/helpers/files/shown-file-row.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { treeIndent } from "../../lib/chrome-heights.js";
import FileRow from "./FileRow.svelte";

describe(FileRow, () => {
	it.each(["option", "treeitem"] as const)(
		"is the %s its list makes it",
		(role) => {
			showFileRow({ role });

			expect(screen.getByRole(role)).toHaveTextContent("README.md");
		},
	);

	it("carries its path for the list to find it by", () => {
		showFileRow({ file: makeFile("src/a.ts") });

		expect(fileOption()).toHaveAttribute("data-path", "src/a.ts");
	});

	it("marks the row the list's cursor is on", () => {
		showFileRow({ selected: true });

		expect(screen.getByRole("option", { selected: true })).toBeInTheDocument();
	});

	it("stays out of the Tab order", () => {
		showFileRow();

		expect(fileOption()).toHaveAttribute("tabindex", "-1");
	});

	it("says a file is busy", () => {
		showFileRow({ isLoading: true });

		expect(fileOption()).toHaveAttribute("aria-busy", "true");
	});

	it("dims its status letter with its text while it is busy", () => {
		showFileRow({ isLoading: true });

		const letter = within(fileOption()).getByTestId("status-letter");
		expect(letter).toHaveTextContent("M");
		expect(letter).toHaveClass("animate-dim-late");
	});

	it("says how many whitespace changes its diff hides", () => {
		showFileRow({
			file: { ...makeFile("a.ts"), hidden_whitespace_changes: 2 },
		});

		expect(
			within(fileOption()).getByRole("img", {
				name: "2 whitespace changes are hidden",
			}),
		).toHaveAttribute("data-tooltip", "2 whitespace changes are hidden");
	});

	it("draws no mark where its diff hides nothing", () => {
		showFileRow();

		expect(within(fileOption()).queryByRole("img")).toBeNull();
	});

	it("counts the lines its file gained and lost", () => {
		showFileRow({ lines: { insertions: 14, deletions: 3 } });

		expect(linesShownIn(fileOption())).toEqual({ added: "+14", removed: "−3" });
	});

	it.each([
		["added", { insertions: 5, deletions: 0 }, { added: "+5" }],
		["removed", { insertions: 0, deletions: 5 }, { removed: "−5" }],
		["changed", { insertions: 0, deletions: 0 }, {}],
	])("shows no zero where lines were only %s", (_, lines, shown) => {
		showFileRow({ lines });

		expect(linesShownIn(fileOption())).toEqual(shown);
	});

	it("states no level in a flat list", () => {
		showFileRow();

		expect(fileOption()).not.toHaveAttribute("aria-level");
	});

	describe("in a tree", () => {
		it("states its level", () => {
			showFileRow({ role: "treeitem", depth: 2 });

			expect(screen.getByRole("treeitem")).toHaveAttribute("aria-level", "3");
		});

		it("indents one gutter step per level", () => {
			showFileRow({ role: "treeitem", depth: 3 });

			const label = screen.getByRole("treeitem").firstElementChild;
			expect((label as HTMLElement).style.paddingLeft).toBe(treeIndent(3));
		});

		it("is described by its whole path", () => {
			showFileRow({ role: "treeitem", file: makeFile("src/a.ts") });

			expect(screen.getByRole("treeitem")).toHaveAccessibleDescription(
				"src/a.ts",
			);
		});
	});

	describe("its label", () => {
		const moved = renamed("drafts/index.ts", "published/index.ts");

		it.each([
			["option", "code/a.ts", "a.ts code"],
			["treeitem", "code/a.ts", "a.ts"],
			["option", "tools/vendor/", "vendor/ tools"],
			["treeitem", "tools/vendor/", "vendor/"],
		] as const)("in the %s of %s is %j", (role, path, label) => {
			showFileRow({ role, file: makeFile(path) });

			expect(labelText(path)).toBe(label);
		});

		it.each([
			[
				"both names and their shared directory once",
				"option",
				renamed("code/util.ts", "code/math-util.ts"),
				"util.ts → math-util.ts code",
			],
			[
				"both directories when the file moved too",
				"option",
				renamed("src/util.ts", "lib/math-util.ts"),
				"util.ts → math-util.ts src/ → lib/",
			],
			[
				"both names alone beneath their shared folder",
				"treeitem",
				renamed("src/util.ts", "src/math-util.ts"),
				"util.ts → math-util.ts",
			],
			[
				"the folder a file moved from in the tree it moved to",
				"treeitem",
				moved,
				"index.ts from drafts/",
			],
		] as const)("of a rename shows %s", (_, role, file, label) => {
			showFileRow({ role, file });

			expect(labelText(`${file.old_path} → ${file.path}`)).toBe(label);
		});

		// The backend sends old_path as JSON null, not an absent key, so a row that
		// only checks for undefined renders an arrow with nothing before it.
		it("shows no arrow for a file that was not renamed", () => {
			showFileRow({ file: { ...makeFile("src/added.ts"), old_path: null } });

			expect(fileOption()).not.toHaveTextContent("→");
		});

		it.each([
			["src/a.ts", "option", makeFile("src/a.ts"), "src/a.ts"],
			[
				"drafts/index.ts → published/index.ts",
				"option",
				moved,
				"drafts/index.ts → published/index.ts",
			],
			["src/a.ts", "treeitem", makeFile("src/a.ts"), "a.ts"],
			[
				"drafts/index.ts → published/index.ts",
				"treeitem",
				moved,
				"index.ts from drafts/",
			],
		] as const)(
			"of %s in the %s is whole only in a flat list with Full Path chosen",
			(title, role, file, label) => {
				showFileRow({ role, file }, "full-path");

				expect(labelText(title)).toBe(label);
			},
		);
	});

	describe("the parts of its label that match a filter", () => {
		const NATIVE = "scripts/drive/native.ts";
		const NATIVE_MATCH = [8, 9, 10, 14, 15, 17];

		it.each([
			["option", "filename-first", ["na", "i", "dri"]],
			["treeitem", "filename-first", ["na", "i"]],
			["option", "full-path", ["dri", "na", "i"]],
		] as const)("are marked in the %s of a %s list", (role, labels, marked) => {
			const file = {
				...makeFile(NATIVE),
				match: { path: NATIVE_MATCH, oldPath: [] },
			};

			showFileRow({ role, file }, labels);

			expect(markedUnder(NATIVE)).toEqual(marked);
		});

		it.each([
			[
				"treeitem",
				renamed("retired/tool.ts", "new/tool.ts"),
				[0, 1, 2, 8, 9],
				["to", "ret"],
			],
			[
				"option",
				renamed("src/entry.ts", "src/main.ts"),
				[0, 1, 2, 4, 5],
				["en", "src"],
			],
		] as const)(
			"are marked in the old path of the %s of a rename",
			(role, file, oldPath, marked) => {
				showFileRow({ role, file: { ...file, match: { path: [], oldPath } } });

				expect(markedUnder(`${file.old_path} → ${file.path}`)).toEqual(marked);
			},
		);

		it("are drawn heavier and in the accent, with no fill and no underline", () => {
			const file = {
				...makeFile("a.ts"),
				match: { path: [0], oldPath: [] },
			};

			showFileRow({ file });

			const [mark] = marksUnder("a.ts");
			expect(mark).toHaveClass(
				"font-semibold",
				"text-accent-strong",
				"bg-transparent",
			);
			expect(mark).not.toHaveClass("underline");
		});

		it("leave the row's name whole", () => {
			const file = {
				...makeFile(NATIVE),
				match: { path: NATIVE_MATCH, oldPath: [] },
			};

			showFileRow({ file }, "full-path");

			expect(fileOption()).toHaveAccessibleName(/scripts\/drive\/native\.ts/);
		});

		it("leave the name around them at its own weight", () => {
			const file = { ...makeFile("a.ts"), match: { path: [0], oldPath: [] } };

			showFileRow({ file });

			expect(screen.getByTestId("path-leaf")).not.toHaveClass("font-semibold");
		});

		it.each([
			["native copy.ts", [5, 6, 7], ["e", " ", "c"]],
			["a \u0301b", [0, 1, 2], ["a", " \u0301"]],
		] as const)("fill the space matched in %j", (path, matched, marked) => {
			showFileRow({
				file: { ...makeFile(path), match: { path: matched, oldPath: [] } },
			});

			expect(markedUnder(path)).toEqual(marked);
			expect(marksUnder(path)[1]).toHaveClass("bg-current/45");
		});
	});

	describe("its action", () => {
		it("runs without opening the file", async () => {
			const asked = showFileRow();

			await press("Stage file");

			expect(asked).toEqual(["act"]);
		});

		it("runs once on a double click", async () => {
			const asked = showFileRow();

			await fireEvent.click(fileAction(), { detail: 1 });
			await fireEvent.click(fileAction(), { detail: 2 });

			expect(asked).toEqual(["act"]);
		});

		it("opens the row's menu too", async () => {
			const asked = showFileRow();

			const onRow = await fireEvent.contextMenu(fileOption());
			const onAction = await fireEvent.contextMenu(fileAction());

			expect(asked).toEqual(["menu", "menu"]);
			expect([onRow, onAction]).toEqual([false, false]);
		});

		it("stays in place and ignores a press while the file is busy", async () => {
			const asked = showFileRow({ isLoading: true });

			await fireEvent.click(fileAction(), { detail: 1 });

			expect(asked).toEqual([]);
		});

		it("is not offered on a list that stages nothing", () => {
			showFileRow({ staging: null });

			expect(screen.queryByRole("button")).toBeNull();
		});
	});
});
