import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import DiffPanel from "../../__tests__/helpers/controlled-diff-panel.svelte";
import { lineOf, numbersBeside } from "../../__tests__/helpers/diff-lines.js";
import { testDiff } from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	diffProps,
	flushPrefs,
	preferencesWith,
	showDiff,
} from "../../__tests__/helpers/shown-diff.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const binaryDiff: FileDiff = {
	path: "image.png",
	old_path: null,
	status: "Modified",
	is_binary: true,
	old_size: 1200,
	new_size: 3400,
	old_id: null,
	new_id: null,
	hunks: [],
};

const replacedWord: FileDiff = {
	path: "src/main.rs",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -1,1 +1,1 @@",
			old_start: 1,
			old_lines: 1,
			new_start: 1,
			new_lines: 1,
			lines: [
				{
					origin: "Delete",
					content: "hello world",
					old_lineno: 1,
					new_lineno: null,
					spans: [
						{
							start: 0,
							end: 6,
							syntax_class: "syn-keyword",
							emphasized: false,
						},
						{ start: 6, end: 11, syntax_class: "syn-string", emphasized: true },
					],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "hello mars",
					old_lineno: null,
					new_lineno: 1,
					spans: [
						{
							start: 0,
							end: 6,
							syntax_class: "syn-keyword",
							emphasized: false,
						},
						{ start: 6, end: 10, syntax_class: "syn-string", emphasized: true },
					],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

describe("DiffPanel", () => {
	it("heads a hunk with the lines it covers", async () => {
		await showDiff();

		expect(screen.getByText("@@ -1,3 +1,4 @@")).toBeInTheDocument();
	});

	it.each([
		{ kind: "an added", text: "const x = 2;", mark: ".lucide-plus" },
		{ kind: "a removed", text: "const x = 1;", mark: ".lucide-minus" },
	])("marks $kind line", async ({ text, mark }) => {
		await showDiff();

		expect(lineOf(text).querySelector(mark)).toBeInTheDocument();
	});

	it("shows the unchanged lines around a change", async () => {
		const { container } = await showDiff();

		expect(container.querySelectorAll(".diff-line-context")).toHaveLength(2);
		expect(screen.getByText("import { foo } from 'bar';")).toBeInTheDocument();
		expect(screen.getByText("export { x };")).toBeInTheDocument();
	});

	it.each([
		{ kind: "an unchanged", text: "export { x };", numbers: ["3", "4"] },
		{ kind: "an added", text: "const x = 2;", numbers: ["", "2"] },
		{ kind: "a removed", text: "const x = 1;", numbers: ["2", ""] },
	])(
		"numbers $kind line on each side that has it",
		async ({ text, numbers }) => {
			await showDiff();

			expect(numbersBeside(lineOf(text))).toEqual(numbers);
		},
	);

	it.each([
		["inline", "filename-first", "before.ts → main.ts src", "guide.md docs"],
		["split", "filename-first", "before.ts → main.ts src", "guide.md docs"],
		["inline", "full-path", "src/before.ts → src/main.ts", "docs/guide.md"],
		["split", "full-path", "src/before.ts → src/main.ts", "docs/guide.md"],
	] as const)(
		"shows %s multi-file diff headings in %s style",
		async (layoutMode, style, renamed, unmoved) => {
			render(DiffPanel, {
				context: new Map([[FILE_LABEL_STYLE, { current: style }]]),
				props: diffProps({
					diffPreferences: preferencesWith({ layoutMode }),
					fileDiffs: [
						{ ...testDiff, status: "Renamed", old_path: "src/before.ts" },
						{ ...testDiff, path: "docs/guide.md", hunks: [] },
					],
					selectedPath: null,
				}),
			});
			await flushPrefs();

			expect(
				screen.getByRole("button", { name: "src/before.ts → src/main.ts" }),
			).toHaveTextContent(renamed);
			expect(
				screen.getByRole("button", { name: "docs/guide.md" }),
			).toHaveTextContent(unmoved);
		},
	);

	it.each(["inline", "split"] as const)(
		"folds a file's rows away when its header is clicked in the %s layout",
		async (layoutMode) => {
			await showDiff({
				diffPreferences: preferencesWith({ layoutMode }),
				selectedPath: null,
			});
			const header = screen.getByRole("button", {
				name: "src/main.ts",
				expanded: true,
			});

			await fireEvent.click(header);

			expect(header).toHaveAttribute("aria-expanded", "false");
			expect(screen.queryByText("const y = 3;")).toBeNull();
		},
	);

	it("shows a binary file's size on each side", async () => {
		await showDiff({
			fileDiffs: [binaryDiff],
			selectedPath: null,
		});

		expect(
			screen.getByText("Binary file, 1.2 KB → 3.4 KB"),
		).toBeInTheDocument();
	});

	describe.each([
		["Show full file"],
		["Side-by-side view"],
		["More view options"],
	])("the %s control", (title) => {
		function open(file: FileDiff) {
			return showDiff({
				fileDiffs: [file],
				selectedPath: pathKey(file.path),
			});
		}

		it("is not offered for a binary file, which has no lines to view", async () => {
			await open(binaryDiff);

			expect(screen.queryByRole("button", { name: title })).toBeNull();
		});

		it("is offered for a text file", async () => {
			await open(testDiff);

			expect(screen.getByRole("button", { name: title })).toBeInTheDocument();
		});
	});

	it("closes from its close button", async () => {
		let closes = 0;
		await showDiff({ onclose: () => (closes += 1) });

		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));

		expect(closes).toBe(1);
	});

	it("names no change for a file opened whole, which shows no change", async () => {
		await showDiff({
			fileDiffs: [{ ...testDiff, status: "Unknown" }],
			diffKind: "current_file",
			repoPath: "/test/repo",
			selectedPath: pathKey("src/main.ts"),
		});

		expect(screen.queryByTestId("diff-status-badge")).toBeNull();
	});

	it("emphasizes the words a replacement changed", async () => {
		const { container } = await showDiff({ fileDiffs: [replacedWord] });

		expect(textsOf(container, ".word-delete")).toEqual(["world"]);
		expect(textsOf(container, ".word-add")).toEqual(["mars"]);
	});

	it("emphasizes no word of a line whose words were not compared", async () => {
		const { container } = await showDiff();

		expect(textsOf(container, ".word-add, .word-delete")).toEqual([]);
	});

	it("colors the code by its syntax, the emphasized words included", async () => {
		const { container } = await showDiff({ fileDiffs: [replacedWord] });

		expect(textsOf(container, ".syn-keyword")).toEqual(["hello ", "hello "]);
		expect(textsOf(container, ".syn-string")).toEqual(["world", "mars"]);
	});
});

describe("DiffPanel showing a whole file", () => {
	it("drops the hunk headers once the reader asks for the whole file", async () => {
		await showDiff();

		await fireEvent.click(screen.getByTitle("Show full file"));
		await flushPrefs();

		expect(screen.queryByText("@@ -1,3 +1,4 @@")).toBeNull();
		expect(screen.getByText("const x = 2;")).toBeInTheDocument();
	});

	it("numbers a line on each side that has it", async () => {
		await showDiff({ contentMode: "full" });

		expect(numbersBeside(lineOf("export { x };"))).toEqual(["3", "4"]);
	});

	it("mounts only the rows near the viewport of a long file", async () => {
		const longFile: FileDiff = {
			...testDiff,
			hunks: [
				{
					header: "@@ -1,5000 +1,5000 @@",
					old_start: 1,
					old_lines: 5000,
					new_start: 1,
					new_lines: 5000,
					lines: Array.from({ length: 5000 }, (_, index) => ({
						origin: "Context" as const,
						content: `line ${index}`,
						old_lineno: index + 1,
						new_lineno: index + 1,
						spans: [],
						pairing: { kind: "unknown" as const },
					})),
				},
			],
		};

		const { container } = await showDiff({
			contentMode: "full",
			fileDiffs: [longFile],
		});

		expect(container.querySelectorAll(".diff-line").length).toBeLessThan(200);
	});
});

describe("DiffPanel in the split layout", () => {
	function rowsShown() {
		return [...document.querySelectorAll(".split-row")];
	}

	beforeEach(() => {
		host.preferences.set("diff_layout_mode", "split");
	});

	it("seats the two sides of the diff in one row", async () => {
		await showDiff();

		expect(
			rowsShown().map((row) => textsOf(row, ".split-cell").length),
		).toEqual([2, 2, 2, 2]);
	});

	it("opens from the toolbar", async () => {
		host.preferences.set("diff_layout_mode", "inline");
		await showDiff();
		expect(rowsShown()).toEqual([]);

		await fireEvent.click(screen.getByTitle("Side-by-side view"));
		await flushPrefs();

		expect(rowsShown()).not.toEqual([]);
	});

	it("numbers each side with its own line", async () => {
		await showDiff();

		expect(rowsShown().map(numbersBeside)).toEqual([
			["1", "1"],
			["2", "2"],
			["3"],
			["3", "4"],
		]);
	});

	it("marks the line each side changed", async () => {
		await showDiff();

		expect(lineOf("const x = 1;").querySelector(".lucide-minus")).toBeTruthy();
		expect(lineOf("const x = 2;").querySelector(".lucide-plus")).toBeTruthy();
	});
});

describe("DiffPanel scrolling sideways", () => {
	it("keeps the hunk's actions in view", async () => {
		await showDiff();

		const toolbar = screen.getByText("@@ -1,3 +1,4 @@").parentElement;

		expect(toolbar).toHaveStyle("position: sticky; left: 0");
	});

	it("measures the hunk's actions against the panel rather than the longest line", async () => {
		await showDiff();

		expect(lineOf("const x = 2;").closest(".\\@container")).not.toBeNull();
	});

	it("stops at the ends of a line without moving the panel around it", async () => {
		await showDiff();

		expect(lineOf("const x = 2;").closest(".\\@container")).toHaveClass(
			"overscroll-x-none",
		);
	});

	it("keeps a file's header in view", async () => {
		await showDiff({ selectedPath: null });

		const header = screen
			.getByRole("button", { name: "src/main.ts" })
			.closest(".pan-pinned");

		expect(header).toHaveStyle("position: sticky; left: 0");
	});

	it("colors a short line across the full width", async () => {
		await showDiff();

		expect(lineOf("const x = 2;").closest(".exact-virtual-rows")).toHaveClass(
			"min-w-full",
		);
	});
});
