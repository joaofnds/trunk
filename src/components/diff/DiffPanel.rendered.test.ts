import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { comparePair } from "../../__tests__/helpers/diff/compare-pair.js";
import DiffPanel from "../../__tests__/helpers/diff/controlled-diff-panel.svelte";
import { diffHistory } from "../../__tests__/helpers/diff/diff-history.js";
import {
	clampScrollTop,
	viewportOf,
} from "../../__tests__/helpers/diff/diff-lines.js";
import {
	navDiff,
	nonMergeCommit,
	secondHunkTop,
	testDiff,
} from "../../__tests__/helpers/diff/diff-panel-files.js";
import {
	diffPanelHost,
	menuOffers,
} from "../../__tests__/helpers/diff/diff-panel-host.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import {
	diffProps,
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/diff/shown-diff.js";
import {
	LIT,
	RENDERED_BLOCK,
	RENDERED_DIFF,
} from "../../__tests__/helpers/diff-parts.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import type { MarkdownRow } from "../../lib/command-replies.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import type { ShownLines } from "../../lib/files/shown-file.js";

const CAFE_IN_LATIN_1 = [0x63, 0x61, 0x66, 0xe9, 0x2e, 0x6d, 0x64];

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel source menu of a rendered block", () => {
	let asked: ShownLines[] = [];

	beforeEach(() => {
		asked = [];
	});

	afterEach(() => {
		window.getSelection()?.removeAllRanges();
	});

	function renderedRows(...rows: readonly MarkdownRow[]) {
		host.seedResponse("render_markdown_diff", {
			rows,
			whitespaceOnly: false,
			changedLines: [],
		});
	}

	async function renderDocument(overrides: Record<string, unknown> = {}) {
		await showCommitDiff({
			diffPreferences: preferencesWith({ renderMode: "rendered" }),
			file: { ...testDiff, path: "README.md" },
			history: diffHistory({ showLines: (shown) => asked.push(shown) }),
			...overrides,
		});
	}

	async function openMenuOn(text: string) {
		host.contextMenu.dismiss();
		await fireEvent.contextMenu(await screen.findByText(text));
	}

	async function menuShown() {
		await waitFor(() => expect(host.contextMenu.items()).not.toEqual([]));
	}

	async function choose(text: string) {
		await menuShown();
		host.contextMenu.choose(text);
		await tick();
	}

	const added: MarkdownRow = {
		kind: "added",
		html: aMarkup("<p>new prose</p>"),
		afterStart: 2,
		afterEnd: 3,
	};

	it("takes the place of the system's menu on a block", async () => {
		renderedRows(added);
		await renderDocument();

		const shown = await fireEvent.contextMenu(
			await screen.findByText("new prose"),
		);

		expect(shown).toBe(false);
	});

	it("offers the block's lines in the source and no history", async () => {
		renderedRows(added);
		await renderDocument();
		await openMenuOn("new prose");

		await menuShown();
		expect(host.contextMenu.groups()).toEqual([["Show in source"]]);
		await choose("Show in source");

		expect(await screen.findByText("const y = 3;")).toBeInTheDocument();
		expect(asked).toEqual([]);
	});

	it("keeps Copy, set apart, for the text the reader selected", async () => {
		renderedRows(added);
		await renderDocument();
		const prose = await screen.findByText("new prose");
		window.getSelection()?.selectAllChildren(prose);

		await openMenuOn("new prose");

		await menuShown();
		expect(host.contextMenu.groups()).toEqual([["Copy"], ["Show in source"]]);
	});

	it("offers no Copy where the reader selected no text", async () => {
		renderedRows(added);
		await renderDocument();
		window.getSelection()?.removeAllRanges();

		await openMenuOn("new prose");

		await menuShown();
		expect(host.contextMenu.groups()).toEqual([["Show in source"]]);
	});
});

describe("DiffPanel navigation of rendered changes", () => {
	const changeLines = [3, 9, 17, 23];

	const paragraph = (text: string, top: number, height: number) =>
		`<p data-test-top="${top}" data-test-height="${height}">${text}</p>`;

	const renderedContentHeight = 330;

	const twoSidedChange = (line: number, nextTop: number): MarkdownRow => ({
		kind: "changed",
		beforeHtml: aMarkup(paragraph(`before ${line}`, line * 10, 10)),
		afterHtml: aMarkup(
			paragraph(`after ${line}`, line * 10 + 10, nextTop - (line * 10 + 10)),
		),
		beforeSpan: [line, line],
		afterStart: line,
		afterEnd: line,
	});

	const inlineChanges: MarkdownRow[] = [
		twoSidedChange(3, 90),
		twoSidedChange(9, 130),
		{
			kind: "unchanged",
			blockKind: "paragraph",
			html: aMarkup(paragraph("folded text", 130, 40)),
			afterStart: 13,
			afterEnd: 13,
		},
		twoSidedChange(17, 230),
		twoSidedChange(23, renderedContentHeight),
	];

	function addedOrRemovedBlock(
		side: "added" | "removed",
		line: number,
		index: number,
	) {
		const nextLine = changeLines[index + 1];
		const nextTop =
			nextLine === undefined ? renderedContentHeight : nextLine * 10;
		return paragraph(`${side} ${line}`, line * 10, nextTop - line * 10);
	}

	const addedBlocks = changeLines.map(
		(line, index): MarkdownRow => ({
			kind: "added",
			html: aMarkup(addedOrRemovedBlock("added", line, index)),
			afterStart: line,
			afterEnd: line,
		}),
	);

	const removedBlocks = changeLines.map(
		(line, index): MarkdownRow => ({
			kind: "removed",
			html: aMarkup(addedOrRemovedBlock("removed", line, index)),
			beforeStart: line,
			beforeEnd: line,
			afterAnchor: 0,
		}),
	);

	async function openRendered(
		layoutMode: "inline" | "split",
		rows: readonly MarkdownRow[],
		block: string,
		geometry = { contentHeight: renderedContentHeight, viewportHeight: 100 },
	) {
		host.seedResponse("render_markdown_diff", {
			rows,
			whitespaceOnly: false,
			changedLines: changeLines,
		});
		const paneTop = 160;
		stubLayout({
			width: 900,
			height: 400,
			measure(el) {
				if (el.matches(RENDERED_DIFF)) {
					return { top: paneTop, height: geometry.viewportHeight };
				}

				if (!el.matches(RENDERED_BLOCK)) return;

				const block = el.querySelector<HTMLElement>("[data-test-top]");
				const viewport = el.closest<HTMLElement>(RENDERED_DIFF);
				if (!block || !viewport) return;

				return {
					top: paneTop + Number(block.dataset.testTop) - viewport.scrollTop,
					height: Number(block.dataset.testHeight),
				};
			},
		});
		render(DiffPanel, {
			props: diffProps({
				diffPreferences: preferencesWith({
					layoutMode,
					renderMode: "rendered",
				}),
				file: { ...navDiff, path: "README.md" },
				kind: "unstaged",
				repoPath: "/repo",
			}),
			context: clockContext(),
		});
		const text = await screen.findByText(block);
		const viewport = text.closest<HTMLElement>(RENDERED_DIFF);
		if (!viewport) throw new Error("rendered diff viewport missing");

		clampScrollTop(viewport, geometry.contentHeight);

		return viewport;
	}

	function openRenderedWithClampedTail() {
		const blockHeight = 40;
		const rows = Array.from(
			{ length: 6 },
			(_, index): MarkdownRow => ({
				kind: "added",
				html: aMarkup(
					paragraph(`block ${index + 1}`, index * blockHeight, blockHeight),
				),
				afterStart: index * 2 + 1,
				afterEnd: index * 2 + 1,
			}),
		);

		return openRendered("inline", rows, "block 1", {
			contentHeight: rows.length * blockHeight,
			viewportHeight: 110,
		});
	}

	it("continues through rendered changes that share a clamped scroll offset", async () => {
		const viewport = await openRenderedWithClampedTail();
		await fireEvent.scroll(viewport, { target: { scrollTop: 125 } });

		await fireEvent.keyDown(window, { key: "]" });
		await fireEvent.scroll(viewport);
		expect(viewport.scrollTop).toBe(130);
		expect(viewport.querySelector(LIT)).toHaveTextContent("block 5");

		await fireEvent.keyDown(window, { key: "]" });

		expect(viewport.scrollTop).toBe(130);
		const landing = viewport.querySelector(LIT);
		expect(landing).toHaveTextContent("block 6");
		expect(getComputedStyle(landing as Element).animation).toContain(
			"hunk-flash",
		);
	});

	it("steps from the rendered viewport after it scrolls away and back to a clamped jump", async () => {
		const viewport = await openRenderedWithClampedTail();
		await fireEvent.scroll(viewport, { target: { scrollTop: 125 } });
		await fireEvent.keyDown(window, { key: "]" });
		await fireEvent.scroll(viewport);
		await fireEvent.keyDown(window, { key: "]" });
		expect(viewport.querySelector(LIT)).toHaveTextContent("block 6");
		await fireEvent.scroll(viewport, { target: { scrollTop: 110 } });
		await fireEvent.scroll(viewport, { target: { scrollTop: 130 } });

		await fireEvent.keyDown(window, { key: "]" });

		expect(viewport.scrollTop).toBe(130);
		expect(viewport.querySelector(LIT)).toHaveTextContent("block 5");
	});

	it.each([
		{ key: "]", expected: 230 },
		{ key: "[", expected: 170 },
	])("steps from the rendered viewport on $key", async ({ key, expected }) => {
		const viewport = await openRendered("inline", inlineChanges, "before 3");
		await fireEvent.scroll(viewport, { target: { scrollTop: 200 } });

		await fireEvent.keyDown(window, { key });

		expect(viewport.scrollTop).toBe(expected);
	});

	it.each([
		{ side: "added", rows: addedBlocks, key: "]", expected: 230 },
		{ side: "removed", rows: removedBlocks, key: "[", expected: 170 },
	])(
		"steps through a split diff with only $side blocks on $key",
		async ({ side, rows, key, expected }) => {
			const viewport = await openRendered("split", rows, `${side} 3`);
			await fireEvent.scroll(viewport, { target: { scrollTop: 200 } });

			await fireEvent.keyDown(window, { key });

			expect(viewport.scrollTop).toBe(expected);
		},
	);

	it("scrolls to a later review anchor when rendered markdown was open", async () => {
		host.seedResponse("render_markdown_diff", {
			rows: inlineChanges,
			whitespaceOnly: false,
			changedLines: changeLines,
		});
		const preferences = preferencesWith({ renderMode: "rendered" });
		const thread = new ThreadBuilder({
			id: aThreadId("later-markdown-thread"),
			state: "done",
		})
			.onLines({ commit_oid: "abc123", file_path: "README.md", start_line: 11 })
			.build();
		const { component, container, rerender } = await showCommitDiff({
			diffPreferences: preferences,
			file: { ...navDiff, path: "README.md" },
			commitDetail: { ...nonMergeCommit, oid: "abc123" },
			review: { threads: [thread] },
			loading: true,
			mode: "full",
		});
		await screen.findByText("before 3");

		component.jumpToThread(thread, 11, "New");
		await tick();
		expect(screen.getByText("Loading diff…")).toBeVisible();
		await rerender({ loading: false, mode: "hunk" });

		expect(viewportOf(container)?.scrollTop).toBe(
			secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader + 2 * 18,
		);
		expect(
			screen.getByRole("button", { name: "Collapse thread" }),
		).toBeVisible();
		expect(preferences.renderMode.value).toBe("rendered");
	});

	it("shows a rendered block in the source at the first of its lines the hunks show", async () => {
		host.seedResponse("render_markdown_diff", {
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>long paragraph</p>"),
					afterStart: 6,
					afterEnd: 10,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		});
		const { container } = render(DiffPanel, {
			props: diffProps({
				diffPreferences: preferencesWith({ renderMode: "rendered" }),
				file: { ...navDiff, path: "README.md" },
				commitDetail: { ...nonMergeCommit, oid: "abc123" },
				kind: "commit",
				repoPath: "/repo",
				history: diffHistory({ showLines: () => {} }),
			}),
			context: clockContext(),
		});
		await fireEvent.contextMenu(await screen.findByText("long paragraph"));
		await menuOffers(host, "Show in source");
		host.contextMenu.choose("Show in source");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(
			secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader,
		);
	});

	it("draws the document again when the reader leaves the source a block opened", async () => {
		host.seedResponse("render_markdown_diff", {
			rows: inlineChanges,
			whitespaceOnly: false,
			changedLines: changeLines,
		});
		await showCommitDiff({
			diffPreferences: preferencesWith({ renderMode: "rendered" }),
			file: { ...navDiff, path: "README.md" },
			commitDetail: nonMergeCommit,
			history: diffHistory({ showLines: () => {} }),
		});
		await fireEvent.contextMenu(await screen.findByText("before 3"));
		await menuOffers(host, "Show in source");
		await host.choose("Show in source");
		expect(screen.queryByText("before 3")).toBeNull();

		await fireEvent.click(
			screen.getByRole("button", { name: "Show rendered markdown" }),
		);

		expect(await screen.findByText("before 3")).toBeVisible();
	});

	it("shows the source of a document whose name is not UTF-8 text", async () => {
		const { container } = await showCommitDiff({
			diffPreferences: preferencesWith({ renderMode: "rendered" }),
			file: { ...navDiff, path: "caf\uFFFD.md", path_bytes: CAFE_IN_LATIN_1 },
			commitDetail: nonMergeCommit,
		});

		expect(container.querySelector(RENDERED_DIFF)).toBeNull();
		expect(viewportOf(container)).toBeVisible();
	});

	it("shows a removed block in the source on the side before the change", async () => {
		host.seedResponse("render_markdown_diff", {
			rows: [
				{
					kind: "removed",
					html: aMarkup("<p>gone paragraph</p>"),
					beforeStart: 11,
					beforeEnd: 11,
					afterAnchor: 11,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		});
		const { container } = render(DiffPanel, {
			props: diffProps({
				diffPreferences: preferencesWith({ renderMode: "rendered" }),
				file: { ...navDiff, path: "README.md" },
				commitDetail: { ...nonMergeCommit, oid: "abc123" },
				kind: "commit",
				repoPath: "/repo",
				history: diffHistory({ showLines: () => {} }),
			}),
			context: clockContext(),
		});
		await fireEvent.contextMenu(await screen.findByText("gone paragraph"));
		await menuOffers(host, "Show in source");
		host.contextMenu.choose("Show in source");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(
			secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader + 18,
		);
	});

	it("reprojects rendered markdown immediately while Source is loading", async () => {
		host.preferences.set("render_mode", "rendered");
		host.seedResponse("render_markdown_diff", {
			rows: [
				{
					kind: "changed",
					beforeHtml: aMarkup("<p>before</p>"),
					afterHtml: aMarkup("<p>after</p>"),
					mergedHtml: aMarkup("<p>full projection</p>"),
					hunkMergedHtml: aMarkup("<p>prior hunk projection</p>"),
					beforeSpan: [1, 1],
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [1],
		});
		const view = await showDiff({
			file: { ...navDiff, path: "README.md" },
			kind: "unstaged",
			repoPath: "/repo",
		});
		expect(await screen.findByText("prior hunk projection")).toBeTruthy();

		await view.rerender({
			contentMode: "full",
			loading: true,
		});

		expect(await screen.findByText("full projection")).toBeTruthy();
		expect(screen.queryByText("prior hunk projection")).toBeFalsy();
	});

	it("keeps rendered markdown visible while the source reload has failed", async () => {
		host.preferences.set("render_mode", "rendered");
		host.seedResponse("render_markdown_diff", {
			rows: [
				{
					kind: "changed",
					beforeHtml: aMarkup("<p>before</p>"),
					afterHtml: aMarkup("<p>rendered full stays</p>"),
					mergedHtml: aMarkup("<p>rendered full stays</p>"),
					hunkMergedHtml: aMarkup("<p>stale hunk projection</p>"),
					beforeSpan: [1, 1],
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [1],
		});
		await showDiff({
			file: { ...navDiff, path: "README.md" },
			kind: "unstaged",
			repoPath: "/repo",
			contentMode: "full",
			error: "source failed",
		});

		expect(await screen.findByText("rendered full stays")).toBeTruthy();
		expect(screen.queryByText("stale hunk projection")).toBeFalsy();
		await fireEvent.click(screen.getByRole("button", { name: "Show source" }));
		expect(await screen.findByRole("alert")).toHaveTextContent(
			/Could not load diff\s*source failed/,
		);
		expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
	});

	it("reads the rendered before side at the compare base oid, not the commit's parent", async () => {
		host.preferences.set("render_mode", "rendered");
		host.seedResponse("render_markdown_diff", {
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		});

		await showDiff({
			file: { ...navDiff, path: "README.md" },
			commitDetail: {
				...nonMergeCommit,
				oid: "target",
				parent_oids: ["targetParent"],
			},
			comparison: comparePair({ baseOid: "compareBase", targetOid: "target" }),
			kind: "commit",
			repoPath: "/repo",
		});
		await screen.findByText("alpha");

		expect(host.sent("render_markdown_diff")).toContainEqual(
			expect.objectContaining({
				beforeRev: { type: "commit", oid: "compareBase" },
			}),
		);
	});
});
