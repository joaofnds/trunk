import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { lineOf, numbersBeside } from "../../__tests__/helpers/diff-lines.js";
import { testDiff } from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import {
	ADDED_LINE,
	CHANGED_WORD,
	CONTEXT_LINE,
	DELETED_LINE,
	DIFF_LINE,
	DIFF_ROWS,
	SPLIT_HALF,
	SPLIT_ROW,
} from "../../__tests__/helpers/diff-parts.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { flushPrefs, showDiff } from "../../__tests__/helpers/shown-diff.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const binaryDiff: FileDiff = {
	path: "image.png",
	old_path: null,
	status: "Modified",
	untracked: false,
	is_binary: true,
	old_size: 1200,
	new_size: 3400,
	old_id: null,
	new_id: null,
	hunks: [],
};

const replacedWord: FileDiff = changedFile(
	[
		hunkWith("@@ -1,1 +1,1 @@", [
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
		]),
	],
	"src/main.rs",
);

describe("DiffPanel", () => {
	it("heads a hunk with the lines it covers", async () => {
		await showDiff();

		expect(screen.getByText("@@ -1,3 +1,4 @@")).toBeInTheDocument();
	});

	it("asks for a file while none is open", async () => {
		await showDiff({ file: null, mode: null });

		expect(
			screen.getByText("Select a file or commit to view its diff"),
		).toBeVisible();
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

		expect(container.querySelectorAll(CONTEXT_LINE)).toHaveLength(2);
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

	describe.each([
		["Show full file"],
		["Side-by-side view"],
		["More view options"],
	])("the %s control", (title) => {
		function open(file: FileDiff) {
			return showDiff({
				file: file,
				path: pathKey(file.path),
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
			file: { ...testDiff, status: null },
			kind: "current_file",
			repoPath: "/test/repo",
			path: pathKey("src/main.ts"),
		});

		expect(screen.queryByTestId("status-letter")).toBeNull();
	});

	it("emphasizes the words a replacement changed", async () => {
		const { container } = await showDiff({ file: replacedWord });

		expect(textsOf(container, `${DELETED_LINE} ${CHANGED_WORD}`)).toEqual([
			"world",
		]);
		expect(textsOf(container, `${ADDED_LINE} ${CHANGED_WORD}`)).toEqual([
			"mars",
		]);
	});

	it("emphasizes no word of a line whose words were not compared", async () => {
		const { container } = await showDiff();

		expect(textsOf(container, CHANGED_WORD)).toEqual([]);
	});

	it("colors the code by its syntax, the emphasized words included", async () => {
		const { container } = await showDiff({ file: replacedWord });

		expect(textsOf(container, ".syn-keyword")).toEqual(["hello ", "hello "]);
		expect(textsOf(container, ".syn-string")).toEqual(["world", "mars"]);
	});
});

describe("DiffPanel showing a whole file", () => {
	it("drops the hunk headers once the reader asks for the whole file", async () => {
		await showDiff();

		await fireEvent.click(
			screen.getByRole("button", { name: "Show full file" }),
		);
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
				hunkWith(
					"@@ -1,5000 +1,5000 @@",
					Array.from({ length: 5000 }, (_, index) =>
						unchanged(`line ${index}`, index + 1),
					),
				),
			],
		};

		const { container } = await showDiff({
			contentMode: "full",
			file: longFile,
		});

		expect(container.querySelectorAll(DIFF_LINE).length).toBeLessThan(200);
	});
});

describe("DiffPanel in the split layout", () => {
	function rowsShown() {
		return Array.from(document.querySelectorAll(SPLIT_ROW));
	}

	beforeEach(() => {
		host.preferences.set("diff_layout_mode", "split");
	});

	it("seats the two sides of the diff in one row", async () => {
		await showDiff();

		expect(rowsShown().map((row) => textsOf(row, SPLIT_HALF).length)).toEqual([
			2, 2, 2, 2,
		]);
	});

	it("opens from the toolbar", async () => {
		host.preferences.set("diff_layout_mode", "inline");
		await showDiff();
		expect(rowsShown()).toEqual([]);

		await fireEvent.click(
			screen.getByRole("button", { name: "Side-by-side view" }),
		);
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

	it("colors a short line across the full width", async () => {
		await showDiff();

		expect(lineOf("const x = 2;").closest(DIFF_ROWS)).toHaveClass("min-w-full");
	});
});
