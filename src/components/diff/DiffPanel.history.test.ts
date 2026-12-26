import { fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { hunkWith, unchanged } from "../../__tests__/helpers/changed-file.js";
import { comparePair } from "../../__tests__/helpers/compare-pair.js";
import { diffHistory } from "../../__tests__/helpers/diff-history.js";
import {
	fullFileGutterOf,
	selectLines,
} from "../../__tests__/helpers/diff-lines.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import {
	mergeCommit,
	nonMergeCommit,
	testDiff,
} from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { showCommitDiff } from "../../__tests__/helpers/shown-diff.js";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { ShownFile } from "../../lib/files/shown-file.js";
import type { PressTarget } from "../../lib/history/history-press.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const testFileShownWhole: FileDiff = {
	...testDiff,
	hunks: [
		hunkWith(
			"@@ -1,4 +1,4 @@",
			[
				"import { foo } from 'bar';",
				"const x = 1;",
				"const x = 2;",
				"export { x };",
			].map((content, index) => unchanged(content, index + 1)),
		),
	],
};

describe("DiffPanel line history of selected lines", () => {
	const COMMIT = { type: "commit", oid: nonMergeCommit.oid } as const;

	let asked: PressTarget[] = [];

	beforeEach(() => {
		asked = [];
	});

	async function renderCommit(overrides: Record<string, unknown> = {}) {
		const shown = await showCommitDiff({
			onlinehistory: (target: PressTarget) => asked.push(target),
			...overrides,
		});
		return shown;
	}

	function lineHistory(): HTMLElement | null {
		return screen.queryByRole("button", { name: "Line history" });
	}

	function linesOf(
		side: ShownFile["side"],
		first: number,
		last: number,
	): PressTarget {
		return {
			kind: "lines",
			shown: {
				side,
				path: pathKey("src/main.ts"),
				lines: { first, last },
				shownId: null,
				ignoreWhitespace: false,
			},
		};
	}

	it("presses the selected lines as the commit shown holds them", async () => {
		await renderCommit();
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf(COMMIT, 2, 3)]);
	});

	it("presses them with the id of the version the diff drew", async () => {
		await renderCommit({ file: { ...testDiff, new_id: anObjectId("b10b") } });
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([
			{
				kind: "lines",
				shown: {
					side: COMMIT,
					path: "src/main.ts",
					lines: { first: 2, last: 3 },
					shownId: "b10b",
					ignoreWhitespace: false,
				},
			},
		]);
	});

	it("presses them ignoring whitespace where the diff ignores it", async () => {
		await renderCommit({
			diffPreferences: preferencesWith({ ignoreWhitespace: true }),
		});
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([
			{
				kind: "lines",
				shown: {
					side: COMMIT,
					path: "src/main.ts",
					lines: { first: 2, last: 3 },
					shownId: null,
					ignoreWhitespace: true,
				},
			},
		]);
	});

	it("offers it beside the comment on the selection's last line", async () => {
		await renderCommit();

		await selectLines("const x = 2;", "const y = 3;");

		const last = screen.getByText("const y = 3;").closest("[data-line-index]");
		expect(last).toContainElement(lineHistory());
		expect(last).toContainElement(
			screen.getByRole("button", { name: "Comment on 2 lines" }),
		);
	});

	it("offers it alone where the diff takes no comments", async () => {
		await renderCommit({ review: { takesComments: false } });

		await selectLines("const x = 2;", "const y = 3;");

		expect(lineHistory()).toBeInTheDocument();
		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	describe("of unchanged lines", () => {
		it("presses them while the diff takes no comments", async () => {
			await renderCommit({ review: { takesComments: false } });
			await selectLines("export { x };", "export { x };");

			await fireEvent.click(lineHistory() as HTMLElement);

			expect(asked).toEqual([linesOf(COMMIT, 4, 4)]);
		});

		it("presses a merge's as the merge holds them", async () => {
			await renderCommit({ commitDetail: mergeCommit });
			await selectLines("export { x };", "export { x };");

			await fireEvent.click(lineHistory() as HTMLElement);

			expect(asked).toEqual([
				linesOf({ type: "commit", oid: mergeCommit.oid }, 4, 4),
			]);
		});
	});

	it("presses the lines a stash holds as the stash holds them", async () => {
		const stash: CommitDetail = {
			...nonMergeCommit,
			oid: "57a5000000000000000000000000000000000000",
			parent_oids: [
				...nonMergeCommit.parent_oids,
				"1de5000000000000000000000000000000000000",
			],
			is_stash: true,
		};
		await renderCommit({ commitDetail: stash });
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf({ type: "commit", oid: stash.oid }, 2, 3)]);
	});

	it("offers none where nothing lists the history", async () => {
		await renderCommit({ onlinehistory: undefined });

		await selectLines("const x = 2;", "const y = 3;");

		expect(lineHistory()).toBeNull();
	});

	it("draws no action on lines that take neither a comment nor a history", async () => {
		await renderCommit({
			review: { takesComments: false },
			onlinehistory: undefined,
		});

		await selectLines("const x = 2;", "const y = 3;");

		const last = screen
			.getByText("const y = 3;")
			.closest("[data-line-index]") as HTMLElement;
		expect(within(last).queryByRole("group")).toBeNull();
	});

	it("opens no comment when C is pressed on lines that take none", async () => {
		await renderCommit({ review: { takesComments: false } });
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.keyDown(window, { key: "c" });
		await tick();

		expect(screen.queryByRole("textbox")).toBeNull();
	});

	it("presses lines no commit holds yet as the working tree holds them", async () => {
		await renderCommit({ diffKind: "unstaged", commitDetail: null });
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf({ type: "workingTree" }, 2, 3)]);
	});

	it("presses staged lines as the index holds them", async () => {
		await renderCommit({ diffKind: "staged", commitDetail: null });
		await selectLines("export { x };", "export { x };");

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf({ type: "index" }, 4, 4)]);
	});

	it("presses the lines selected in the whole file", async () => {
		await renderCommit({ selectedPath: "src/main.ts", contentMode: "full" });
		await fireEvent.click(fullFileGutterOf("const x = 2;"));
		await fireEvent.click(fullFileGutterOf("const y = 3;"), { shiftKey: true });

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf(COMMIT, 2, 3)]);
	});

	it("offers it alone on lines selected in a whole file that takes no comments", async () => {
		await renderCommit({
			selectedPath: "src/main.ts",
			contentMode: "full",
			review: { takesComments: false },
		});

		await fireEvent.click(fullFileGutterOf("const x = 2;"));

		expect(lineHistory()).toBeInTheDocument();
		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("opens no comment when C is pressed on whole-file lines that take none", async () => {
		await renderCommit({
			selectedPath: "src/main.ts",
			contentMode: "full",
			review: { takesComments: false },
		});
		await fireEvent.click(fullFileGutterOf("const x = 2;"));

		await fireEvent.keyDown(window, { key: "c" });
		await tick();

		expect(screen.queryByRole("textbox")).toBeNull();
	});

	it("offers the comment beside the history of whole-file lines no commit holds yet", async () => {
		await renderCommit({
			selectedPath: "src/main.ts",
			contentMode: "full",
			diffKind: "unstaged",
			commitDetail: null,
		});
		await fireEvent.click(fullFileGutterOf("const x = 2;"));

		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf({ type: "workingTree" }, 2, 2)]);
		expect(
			screen.getByRole("button", { name: "Comment on 1 line" }),
		).toBeInTheDocument();
	});

	it("presses a line of a file shown whole as the working tree holds it", async () => {
		await renderCommit({
			diffKind: "current_file",
			commitDetail: null,
			file: testFileShownWhole,
			selectedPath: "src/main.ts",
		});

		await fireEvent.click(fullFileGutterOf("export { x };"));
		await fireEvent.click(lineHistory() as HTMLElement);

		expect(asked).toEqual([linesOf({ type: "workingTree" }, 4, 4)]);
	});

	describe("in the split layout", () => {
		beforeEach(() => {
			host.preferences.set("diff_layout_mode", "split");
		});

		it("presses the lines removed on the old side as the parent holds them", async () => {
			await renderCommit();
			const removed = screen
				.getByText("const x = 1;")
				.closest("[data-line-index]") as HTMLElement;
			await fireEvent.mouseDown(
				removed.querySelector("[data-gutter-grip]") as HTMLElement,
			);
			await fireEvent.mouseUp(window);

			await fireEvent.click(lineHistory() as HTMLElement);

			expect(asked).toEqual([
				linesOf({ type: "commit", oid: nonMergeCommit.parent_oids[0] }, 2, 2),
			]);
		});
	});
});

describe("DiffPanel file history from the toolbar", () => {
	const COMMIT = { type: "commit", oid: nonMergeCommit.oid } as const;

	function renderCommit(overrides: Record<string, unknown> = {}) {
		return showCommitDiff({
			selectedPath: pathKey("src/main.ts"),
			...overrides,
		});
	}

	function fileHistory(): HTMLElement {
		return screen.getByRole("button", { name: "File history" });
	}

	it("presses the selected file as the version after the change holds it", async () => {
		const pressed: ShownFile[] = [];
		await renderCommit({
			history: diffHistory({ toggle: (shown) => pressed.push(shown) }),
		});

		await fireEvent.click(fileHistory());

		expect(pressed).toEqual([{ side: COMMIT, path: "src/main.ts" }]);
	});

	it("presses a file the commit deleted on the commit itself", async () => {
		const pressed: ShownFile[] = [];
		await renderCommit({
			file: { ...testDiff, status: "Deleted" },
			history: diffHistory({ toggle: (shown) => pressed.push(shown) }),
		});

		await fireEvent.click(fileHistory());

		expect(pressed).toEqual([
			{
				side: { type: "commit", oid: nonMergeCommit.oid },
				path: "src/main.ts",
			},
		]);
	});

	it("presses a file a comparison's target lacks on the base that holds it", async () => {
		const pressed: ShownFile[] = [];
		await renderCommit({
			file: { ...testDiff, status: "Deleted" },
			comparison: comparePair({
				baseOid: "ba5e",
				targetOid: nonMergeCommit.oid,
			}),
			history: diffHistory({ toggle: (shown) => pressed.push(shown) }),
		});

		await fireEvent.click(fileHistory());

		expect(pressed).toEqual([
			{ side: { type: "commit", oid: "ba5e" }, path: "src/main.ts" },
		]);
	});

	it("shows the history open while it is the one the file was pressed for", async () => {
		await renderCommit({
			history: diffHistory({
				shows: (shown) =>
					shown.side.type === "commit" && shown.side.oid === COMMIT.oid,
			}),
		});

		expect(fileHistory()).toHaveAttribute("aria-pressed", "true");
	});

	it.each([
		["the diff loads", { file: null, load: loadWith({ loading: true }) }],
		["the commit the diff shows is unknown", { commitDetail: null }],
	])("keeps its place, greyed, while %s", async (_, unknown) => {
		await renderCommit({ ...unknown, history: diffHistory() });

		expect(fileHistory()).toBeDisabled();
	});

	it("shows it closed while another history is open", async () => {
		await renderCommit({
			history: diffHistory({
				shows: (shown) => shown.side.type === "workingTree",
			}),
		});

		expect(fileHistory()).toHaveAttribute("aria-pressed", "false");
	});
});
