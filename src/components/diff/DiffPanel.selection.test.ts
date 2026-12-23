import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	gutterOf,
	pressLine,
	rowOf,
	selectionComment,
	selectLines,
} from "../../__tests__/helpers/diff-lines.js";
import {
	mergeCommit,
	testDiff,
} from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	flushPrefs,
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/shown-diff.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import PullDropdown from "../toolbar/PullDropdown.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const hunksOfDifferentLengths: FileDiff = {
	path: "src/main.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -1,0 +1,2 @@",
			old_start: 1,
			old_lines: 0,
			new_start: 1,
			new_lines: 2,
			lines: [
				{
					origin: "Add",
					content: "first hunk, pressed",
					old_lineno: null,
					new_lineno: 1,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "first hunk, below it",
					old_lineno: null,
					new_lineno: 2,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
		{
			header: "@@ -20,1 +22,2 @@",
			old_start: 20,
			old_lines: 1,
			new_start: 22,
			new_lines: 2,
			lines: [
				{
					origin: "Context",
					content: "second hunk, unchanged",
					old_lineno: 20,
					new_lineno: 22,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "second hunk, added",
					old_lineno: null,
					new_lineno: 23,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

describe("DiffPanel line selection", () => {
	async function renderCommitInSplitLayout() {
		host.preferences.set("diff_layout_mode", "split");
		await showCommitDiff();
	}

	/** How many lines the hunk's comment action says it covers, none while it
	 *  covers the whole hunk. */
	function selectedCount(): number {
		const action = screen.queryByRole("button", { name: /^Comment Lines \(/ });

		return Number(action?.getAttribute("aria-label")?.match(/\d+/)?.[0] ?? 0);
	}

	it("paints the whole range when dragging across lines", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		expect(selectedCount()).toBe(2);
	});

	it("paints the whole range when dragging across split rows", async () => {
		await renderCommitInSplitLayout();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		expect(selectedCount()).toBe(2);
	});

	it("keeps a split drag on the side it started from", async () => {
		await renderCommitInSplitLayout();

		await fireEvent.mouseDown(gutterOf("const x = 1;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("keeps a drag inside the hunk it started in", async () => {
		await showCommitDiff({
			fileDiffs: [hunksOfDifferentLengths],
		});

		await fireEvent.mouseDown(gutterOf("first hunk, pressed"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("second hunk, added"), {
			buttons: 1,
		});
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("selects a line from the keyboard", async () => {
		await showCommitDiff();

		await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("extends the selection from the keyboard with Shift held", async () => {
		await showCommitDiff();

		await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });
		await fireEvent.keyDown(gutterOf("const y = 3;"), {
			key: " ",
			shiftKey: true,
		});
		await tick();

		expect(selectedCount()).toBe(2);
	});

	it("selects a split row from the keyboard", async () => {
		await renderCommitInSplitLayout();

		await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("does not extend the selection on a hover with no button held", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 0 });
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("keeps the drag alive across a hover that reports no held button", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 0 });
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		expect(selectedCount()).toBe(2);
	});

	it("stops painting once the button is released", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseUp(window);
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		expect(selectedCount()).toBe(1);
	});

	it("ends the hunk drag when Escape clears its selection before release", async () => {
		await showCommitDiff();
		const first = screen.getByText("const x = 2;");
		const next = screen.getByText("const y = 3;");

		await fireEvent.mouseDown(gutterOf("const x = 2;"), { buttons: 1 });
		await fireEvent.mouseOver(next, { buttons: 1 });
		expect(next.closest("[data-line-index]")).toHaveClass("in-selection");
		await fireEvent.keyDown(document.body, { key: "Escape" });
		expect(next.closest("[data-line-index]")).not.toHaveClass("in-selection");
		await fireEvent.mouseOver(first, { buttons: 1 });
		await fireEvent.mouseUp(window);

		expect(selectedCount()).toBe(0);
	});

	it("deselects the range when the drag starts on an already-selected line", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();
		expect(selectedCount()).toBe(2);

		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();
		expect(selectedCount()).toBe(0);
	});

	it("paints a range whose anchor row was unmounted while scrolling", async () => {
		const lines = Array.from({ length: 3000 }, (_, index) => ({
			origin: "Add" as const,
			content: `line ${index}`,
			old_lineno: null,
			new_lineno: index + 1,
			spans: [],
			pairing: { kind: "unknown" as const },
		}));
		const long: FileDiff = {
			path: "src/long.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,3000 +1,3000 @@",
					old_start: 1,
					old_lines: 3000,
					new_start: 1,
					new_lines: 3000,
					lines,
				},
			],
		};
		const { container } = await showCommitDiff({
			fileDiffs: [long],
		});

		await fireEvent.mouseDown(gutterOf("line 10"));
		await tick();

		const viewport = container.querySelector(
			".exact-virtual-viewport",
		) as HTMLElement;
		viewport.scrollTop = 2500 * 18;
		viewport.dispatchEvent(new Event("scroll"));
		await tick();
		expect(screen.queryAllByText("line 10").length).toBe(0);

		await fireEvent.mouseOver(screen.getByText("line 2500"), { buttons: 1 });
		await tick();

		viewport.scrollTop = 0;
		viewport.dispatchEvent(new Event("scroll"));
		await tick();

		expect(selectedCount()).toBe(2491);
	});

	it("does not arm a selection when the press lands on code content", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(screen.getByText("const x = 2;"));
		await tick();

		expect(selectedCount()).toBe(0);
	});

	it("keeps the gutter unselectable and the code content selectable", async () => {
		await showCommitDiff();

		expect(gutterOf("const x = 2;")).toHaveClass("select-none");
		expect(screen.getByText("const x = 2;")).toHaveClass("select-text");
	});

	it("drops the selection when the diff it was made on reloads with a shorter hunk", async () => {
		const view = await showDiff({ diffKind: "unstaged", repoPath: "/repo" });
		await pressLine("const y = 3;");
		expect(
			screen.getByRole("button", { name: /^Stage Lines/ }),
		).toBeInTheDocument();
		const shorter: FileDiff = {
			...testDiff,
			hunks: [
				{ ...testDiff.hunks[0], lines: testDiff.hunks[0].lines.slice(1, 3) },
			],
		};

		await view.rerender({ fileDiffs: [shorter] });
		await flushPrefs();

		expect(screen.getByText("const x = 2;")).toBeInTheDocument();
		expect(screen.queryByRole("button", { name: /^Stage Lines/ })).toBeNull();
	});

	it("puts the selection's action on its last line", async () => {
		await showCommitDiff();

		await selectLines("const x = 2;", "const y = 3;");

		expect(rowOf("const y = 3;")).toContainElement(selectionComment());
	});

	it("clears the selection on Escape and says the key is handled", async () => {
		await showCommitDiff();
		await selectLines("const x = 2;", "const y = 3;");

		const handled = !(await fireEvent.keyDown(document.body, {
			key: "Escape",
		}));

		expect(handled).toBe(true);
		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("leaves the selection alone on an Escape that closes a menu opened after it", async () => {
		await showCommitDiff();
		await selectLines("const x = 2;", "const y = 3;");
		render(PullDropdown, {
			props: {
				repoPath: "/repo",
				disabled: false,
				remoteState: createRemoteState(),
				onpull: () => {},
			},
		});
		await fireEvent.click(screen.getByRole("button", { name: "Pull options" }));

		await fireEvent.keyDown(document.body, { key: "Escape" });

		expect(screen.queryByRole("menu")).toBeNull();
		expect(selectionComment()).toBeTruthy();
	});

	it("leaves the selection alone on Escape while its tab is hidden", async () => {
		await showCommitDiff({ keysActive: false });
		await selectLines("const x = 2;", "const y = 3;");

		const handled = !(await fireEvent.keyDown(document.body, {
			key: "Escape",
		}));

		expect(handled).toBe(false);
		expect(selectionComment()).toBeTruthy();
	});

	it("draws no selection action without a selection", async () => {
		await showCommitDiff();

		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("shows the selection action as soon as a press starts a range", async () => {
		await showCommitDiff();

		await fireEvent.mouseDown(gutterOf("const x = 2;"));

		expect(selectionComment()).toHaveAccessibleName("Comment on 1 line");
	});

	it("counts the lines a held press has dragged across on the selection action", async () => {
		await showCommitDiff();
		await fireEvent.mouseDown(gutterOf("const x = 2;"));

		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });

		expect(selectionComment()).toHaveAccessibleName("Comment on 2 lines");
	});

	it("leaves C to the release while a press is still dragging a range", async () => {
		await showCommitDiff();
		await fireEvent.mouseDown(gutterOf("const x = 2;"));

		await fireEvent.keyDown(window, { key: "c" });
		await flushPrefs();

		expect(screen.queryByRole("textbox")).toBeNull();
	});

	it("hides the selection action while the composer is open", async () => {
		await showCommitDiff();
		await selectLines("const x = 2;", "const y = 3;");

		await fireEvent.click(selectionComment());
		await screen.findByRole("textbox");

		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("draws no selection action on a merge commit", async () => {
		await showDiff({
			commitDetail: mergeCommit,
			diffKind: "commit",
			repoPath: "/repo",
		});

		await selectLines("const x = 2;", "const y = 3;");

		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("selects a context line from its line number", async () => {
		await showCommitDiff();
		await pressLine("export { x };");

		await fireEvent.click(selectionComment());

		expect(await screen.findByText("Comment on line 4")).toBeTruthy();
	});

	it("selects a context line from the keyboard", async () => {
		await showCommitDiff();
		await fireEvent.keyDown(gutterOf("export { x };"), { key: "Enter" });

		await fireEvent.keyDown(window, { key: "c" });

		expect(await screen.findByText("Comment on line 4")).toBeTruthy();
	});

	it("extends a selection onto a context line from the keyboard with Shift held", async () => {
		await showCommitDiff();
		await fireEvent.keyDown(gutterOf("const x = 2;"), { key: "Enter" });

		await fireEvent.keyDown(gutterOf("export { x };"), {
			key: " ",
			shiftKey: true,
		});

		expect(rowOf("const y = 3;")).toHaveClass("in-selection");
		expect(rowOf("export { x };")).toHaveClass("in-selection");
	});

	it("carries a drag from a changed line onto the context lines it crosses", async () => {
		await showCommitDiff();
		await selectLines("const x = 2;", "export { x };");

		await fireEvent.click(selectionComment());

		expect(await screen.findByText("Comments on lines 2-4")).toBeTruthy();
	});

	it("marks a context line the selection takes", async () => {
		await showCommitDiff();

		await pressLine("export { x };");

		expect(rowOf("export { x };")).toHaveClass("in-selection");
	});

	describe("in the split layout", () => {
		beforeEach(() => {
			host.preferences.set("diff_layout_mode", "split");
		});

		function cellsOf(text: string): HTMLElement[] {
			return screen
				.getAllByText(text)
				.map((el) => el.closest("[data-line-index]") as HTMLElement);
		}

		it("selects a context line from either side's line number", async () => {
			await showCommitDiff();
			const [oldSide] = cellsOf("export { x };");

			await fireEvent.mouseDown(
				oldSide.querySelector("[data-gutter-grip]") as HTMLElement,
			);
			await fireEvent.mouseUp(window);

			expect(
				cellsOf("export { x };").map((cell) =>
					cell.classList.contains("in-selection"),
				),
			).toEqual([true, true]);
		});

		it("puts the selection's action on its last line's row", async () => {
			await showCommitDiff();
			const [, newSide] = cellsOf("export { x };");

			await fireEvent.mouseDown(
				newSide.querySelector("[data-gutter-grip]") as HTMLElement,
			);
			await fireEvent.mouseUp(window);

			expect(newSide.closest(".split-row")).toContainElement(
				selectionComment(),
			);
		});

		it("carries a drag from a context line onto the added lines", async () => {
			await showCommitDiff();
			const [, newSide] = cellsOf("export { x };");
			await fireEvent.mouseDown(
				newSide.querySelector("[data-gutter-grip]") as HTMLElement,
			);
			await fireEvent.mouseOver(screen.getByText("const x = 2;"), {
				buttons: 1,
			});
			await fireEvent.mouseUp(window);

			await fireEvent.click(selectionComment());

			expect(await screen.findByText("Comments on lines 2-4")).toBeTruthy();
		});
	});

	async function renderAcrossMissingNewline(
		overrides: Record<string, unknown> = {},
	) {
		const hunk = testDiff.hunks[0];
		const replacement: FileDiff = {
			...testDiff,
			hunks: [
				{
					...hunk,
					lines: [
						hunk.lines[1],
						{
							origin: "NoNewline",
							content: "\\ No newline at end of file",
							old_lineno: null,
							new_lineno: null,
							spans: [],
							pairing: { kind: "unknown" },
						},
						hunk.lines[2],
					],
				},
			],
		};
		await showDiff({
			fileDiffs: [replacement],
			diffKind: "unstaged",
			repoPath: "/repo",
			...overrides,
		});
	}

	it("counts only the two changed lines across a missing-newline marker", async () => {
		await renderAcrossMissingNewline();

		await selectLines("const x = 1;", "const x = 2;");

		expect(
			screen.getByRole("button", { name: "Discard Lines (2)" }),
		).toBeTruthy();
	});

	it("draws no line number control on the marker for a missing final newline", async () => {
		await renderAcrossMissingNewline({ onlinehistory: () => {} });

		const marker = screen
			.getByText("\\ No newline at end of file", { exact: false })
			.closest(".diff-line") as HTMLElement;

		expect(marker.querySelector("[data-gutter-grip]")).toBeNull();
	});

	it("does not paint after a release that arrived while the discard prompt was open", async () => {
		host.dialog.confirms();
		await showCommitDiff();
		await pressLine("const x = 1;");
		await fireEvent.click(
			screen.getByRole("button", { name: /^Comment Lines \(/ }),
		);
		await fireEvent.input(screen.getByRole("textbox"), {
			target: { value: "unsaved note" },
		});

		host.dialog.whileAsking(() => void fireEvent.mouseUp(window));
		await fireEvent.mouseDown(gutterOf("const x = 2;"));
		await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
		await fireEvent.mouseOver(screen.getByText("const y = 3;"), { buttons: 1 });
		await tick();

		const count = screen
			.getByRole("button", { name: /^Comment Lines \(/ })
			.getAttribute("aria-label")
			?.match(/\((\d+)\)/)?.[1];
		expect(count).toBe("2");
	});
});
