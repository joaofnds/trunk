import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet, flushSync, mount, tick, unmount } from "svelte";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { BackendCall } from "../../__tests__/helpers/backend-call.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { reactiveProps } from "../../__tests__/helpers/reactive-props.svelte.js";
import type { DiffRow, MarkdownDiff } from "../../lib/command-replies.js";
import type { DiffComposer } from "../../lib/diff-rows.js";
import type { CommandName } from "../../lib/invoke.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import RenderedDiff from "./RenderedDiff.svelte";

function deferred<T>() {
	let resolve!: (value: T) => void;
	const promise = new Promise<T>((r) => {
		resolve = r;
	});
	return { promise, resolve };
}

function markdownParagraph(text: string): MarkdownDiff {
	return {
		rows: [
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup(`<p>${text}</p>`),
				afterStart: 1,
				afterEnd: 1,
			},
		],
		whitespaceOnly: false,
		changedLines: [],
	};
}

// Mock the shared IPC helper (not `invoke`) per the project's test convention.
// Keep the real `isTrunkError` guard — RenderedDiff's catch depends on it.
const safeInvoke = vi.fn<BackendCall>();
vi.mock("../../lib/invoke.js", async (importActual) => ({
	...(await importActual<typeof import("../../lib/invoke.js")>()),
	safeInvoke: (cmd: CommandName, args: Record<string, unknown>) =>
		safeInvoke(cmd, args),
}));

const baseProps = {
	layoutMode: "inline" as const,
	selectedPath: "README.md",
	oldPath: null as string | null,
	diffKind: "unstaged" as const,
	commitOid: "",
	repoPath: "/repo",
	commitDetail: null,
	contentMode: "full" as const,
	contextLines: 3,
	ignoreWhitespace: false,
	wordWrap: false,
};

// Isolate call counts + implementations between tests so a per-test mock can't
// leak into the next (the re-layout test asserts an exact fetch count).
afterEach(() => safeInvoke.mockReset());

describe("an open comment in RenderedDiff", () => {
	const card = createRawSnippet<Parameters<DiffComposer["card"]>>(
		(placement) => ({
			render: () => `<div>Draft in ${placement()}</div>`,
		}),
	);
	const composerFooter = createRawSnippet<[DiffComposer["card"]]>(() => ({
		render: () => "<div>Draft in footer</div>",
	}));
	const removed = {
		kind: "removed",
		html: aMarkup("<p>First removed block</p>"),
		beforeStart: 2,
		beforeEnd: 3,
		afterAnchor: 0,
	} satisfies DiffRow;

	it.each([
		{ side: "Old", placement: "block" },
		{ side: "New", placement: "footer" },
	] as const)(
		"uses $placement for a $side range over a removed block",
		async ({ side, placement }) => {
			safeInvoke.mockResolvedValue({
				rows: [
					removed,
					{
						...removed,
						html: aMarkup("<p>Next removed block</p>"),
						beforeStart: 5,
						beforeEnd: 5,
					},
				],
				whitespaceOnly: false,
				changedLines: [],
			} satisfies MarkdownDiff);
			render(RenderedDiff, {
				props: {
					...baseProps,
					layoutMode: "split",
					composer: {
						place: { path: "README.md", side, startLine: 2, endLine: 4 },
						card,
						footer: composerFooter,
					},
				},
			});
			await screen.findByText("Next removed block");
			const draft = screen.getByText(`Draft in ${placement}`);
			expect(screen.getAllByText(/^Draft in /)).toEqual([draft]);
			expect(screen.getAllByText("Not present at this revision")).toHaveLength(
				1,
			);
			expect(Boolean(draft.closest(".rendered-diff"))).toBe(
				placement === "block",
			);
			expect(
				screen.getByText("First removed block").compareDocumentPosition(draft) &
					Node.DOCUMENT_POSITION_FOLLOWING,
			).toBeTruthy();
			expect(
				Boolean(
					draft.compareDocumentPosition(
						screen.getByText("Next removed block"),
					) & Node.DOCUMENT_POSITION_FOLLOWING,
				),
			).toBe(placement === "block");
		},
	);

	it("keeps the draft in the footer when its block is hidden in hunk mode", async () => {
		safeInvoke.mockResolvedValue({
			rows: [
				{
					kind: "added",
					html: aMarkup("<p>New block</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>Hidden block</p>"),
					afterStart: 9,
					afterEnd: 9,
				},
			],
			whitespaceOnly: false,
			changedLines: [1],
		} satisfies MarkdownDiff);
		render(RenderedDiff, {
			props: {
				...baseProps,
				contentMode: "hunk",
				composer: {
					place: { path: "README.md", side: "New", startLine: 9, endLine: 9 },
					card,
					footer: composerFooter,
				},
			},
		});
		await screen.findByText("New block");
		expect(screen.queryByText("Hidden block")).not.toBeInTheDocument();
		expect(screen.getByText("Draft in footer")).toBeInTheDocument();
	});

	it("uses the before span for a deletion inside a surviving block", async () => {
		safeInvoke.mockResolvedValue({
			rows: [
				{
					kind: "changed",
					beforeHtml: aMarkup("<ul><li>kept</li><li>deleted</li></ul>"),
					afterHtml: aMarkup("<ul><li>kept</li></ul>"),
					beforeSpan: [1, 2],
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		} satisfies MarkdownDiff);
		render(RenderedDiff, {
			props: {
				...baseProps,
				composer: {
					place: { path: "README.md", side: "Old", startLine: 2, endLine: 2 },
					card,
					footer: composerFooter,
				},
			},
		});

		const draft = await screen.findByText("Draft in block");

		expect(
			screen.getByText("deleted").compareDocumentPosition(draft) &
				Node.DOCUMENT_POSITION_FOLLOWING,
		).toBeTruthy();
	});
});

describe("the source a rendered block shows", () => {
	const rows: DiffRow[] = [
		{
			kind: "unchanged",
			blockKind: "paragraph",
			html: aMarkup("<p>kept prose</p>"),
			afterStart: 1,
			afterEnd: 2,
		},
		{
			kind: "removed",
			html: aMarkup("<p>gone prose</p>"),
			beforeStart: 4,
			beforeEnd: 6,
			afterAnchor: 3,
		},
		{
			kind: "changed",
			beforeHtml: aMarkup("<pre>let x = 1;</pre>"),
			afterHtml: aMarkup("<pre>let x = 2;</pre>"),
			beforeSpan: [8, 10],
			afterStart: 5,
			afterEnd: 6,
		},
		{
			kind: "changed",
			beforeHtml: aMarkup("<p>the quick fox</p>"),
			afterHtml: aMarkup("<p>the slow fox</p>"),
			mergedHtml: aMarkup(
				'<p>the <del class="md-word-delete">quick</del><ins class="md-word-add">slow</ins> fox</p>',
			),
			beforeSpan: [12, 12],
			afterStart: 8,
			afterEnd: 8,
		},
		{
			kind: "added",
			html: aMarkup("<p>new prose</p>"),
			afterStart: 10,
			afterEnd: 11,
		},
	];

	async function sourceOn(
		layoutMode: "inline" | "split",
		text: string | RegExp,
		index = 0,
	) {
		const asked: unknown[] = [];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });
		render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode,
				onblockcontextmenu: (_event: MouseEvent, source: unknown) =>
					asked.push(source),
			},
		});
		const shown = await screen.findAllByText(text);

		await fireEvent.contextMenu(shown[index]);

		return asked;
	}

	it("is the lines after the change an unchanged block holds", async () => {
		expect(await sourceOn("inline", "kept prose")).toEqual([
			{ side: "new", first: 1, last: 2 },
		]);
	});

	it("is the lines before the change a removed block held", async () => {
		expect(await sourceOn("inline", "gone prose")).toEqual([
			{ side: "old", first: 4, last: 6 },
		]);
	});

	it("is the lines after the change an added block holds", async () => {
		expect(await sourceOn("inline", "new prose")).toEqual([
			{ side: "new", first: 10, last: 11 },
		]);
	});

	it("is the lines before the change for the old copy of a changed block", async () => {
		expect(await sourceOn("inline", "let x = 1;")).toEqual([
			{ side: "old", first: 8, last: 10 },
		]);
	});

	it("is the lines after the change for the new copy of a changed block", async () => {
		expect(await sourceOn("inline", "let x = 2;")).toEqual([
			{ side: "new", first: 5, last: 6 },
		]);
	});

	it("is the lines after the change for a changed block merged into one copy", async () => {
		expect(await sourceOn("inline", "quick")).toEqual([
			{ side: "new", first: 8, last: 8 },
		]);
	});

	it("is the lines before the change for the left copy of a changed block side by side", async () => {
		expect(await sourceOn("split", /quick/)).toEqual([
			{ side: "old", first: 12, last: 12 },
		]);
	});

	it("is the lines after the change for the right copy of a changed block side by side", async () => {
		expect(await sourceOn("split", /slow/)).toEqual([
			{ side: "new", first: 8, last: 8 },
		]);
	});

	it("is the lines before the change a removed block held side by side", async () => {
		expect(await sourceOn("split", "gone prose")).toEqual([
			{ side: "old", first: 4, last: 6 },
		]);
	});

	it("is the lines after the change an added block holds side by side", async () => {
		expect(await sourceOn("split", "new prose")).toEqual([
			{ side: "new", first: 10, last: 11 },
		]);
	});

	it("follows a block to the lines it holds once the document is read again", async () => {
		const kept = (first: number): DiffRow => ({
			kind: "unchanged",
			blockKind: "paragraph",
			html: aMarkup("<p>kept prose</p>"),
			afterStart: first,
			afterEnd: first + 1,
		});
		const asked: unknown[] = [];
		safeInvoke.mockResolvedValue({ rows: [kept(1)], whitespaceOnly: false });
		const props = reactiveProps({
			...baseProps,
			refreshToken: 0,
			onblockcontextmenu: (_event: MouseEvent, source: unknown) =>
				asked.push(source),
		});
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		onTestFinished(async () => {
			await unmount(app);
			target.remove();
		});
		await screen.findByText("kept prose");
		safeInvoke.mockResolvedValue({
			rows: [
				kept(5),
				{
					kind: "added",
					html: aMarkup("<p>added below</p>"),
					afterStart: 7,
					afterEnd: 7,
				},
			],
			whitespaceOnly: false,
		});
		props.refreshToken = 1;
		await screen.findByText("added below");

		await fireEvent.contextMenu(screen.getByText("kept prose"));

		expect(asked).toEqual([{ side: "new", first: 5, last: 6 }]);
	});

	it("is the lines after the change for the left copy of an unchanged block side by side", async () => {
		expect(await sourceOn("split", "kept prose", 0)).toEqual([
			{ side: "new", first: 1, last: 2 },
		]);
	});

	it("is the lines after the change for the right copy of an unchanged block side by side", async () => {
		expect(await sourceOn("split", "kept prose", 1)).toEqual([
			{ side: "new", first: 1, last: 2 },
		]);
	});
});

describe("RenderedDiff", () => {
	it("renders a word-merged changed block as ONE block with inline del/ins (inline)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>the quick fox</p>"),
				afterHtml: aMarkup("<p>the slow fox</p>"),
				mergedHtml: aMarkup(
					'<p>the <del class="md-word-delete">quick</del><ins class="md-word-add">slow</ins> fox</p>',
				),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline" },
		});
		await screen.findByText(/slow/);

		// One merged block, no wrapper tint — the inline md-word-* marks carry it.
		const blocks = container.querySelectorAll(".rendered-block");
		expect(blocks).toHaveLength(1);
		expect(blocks[0].classList.contains("md-removed")).toBe(false);
		expect(blocks[0].classList.contains("md-added")).toBe(false);
		expect(blocks[0].querySelector("del.md-word-delete")?.textContent).toBe(
			"quick",
		);
		expect(blocks[0].querySelector("ins.md-word-add")?.textContent).toBe(
			"slow",
		);
	});

	it("renders one merged copy per changed block inline, pair when refused", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<ul><li>old third</li></ul>"),
				afterHtml: aMarkup("<ul><li>new third</li></ul>"),
				mergedHtml: aMarkup(
					'<ul><li><del class="md-word-delete">old</del><ins class="md-word-add">new</ins> third</li></ul>',
				),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<pre>let x = 1;</pre>"),
				afterHtml: aMarkup("<pre>let x = 2;</pre>"),
				beforeSpan: [3, 3],
				afterStart: 3,
				afterEnd: 3,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline" as const },
		});
		await screen.findByText(/third/);

		const blocks = container.querySelectorAll(".rendered-block");
		expect(blocks).toHaveLength(3);
		expect(blocks[0].querySelector("del.md-word-delete")?.textContent).toBe(
			"old",
		);
		expect(blocks[0].querySelector("ins.md-word-add")?.textContent).toBe("new");
		expect(blocks[0].classList.contains("md-removed")).toBe(false);
		expect(blocks[1].classList.contains("md-removed")).toBe(true);
		expect(blocks[2].classList.contains("md-added")).toBe(true);
	});

	// The merged copy is a single stream with no left and right, so it belongs to
	// the inline layout alone. Split keeps the before/after columns: that pair IS
	// what the two-column view is for, and collapsing it would leave markdown
	// with no side-by-side reading at all.
	it("keeps the before/after columns in split, ignoring the merged copy", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>old</p>"),
				afterHtml: aMarkup("<p>new</p>"),
				mergedHtml: aMarkup(
					'<p><del class="md-word-delete">old</del><ins class="md-word-add">new</ins></p>',
				),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split" as const },
		});
		await screen.findByText(/new/);

		expect(container.querySelector(".rendered-content.split")).not.toBeNull();
		expect(container.querySelector("del.md-word-delete")).toBeNull();
	});

	it("renders a changed row WITHOUT a merged copy as removed-before then added-after (inline)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>intro</p>"),
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "removed",
				html: aMarkup("<p>gone</p>"),
				beforeStart: 3,
				beforeEnd: 3,
				afterAnchor: 1,
			},
			{
				kind: "added",
				html: aMarkup("<p>fresh</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>old</p>"),
				afterHtml: aMarkup("<p>new</p>"),
				beforeSpan: [5, 5],
				afterStart: 5,
				afterEnd: 5,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline" },
		});
		await screen.findByText("intro");

		const blocks = container.querySelectorAll(".rendered-block");
		expect(blocks).toHaveLength(5);
		expect(blocks[1].classList.contains("md-removed")).toBe(true);
		expect(blocks[1].textContent).toContain("gone");
		expect(blocks[2].classList.contains("md-added")).toBe(true);
		expect(blocks[2].textContent).toContain("fresh");
		// A container/code/dense changed row (no merged copy) mirrors Source: removed
		// before-block, then added after-block — red then green.
		expect(blocks[3].classList.contains("md-removed")).toBe(true);
		expect(blocks[3].textContent).toContain("old");
		expect(blocks[4].classList.contains("md-added")).toBe(true);
		expect(blocks[4].textContent).toContain("new");
	});

	it("drops the block wash only from a changed row whose leaves are tinted (inline)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup(
					'<ul><li class="md-removed">one</li><li>two</li></ul>',
				),
				afterHtml: aMarkup(
					'<ul><li class="md-added">uno</li><li>two</li></ul>',
				),
				hasTints: true,
				beforeSpan: [1, 2],
				afterStart: 1,
				afterEnd: 2,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<pre>before fence</pre>"),
				afterHtml: aMarkup("<pre>after fence</pre>"),
				beforeSpan: [4, 4],
				afterStart: 4,
				afterEnd: 4,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline" },
		});
		await screen.findByText("uno");

		// The tinted <li> already points at the change, so its two copies keep the
		// rail and lose the background; a row with nothing to point at keeps both,
		// or it would render as two identical untinted copies.
		const washes = [...container.querySelectorAll(".rendered-block")].map(
			(b) => [
				b.classList.contains("md-removed") || b.classList.contains("md-added"),
				b.classList.contains("no-wash"),
			],
		);
		expect(washes).toEqual([
			[true, true],
			[true, true],
			[true, false],
			[true, false],
		]);
	});

	it("drops the block wash only from a changed row whose leaves are tinted (split)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup('<ul><li class="md-removed">one</li></ul>'),
				afterHtml: aMarkup('<ul><li class="md-added">uno</li></ul>'),
				hasTints: true,
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<pre>before fence</pre>"),
				afterHtml: aMarkup("<pre>after fence</pre>"),
				beforeSpan: [3, 3],
				afterStart: 3,
				afterEnd: 3,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split" },
		});
		await screen.findByText("uno");

		const washes = [...container.querySelectorAll(".rendered-block")].map(
			(b) => [
				b.classList.contains("md-removed") || b.classList.contains("md-added"),
				b.classList.contains("no-wash"),
			],
		);
		// Column-major: both left cells, then both right cells.
		expect(washes).toEqual([
			[true, true],
			[true, false],
			[true, true],
			[true, false],
		]);
	});

	it("stacks all rows of a run inside exactly two synced column scrollers (split)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>same</p>"),
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "added",
				html: aMarkup("<p>addition</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "removed",
				html: aMarkup("<p>deletion</p>"),
				beforeStart: 3,
				beforeEnd: 3,
				afterAnchor: 3,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>bef</p>"),
				afterHtml: aMarkup("<p>aft</p>"),
				// The columns render the row's own fragments; the merged copy is
				// the inline layout's.
				mergedHtml: aMarkup('<p><ins class="md-word-add">aft</ins></p>'),
				beforeSpan: [5, 5],
				afterStart: 5,
				afterEnd: 5,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split" },
		});
		await screen.findAllByText("same");

		// Source's column-level scroll model (d1c299f): ONE .split-columns for
		// the whole run with exactly TWO scrollers — never a scroller pair per
		// row. Rows whose content fits the pane must still pan with the run;
		// per-row scrollers cannot scroll at all (scrollWidth == clientWidth).
		expect(container.querySelectorAll(".split-columns")).toHaveLength(1);
		const columns = container.querySelectorAll(".split-column");
		expect(columns).toHaveLength(2);

		const cellsOf = (col: Element) =>
			[...col.querySelectorAll(".split-cell")] as HTMLElement[];
		const left = cellsOf(columns[0]);
		const right = cellsOf(columns[1]);
		expect(left).toHaveLength(4);
		expect(right).toHaveLength(4);

		// unchanged: same html both sides, untinted.
		expect(left[0].textContent).toContain("same");
		expect(right[0].textContent).toContain("same");
		expect(left[0].querySelector(".md-added, .md-removed")).toBeNull();
		// added: left phantom cell, right added-tint.
		expect(left[1].classList.contains("rendered-phantom")).toBe(true);
		expect(right[1].querySelector(".md-added")).not.toBeNull();
		expect(right[1].textContent).toContain("addition");
		// removed: left removed-tint, right phantom cell.
		expect(left[2].querySelector(".md-removed")).not.toBeNull();
		expect(left[2].textContent).toContain("deletion");
		expect(right[2].classList.contains("rendered-phantom")).toBe(true);
		// changed: the row's own before/after fragments, red left and green
		// right. The merged copy belongs to inline and never reaches a column.
		expect(left[3].querySelector(".md-removed")).not.toBeNull();
		expect(left[3].textContent).toContain("bef");
		expect(right[3].querySelector(".md-added")).not.toBeNull();
		expect(right[3].textContent).toContain("aft");
		expect(right[3].querySelector("ins.md-word-add")).toBeNull();
	});

	it("shows one placeholder for the absent before column of an added file (split)", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "added",
					html: aMarkup("<h1>Hello</h1>"),
					afterStart: 1,
					afterEnd: 1,
				},
				{
					kind: "added",
					html: aMarkup("<p>body</p>"),
					afterStart: 3,
					afterEnd: 3,
				},
			] satisfies DiffRow[],
		});

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split" },
		});
		expect(await screen.findByText("Hello")).toBeInTheDocument();
		expect(screen.getByText("body")).toBeInTheDocument();

		expect(screen.getAllByText("Not present at this revision")).toHaveLength(1);
		expect(container.querySelectorAll(".rendered-phantom")).toHaveLength(0);

		const row = container.querySelector(".split-columns") as Element;
		expect(row.children[0].textContent).toContain(
			"Not present at this revision",
		);
	});

	it("shows one placeholder for the absent after column of a deleted file (split)", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "removed",
					html: aMarkup("<h1>Bye</h1>"),
					beforeStart: 1,
					beforeEnd: 1,
					afterAnchor: 0,
				},
			] satisfies DiffRow[],
		});

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split" },
		});
		expect(await screen.findByText("Bye")).toBeInTheDocument();
		expect(screen.getAllByText("Not present at this revision")).toHaveLength(1);

		const row = container.querySelector(".split-columns") as Element;
		const kids = row.children;
		expect(kids[kids.length - 1].textContent).toContain(
			"Not present at this revision",
		);
	});

	// One unchanged one-line paragraph per line 2..11, flanked by a change on
	// line 1 and one on line 12 — contiguous lines, so contextLines maps exactly
	// onto visible rows (Source's semantics: N context lines each side).
	function changeSandwich(): DiffRow[] {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>ob</p>"),
				afterHtml: aMarkup("<p>nb</p>"),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
		];
		for (let i = 0; i < 10; i++)
			rows.push({
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup(`<p>u${i}</p>`),
				afterStart: 2 + i,
				afterEnd: 2 + i,
			});
		rows.push({
			kind: "changed",
			beforeHtml: aMarkup("<p>oe</p>"),
			afterHtml: aMarkup("<p>ne</p>"),
			beforeSpan: [12, 12],
			afterStart: 12,
			afterEnd: 12,
		});
		return rows;
	}

	// TRUNK-93: a container block (list/table) whose leaves are mostly unchanged
	// must not render whole in hunk mode. The backend ships the folded copy,
	// with a `rendered-fold-note` marker element spliced in at the gap
	// (TRUNK-144.4); the frontend picks the folded copy only in hunk mode and
	// renders that note as part of the fragment, unchanged.
	const foldedRow: DiffRow = {
		kind: "changed",
		beforeHtml: aMarkup("<ul><li>a</li><li>old</li><li>c</li></ul>"),
		afterHtml: aMarkup("<ul><li>a</li><li>new</li><li>c</li></ul>"),
		mergedHtml: aMarkup(
			"<ul><li>a</li><li>new</li><li>c</li><li>tail</li></ul>",
		),
		hunkMergedHtml: aMarkup(
			'<ul><li>a</li><li>new</li><li>c</li><li class="rendered-fold-note">1 item hidden</li></ul>',
		),
		beforeSpan: [1, 4],
		afterStart: 1,
		afterEnd: 4,
	};

	it("renders a container's folded copy in hunk mode and its full copy in full mode (inline)", async () => {
		safeInvoke.mockResolvedValue({
			rows: [foldedRow],
			whitespaceOnly: false,
			changedLines: [2],
		});

		const { container, rerender } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
			},
		});
		await screen.findByText("new");

		// Three real items plus the fold's own note element.
		expect(container.querySelectorAll("li")).toHaveLength(4);
		expect(container.textContent).not.toContain("tail");
		expect(container.querySelector(".rendered-fold-note")?.textContent).toBe(
			"1 item hidden",
		);

		await rerender({
			...baseProps,
			layoutMode: "inline",
			contentMode: "full",
		});
		expect(container.querySelectorAll("li")).toHaveLength(4);
		expect(container.textContent).toContain("tail");
		expect(container.querySelector(".rendered-fold-note")).toBeNull();
	});

	it("renders a container's folded copy in hunk mode in split, on both columns", async () => {
		safeInvoke.mockResolvedValue({
			rows: [
				{
					...foldedRow,
					beforeHtml: aMarkup(
						"<ul><li>a</li><li>old</li><li>c</li><li>tail</li></ul>",
					),
					afterHtml: aMarkup(
						"<ul><li>a</li><li>new</li><li>c</li><li>tail</li></ul>",
					),
					hunkBeforeHtml: aMarkup("<ul><li>a</li><li>old</li><li>c</li></ul>"),
					hunkAfterHtml: aMarkup("<ul><li>a</li><li>new</li><li>c</li></ul>"),
				},
			],
			whitespaceOnly: false,
			changedLines: [2],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "split",
				contentMode: "hunk",
			},
		});
		await screen.findByText("new");

		// Three items per column, not four: the fold applies to both sides.
		expect(container.querySelectorAll("li")).toHaveLength(6);
		expect(container.textContent).not.toContain("tail");
	});

	it("says a rewrapped block renders identically, instead of showing it untinted", async () => {
		safeInvoke.mockResolvedValue({
			rows: [
				{
					kind: "changed",
					beforeHtml: aMarkup("<p>one two three four</p>"),
					afterHtml: aMarkup("<p>one two three four</p>"),
					mergedHtml: aMarkup("<p>one two three four</p>"),
					rendersIdentically: true,
					beforeSpan: [1, 2],
					afterStart: 1,
					afterEnd: 2,
				},
			],
			whitespaceOnly: false,
		});

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline" },
		});
		await screen.findByText(/one two three four/);

		expect(container.querySelector(".rendered-fold")?.textContent).toBe(
			"Reflowed but renders identically",
		);
	});

	it("keeps unchanged rows within contextLines of a change, folding the rest into a line-counted separator (inline)", async () => {
		safeInvoke.mockResolvedValue({
			rows: changeSandwich(),
			whitespaceOnly: false,
			changedLines: [1, 12],
		});

		const { container, rerender } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("nb");

		// Exactly 3 context lines each side, like Source: u0..u2 (lines 2-4)
		// after the top change, u7..u9 (lines 9-11) before the bottom one.
		// Each change (no merged copy) is 2 inline blocks: 2×2 + 6 = 10.
		// Hidden u3..u6 (lines 5-8): 9 − 4 − 1 = 4 lines.
		expect(container.querySelectorAll(".rendered-block")).toHaveLength(10);
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"4 lines hidden",
		);

		await rerender({
			...baseProps,
			layoutMode: "inline",
			contentMode: "hunk",
			contextLines: 1,
		});
		// One context line each side: u0 and u9. Hidden u1..u8 (lines 3-10):
		// 11 − 2 − 1 = 8 lines.
		expect(container.querySelectorAll(".rendered-block")).toHaveLength(6);
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"8 lines hidden",
		);
	});

	it("hides a row adjacent to a change when it is not within contextLines of a CHANGED LINE, no unconditional neighbour (hunk)", async () => {
		// TRUNK-144.2: the old rule kept any row immediately adjacent to a
		// changed ROW unconditionally. A 200-line changed block made every
		// row touching any of those 200 lines count as adjacent. The new rule
		// measures to the changed LINE only: "far" sits right after the first
		// change's row but 9 lines from its one changed line (line 1), so a
		// window of 3 must hide it.
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>ob</p>"),
				afterHtml: aMarkup("<p>nb</p>"),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>far</p>"),
				afterStart: 10,
				afterEnd: 10,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>oe</p>"),
				afterHtml: aMarkup("<p>ne</p>"),
				beforeSpan: [20, 20],
				afterStart: 20,
				afterEnd: 20,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [1, 20],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("nb");

		expect(container.querySelectorAll(".rendered-block")).toHaveLength(4);
		expect(screen.queryByText("far")).toBeNull();
		// Hidden: "far" plus the gap around it, lines 2-19: 20 − 1 − 1 = 18.
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"18 lines hidden",
		);
	});

	it("measures context distance to the changed LINE inside a long block, not to the block's whole span (hunk)", async () => {
		// doc-60 finding F3: the OLD rule measured distance to a changed
		// row's WHOLE span, so a 200-line changed block whose only actually
		// dirty line is line 1 made every row near the span's END (line 200)
		// count as context too. "far" sits 3 lines past the span's end
		// (distance 3 to the span, within a window of 3) but 202 lines from
		// the one line that actually changed, and it is not the array-
		// adjacent row (a buffer row sits between them), so no neighbour
		// rule of either era explains keeping it: only the span-vs-line
		// distinction does.
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>ob</p>"),
				afterHtml: aMarkup("<p>nb</p>"),
				beforeSpan: [1, 200],
				afterStart: 1,
				afterEnd: 200,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>buffer</p>"),
				afterStart: 201,
				afterEnd: 201,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>far</p>"),
				afterStart: 203,
				afterEnd: 203,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			// Only line 1 of the 200-line span actually changed.
			changedLines: [1],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("nb");

		// Line distance to the CHANGED line (1) is all that matters: "buffer"
		// (distance 200) and "far" (distance 202) are both far outside the
		// window. Only the change itself survives.
		expect(screen.queryByText("buffer")).toBeNull();
		expect(screen.queryByText("far")).toBeNull();
		expect(container.querySelectorAll(".rendered-block")).toHaveLength(2);
	});

	it("keeps an unchanged heading as context even when it is outside the line window, so a long edited list stays oriented (hunk)", async () => {
		// João, 2026-09-07: editing a huge list under a heading should still
		// show the heading, so the reader knows where the list sits, even
		// though it is far from the change on a pure line-distance basis. A
		// long unchanged paragraph between the heading and the change gets
		// no such exception and must still fold away (parent TRUNK-144 AC #4).
		const rows: DiffRow[] = [
			{
				kind: "unchanged",
				blockKind: "heading",
				html: aMarkup("<h1>Section</h1>"),
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>long unchanged paragraph</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<ul><li>old</li></ul>"),
				afterHtml: aMarkup("<ul><li>new</li></ul>"),
				beforeSpan: [20, 20],
				afterStart: 20,
				afterEnd: 20,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [20],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("new");

		expect(screen.getByText("Section")).toBeInTheDocument();
		expect(screen.queryByText("long unchanged paragraph")).toBeNull();
		// One separator: the heading survives, so only the paragraph's line
		// (3) through the line right before the change (19) folds: 20 − 1 − 1
		// = 18.
		expect(container.querySelectorAll(".rendered-sep")).toHaveLength(1);
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"18 lines hidden",
		);
	});

	it("drops an unchanged heading when nothing kept follows it before the next heading (hunk)", async () => {
		// The heading exception only fires when a kept row follows before the
		// next heading. A heading with an unrelated section entirely folded
		// beneath it — every row under it far from the one real change, and
		// another heading before the change — must fold away too, or every
		// heading in the document would survive unconditionally.
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>oa</p>"),
				afterHtml: aMarkup("<p>na</p>"),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "unchanged",
				blockKind: "heading",
				html: aMarkup("<h1>Unrelated section</h1>"),
				afterStart: 10,
				afterEnd: 10,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>far from any change</p>"),
				afterStart: 12,
				afterEnd: 12,
			},
			{
				kind: "unchanged",
				blockKind: "heading",
				html: aMarkup("<h1>Changed section</h1>"),
				afterStart: 20,
				afterEnd: 20,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>old</p>"),
				afterHtml: aMarkup("<p>new</p>"),
				beforeSpan: [22, 22],
				afterStart: 22,
				afterEnd: 22,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [1, 22],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("new");

		expect(screen.queryByText("Unrelated section")).toBeNull();
		expect(screen.queryByText("far from any change")).toBeNull();
		// "Changed section" (line 20) is itself within contextLines=3 of the
		// second change (line 22), so it stays for the ordinary line-distance
		// reason — this fixture isolates that "Unrelated section" gets no
		// exception, not that headings never fold. The dropped run sits
		// between the two changes, so it collapses to one separator.
		expect(screen.getByText("Changed section")).toBeInTheDocument();
		expect(container.querySelectorAll(".rendered-sep")).toHaveLength(1);
	});

	it("drops leading and trailing unchanged runs without a separator (hunk)", async () => {
		const rows: DiffRow[] = [];
		for (let i = 0; i < 5; i++)
			rows.push({
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup(`<p>lead${i}</p>`),
				afterStart: 1 + 2 * i,
				afterEnd: 1 + 2 * i,
			});
		rows.push({
			kind: "changed",
			beforeHtml: aMarkup("<p>ob</p>"),
			afterHtml: aMarkup("<p>nb</p>"),
			beforeSpan: [11, 11],
			afterStart: 11,
			afterEnd: 11,
		});
		for (let i = 0; i < 5; i++)
			rows.push({
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup(`<p>tail${i}</p>`),
				afterStart: 13 + 2 * i,
				afterEnd: 13 + 2 * i,
			});
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [11],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 1,
			},
		});
		await screen.findByText("nb");

		// lead4 (line 9) and tail0 (line 13) are distance 2 from the one
		// changed line, outside a window of 1 — no unconditional neighbour
		// keeps them anymore, so only the change itself survives. It has no
		// merged copy, so it renders as 2 inline blocks (before + after).
		expect(container.querySelectorAll(".rendered-block")).toHaveLength(2);
		expect(container.querySelectorAll(".rendered-sep")).toHaveLength(0);
	});

	it("gives a deletion context on both sides via its after-side anchor (hunk)", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>ob</p>"),
				afterHtml: aMarkup("<p>nb</p>"),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u1</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u2</p>"),
				afterStart: 5,
				afterEnd: 5,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u3</p>"),
				afterStart: 7,
				afterEnd: 7,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u4</p>"),
				afterStart: 9,
				afterEnd: 9,
			},
			// The deleted paragraph sat right after line 9 on the after axis. A
			// pure deletion marks no after-axis line dirty, so its anchor (9)
			// is the only changed point near u5.
			{
				kind: "removed",
				html: aMarkup("<p>gone</p>"),
				beforeStart: 11,
				beforeEnd: 11,
				afterAnchor: 9,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u5</p>"),
				afterStart: 10,
				afterEnd: 10,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [1],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 1,
			},
		});
		await screen.findByText("gone");

		// u4 (line 9, distance 0 to the anchor) and u5 (line 10, distance 1)
		// stay; the deletion's anchor gives it context on BOTH sides even
		// though a pure delete marks no after-axis line dirty. u1 (line 3) is
		// distance 2 from the change at line 1, outside the window — no
		// unconditional neighbour keeps it anymore. Hidden u1, u2, u3
		// (lines 3, 5, 7): 9 − 1 − 1 = 7.
		expect(screen.getByText("u4")).toBeInTheDocument();
		expect(screen.getByText("u5")).toBeInTheDocument();
		expect(screen.queryByText("u1")).toBeNull();
		expect(screen.queryByText("u2")).toBeNull();
		expect(screen.queryByText("u3")).toBeNull();
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"7 lines hidden",
		);
	});

	it("labels a single hidden line in the singular", async () => {
		const rows: DiffRow[] = [
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>ob</p>"),
				afterHtml: aMarkup("<p>nb</p>"),
				beforeSpan: [1, 1],
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u1</p>"),
				afterStart: 2,
				afterEnd: 2,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u2</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>u3</p>"),
				afterStart: 4,
				afterEnd: 4,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>oe</p>"),
				afterHtml: aMarkup("<p>ne</p>"),
				beforeSpan: [5, 5],
				afterStart: 5,
				afterEnd: 5,
			},
		];
		safeInvoke.mockResolvedValue({
			rows,
			whitespaceOnly: false,
			changedLines: [1, 5],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 1,
			},
		});
		await screen.findByText("nb");

		// u1 (line 2, distance 1 from line 1) and u3 (line 4, distance 1 from
		// line 5) are within contextLines=1; u2 (line 3) is distance 2 from
		// both changed lines and hidden: 4 − 2 − 1 = 1 line.
		expect(container.querySelector(".rendered-sep")?.textContent).toBe(
			"1 line hidden",
		);
	});

	it("collapses an interior run identically in split, splitting the column stacks at the separator", async () => {
		safeInvoke.mockResolvedValue({
			rows: changeSandwich(),
			whitespaceOnly: false,
			changedLines: [1, 12],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "split",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findAllByText("nb");

		// 8 visible rows (2 changes + u0..u2, u7..u9) × 2 columns each.
		expect(container.querySelectorAll(".rendered-block")).toHaveLength(16);
		expect(container.querySelectorAll(".rendered-sep")).toHaveLength(1);
		// The separator splits the stacks into two runs — each its own column
		// pair (Source's run-splitting), so 2 .split-columns × 2 scrollers.
		expect(container.querySelectorAll(".split-columns")).toHaveLength(2);
		expect(container.querySelectorAll(".split-column")).toHaveLength(4);
	});

	it("shows a No changes note in hunk mode when nothing changed, keeping the full doc", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>beta</p>"),
					afterStart: 3,
					afterEnd: 3,
				},
			] satisfies DiffRow[],
		});

		const { container } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("alpha");

		expect(container.querySelectorAll(".rendered-block")).toHaveLength(2);
		expect(container.querySelector(".rendered-sep")).toBeNull();
		expect(screen.getByText("No changes")).toBeInTheDocument();
	});

	it("explains a whitespace-only diff instead of claiming No changes (hunk)", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: true,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});

		render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "hunk",
				contextLines: 3,
			},
		});
		await screen.findByText("alpha");

		expect(
			screen.getByText(
				"Only whitespace changed, which the rendered view does not show",
			),
		).toBeInTheDocument();
		expect(screen.queryByText("No changes")).toBeNull();
	});

	it("shows no note in full mode when nothing changed", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});

		render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "full",
				contextLines: 3,
			},
		});
		await screen.findByText("alpha");
		expect(screen.queryByText("No changes")).toBeNull();
	});

	it("re-projects the same array across layout/content toggles without varying the fetch", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			changedLines: [1],
			rows: [
				{
					kind: "changed",
					beforeHtml: aMarkup("<p>bef</p>"),
					afterHtml: aMarkup("<p>aft</p>"),
					beforeSpan: [1, 1],
					afterStart: 1,
					afterEnd: 1,
				},
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>ctx</p>"),
					afterStart: 3,
					afterEnd: 3,
				},
			] satisfies DiffRow[],
		});

		const { container, rerender } = render(RenderedDiff, {
			props: {
				...baseProps,
				layoutMode: "inline",
				contentMode: "full",
				contextLines: 3,
			},
		});
		await screen.findByText("aft");

		const toggles = [
			{ layoutMode: "split", contentMode: "full", contextLines: 3 },
			{ layoutMode: "split", contentMode: "hunk", contextLines: 3 },
			{ layoutMode: "inline", contentMode: "hunk", contextLines: 3 },
		] as const;
		for (const t of toggles) {
			await rerender({ ...baseProps, ...t });
		}

		const distinctFetches = new Set(
			safeInvoke.mock.calls.map((c) => JSON.stringify(c)),
		);
		expect(distinctFetches.size).toBe(1);
		expect(safeInvoke.mock.calls[0][0]).toBe("render_markdown_diff");

		expect(container.querySelector(".rendered-content.split")).toBeNull();
		expect(
			container.querySelectorAll(".rendered-block").length,
		).toBeGreaterThan(0);
	});

	it("sizes one shared content wrapper by the word-wrap toggle, like Source", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<pre><code>long line</code></pre>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});

		const { container, rerender } = render(RenderedDiff, {
			props: { ...baseProps, wordWrap: true },
		});
		await screen.findByText("long line");

		// Wrap on: the wrap class (keys the pre-wrap CSS) + the shared wrapper at
		// 100%. The width is read off the class list because jsdom lays nothing out.
		expect(container.querySelector(".rendered-diff.wrap")).not.toBeNull();
		const wrapped = container.querySelector(".rendered-content") as HTMLElement;
		expect(wrapped).toHaveClass("w-full");

		// Wrap off: no wrap class; the ONE wrapper grows to the longest line so
		// every block, tint, and separator spans the same scrolled width.
		await rerender({ ...baseProps, wordWrap: false });
		expect(container.querySelector(".rendered-diff.wrap")).toBeNull();
		const unwrapped = container.querySelector(
			".rendered-content",
		) as HTMLElement;
		expect(unwrapped).toHaveClass("w-max", "min-w-full");
	});

	it("pans split per column under wrap-off: outer stays panel width, column content grows (like Source)", async () => {
		// Source parity: the outer wrapper never widens in split — each half-panel
		// column is its own (synced) horizontal scroller whose inner content grows
		// to max-content, exactly SplitView's per-column wrappers.
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>same</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});

		const { container } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "split", wordWrap: false },
		});
		await screen.findAllByText("same");

		const wrapper = container.querySelector(
			".rendered-content.split",
		) as HTMLElement;
		expect(wrapper).toHaveClass("w-full");

		const colContents = [
			...container.querySelectorAll(".split-col-content"),
		] as HTMLElement[];
		expect(colContents).toHaveLength(2);
		for (const el of colContents) {
			expect(el).toHaveClass("w-max", "min-w-full");
		}
	});

	// These two use svelte's own mount + a fine-grained $state props object:
	// testing-library's rerender replaces its whole props object, re-running
	// EVERY effect on every call, so it cannot prove which props the fetch
	// effect depends on (memory: testing_library_rerender_reruns_effects).
	it("re-invokes the fetch with identical args when refreshToken bumps", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			const before = safeInvoke.mock.calls.length;

			props.refreshToken = 1;
			flushSync();

			// A new fetch for the SAME diff: the token itself never reaches the
			// backend, so the re-invocation has identical args.
			expect(safeInvoke.mock.calls.length).toBe(before + 1);
			const distinct = new Set(
				safeInvoke.mock.calls.map((c) => JSON.stringify(c)),
			);
			expect(distinct.size).toBe(1);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("admits one rendered refresh and one catch-up while tokens continue", async () => {
		const scheduler = new FakeScheduler();
		const initial: MarkdownDiff = {
			whitespaceOnly: false,
			rows: [],
			changedLines: [],
		};
		const first = deferred<MarkdownDiff>();
		const catchUp = deferred<MarkdownDiff>();
		safeInvoke
			.mockResolvedValueOnce(initial)
			.mockImplementationOnce(() => first.promise)
			.mockImplementationOnce(() => catchUp.promise);
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, {
			target,
			props,
			context: new Map([[SCHEDULER, scheduler]]),
		});
		try {
			await tick();
			await Promise.resolve();
			props.refreshToken = 1;
			await tick();
			for (let token = 2; token <= 5; token += 1) {
				props.refreshToken = token;
				await tick();
			}
			expect(safeInvoke).toHaveBeenCalledTimes(2);

			first.resolve(initial);
			await new Promise((resolve) => setTimeout(resolve, 0));
			scheduler.advanceBy(200);
			await tick();
			expect(safeInvoke).toHaveBeenCalledTimes(3);
			catchUp.resolve(initial);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("sends the old path with the fetch and refetches when it changes", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			expect(safeInvoke).toHaveBeenLastCalledWith(
				"render_markdown_diff",
				expect.objectContaining({ filePath: "README.md", oldPath: null }),
			);

			props.oldPath = "OLD.md";
			flushSync();

			expect(safeInvoke).toHaveBeenCalledTimes(2);
			expect(safeInvoke).toHaveBeenLastCalledWith(
				"render_markdown_diff",
				expect.objectContaining({ filePath: "README.md", oldPath: "OLD.md" }),
			);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("refetches with the flag in the invoke args when ignoreWhitespace toggles", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			expect(safeInvoke).toHaveBeenLastCalledWith(
				"render_markdown_diff",
				expect.objectContaining({ ignoreWhitespace: false }),
			);

			props.ignoreWhitespace = true;
			flushSync();

			expect(safeInvoke).toHaveBeenLastCalledWith(
				"render_markdown_diff",
				expect.objectContaining({ ignoreWhitespace: true }),
			);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("keeps the rendered blocks on screen while a refresh refetch is in flight", async () => {
		const pending: { release?: (value: unknown) => void } = {};
		safeInvoke.mockResolvedValueOnce({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");

			// The refetch never resolves, so what is on screen after this is what
			// the reader looks at for as long as the round trip takes.
			safeInvoke.mockImplementationOnce(
				() =>
					new Promise((resolve) => {
						pending.release = resolve;
					}),
			);
			props.refreshToken = 1;
			flushSync();

			// Emptying the pane here collapses its scroller, and a scroller with
			// no content is clamped to the top (TRUNK-127).
			expect(screen.getByText("alpha")).toBeTruthy();
		} finally {
			pending.release?.({ whitespaceOnly: false, rows: [] });
			await unmount(app);
			target.remove();
		}
	});

	it.each([
		["file switch", { selectedPath: "OTHER.md" }],
		["revision switch", { commitOid: "other" }],
		["base revision change", { compareBaseOid: "another-base" }],
		["comparison swap", { commitOid: "base", compareBaseOid: "target" }],
		["rename source change", { oldPath: "OLD.md" }],
		["whitespace filter change", { ignoreWhitespace: true }],
	] as const)(
		"hides the previous document while a %s loads",
		async (_, change) => {
			const previous = markdownParagraph("Previous document");
			const replacement = markdownParagraph("Selected document");
			const entered = deferred<void>();
			const pending = deferred<MarkdownDiff>();
			safeInvoke.mockResolvedValueOnce(previous).mockImplementationOnce(() => {
				entered.resolve();
				return pending.promise;
			});
			const props = {
				...baseProps,
				diffKind: "commit" as const,
				commitOid: "target",
				compareBaseOid: "base",
			};
			const { rerender } = render(RenderedDiff, { props });
			await screen.findByText("Previous document");

			await rerender({ ...props, ...change });
			await entered.promise;

			const selected = { ...props, ...change };
			expect(safeInvoke).toHaveBeenLastCalledWith(
				"render_markdown_diff",
				expect.objectContaining({
					beforeRev: { type: "commit", oid: selected.compareBaseOid },
					afterRev: { type: "commit", oid: selected.commitOid },
				}),
			);
			expect(screen.queryByText("Previous document")).toBeNull();
			pending.resolve(replacement);
			expect(await screen.findByText("Selected document")).toBeVisible();
		},
	);

	it("reuses the rendered commit file after returning to it during another read", async () => {
		const previous = markdownParagraph("Cached document");
		const entered = deferred<void>();
		const pending = deferred<MarkdownDiff>();
		safeInvoke.mockResolvedValueOnce(previous).mockImplementationOnce(() => {
			entered.resolve();
			return pending.promise;
		});
		const props = { ...baseProps, diffKind: "commit" as const, commitOid: "a" };
		const { rerender } = render(RenderedDiff, { props });
		await screen.findByText("Cached document");
		await rerender({ ...props, selectedPath: "OTHER.md" });
		await entered.promise;

		await rerender(props);

		expect(screen.getByText("Cached document")).toBeVisible();
		pending.resolve(markdownParagraph("Other document"));
		await pending.promise;
		await tick();
		expect(screen.getByText("Cached document")).toBeVisible();
		expect(safeInvoke).toHaveBeenCalledTimes(2);
	});

	it("issues no refetch on a refresh bump when both revs are commits", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({
			...baseProps,
			diffKind: "commit" as const,
			commitOid: "cafe",
			commitDetail: { parent_oids: ["babe"] } as never,
			refreshToken: 0,
		});
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			const before = safeInvoke.mock.calls.length;

			props.refreshToken = 1;
			flushSync();

			// Two fixed revs: no write to the repo can change this diff.
			expect(safeInvoke.mock.calls.length).toBe(before);

			// The reader opening another file in the same commit is a different
			// request, and still fetches.
			props.selectedPath = "OTHER.md";
			flushSync();
			expect(safeInvoke.mock.calls.length).toBe(before + 1);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("does not refetch when a layout-only prop changes and refreshToken holds", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			const before = safeInvoke.mock.calls.length;

			props.wordWrap = true;
			flushSync();

			expect(safeInvoke.mock.calls.length).toBe(before);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("refetches when contextLines changes, since it changes the backend's fold", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});
		const props = reactiveProps({ ...baseProps, refreshToken: 0 });
		const target = document.body.appendChild(document.createElement("div"));
		const app = mount(RenderedDiff, { target, props });
		try {
			flushSync();
			await screen.findByText("alpha");
			const before = safeInvoke.mock.calls.length;

			props.contextLines = props.contextLines + 1;
			flushSync();
			await screen.findByText("alpha");

			expect(safeInvoke.mock.calls.length).toBe(before + 1);
		} finally {
			await unmount(app);
			target.remove();
		}
	});

	it("jumps to the first block of a two-block inline change", async () => {
		const rows: DiffRow[] = [
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>intro</p>"),
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>the quick fox</p>"),
				afterHtml: aMarkup("<p>the slow fox</p>"),
				mergedHtml: aMarkup(
					'<p>the <del class="md-word-delete">quick</del><ins class="md-word-add">slow</ins> fox</p>',
				),
				beforeSpan: [3, 3],
				afterStart: 3,
				afterEnd: 3,
			},
			{
				kind: "removed",
				html: aMarkup("<p>gone</p>"),
				beforeStart: 5,
				beforeEnd: 5,
				afterAnchor: 3,
			},
			{
				kind: "added",
				html: aMarkup("<p>fresh</p>"),
				afterStart: 5,
				afterEnd: 5,
			},
			{
				kind: "changed",
				beforeHtml: aMarkup("<p>old block</p>"),
				afterHtml: aMarkup("<p>new block</p>"),
				beforeSpan: [7, 7],
				afterStart: 7,
				afterEnd: 7,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>outro</p>"),
				afterStart: 9,
				afterEnd: 9,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });
		const { component, container } = render(RenderedDiff, {
			props: baseProps,
		});
		await screen.findByText("intro");
		stubLayout();
		onTestFinished(restoreLayout);
		const viewport = container.querySelector<HTMLDivElement>(".rendered-diff");
		if (!viewport) throw new Error("rendered diff viewport missing");
		viewport.scrollTop = 140;
		viewport.querySelectorAll(".rendered-block").forEach((block, index) => {
			setLayout(block, { top: index * 40 - viewport.scrollTop, height: 40 });
		});

		component.step(1);
		await tick();

		expect(viewport.scrollTop).toBe(160);
		const landing = container.querySelector(".hunk-highlight");
		expect(landing).toHaveTextContent("old block");
		expect(getComputedStyle(landing as Element).animation).toContain(
			"hunk-flash",
		);
	});

	it("jumps in document order after switching to split columns", async () => {
		const rows: DiffRow[] = [
			{
				kind: "added",
				html: aMarkup("<p>addition</p>"),
				afterStart: 1,
				afterEnd: 1,
			},
			{
				kind: "removed",
				html: aMarkup("<p>deletion</p>"),
				beforeStart: 3,
				beforeEnd: 3,
				afterAnchor: 1,
			},
			{
				kind: "unchanged",
				blockKind: "paragraph",
				html: aMarkup("<p>same</p>"),
				afterStart: 3,
				afterEnd: 3,
			},
		];
		safeInvoke.mockResolvedValue({ rows, whitespaceOnly: false });
		const { component, container, rerender } = render(RenderedDiff, {
			props: baseProps,
		});
		await screen.findByText("addition");
		await rerender({ ...baseProps, layoutMode: "split" });
		stubLayout();
		onTestFinished(restoreLayout);
		const addition = screen.getByText("addition").closest(".rendered-block");
		const deletion = screen.getByText("deletion").closest(".rendered-block");
		if (!addition || !deletion) throw new Error("split blocks missing");
		setLayout(addition, { top: 40, height: 40 });
		setLayout(deletion, { top: 80, height: 40 });

		component.step(1);
		await tick();

		expect(
			container.querySelector('[data-side="right"] .hunk-highlight'),
		).toHaveTextContent("addition");
	});

	it("reads the before side at the compare base, not the target's parent, in a compare selection", async () => {
		safeInvoke.mockResolvedValue({
			whitespaceOnly: false,
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>alpha</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			] satisfies DiffRow[],
		});

		render(RenderedDiff, {
			props: {
				...baseProps,
				diffKind: "commit",
				commitOid: "target",
				commitDetail: { parent_oids: ["targetParent"] } as never,
				compareBaseOid: "compareBase",
			},
		});
		await screen.findByText("alpha");

		expect(safeInvoke).toHaveBeenCalledWith(
			"render_markdown_diff",
			expect.objectContaining({
				beforeRev: { type: "commit", oid: "compareBase" },
			}),
		);
	});

	it("ignores a stale in-flight render when the selected file changes mid-flight", async () => {
		const scheduler = new FakeScheduler();
		const first = deferred<MarkdownDiff>();
		const second = deferred<MarkdownDiff>();
		safeInvoke.mockImplementation((_cmd, args) =>
			args?.filePath === "A.md" ? first.promise : second.promise,
		);

		const { rerender } = render(RenderedDiff, {
			props: { ...baseProps, layoutMode: "inline", selectedPath: "A.md" },
			context: new Map([[SCHEDULER, scheduler]]),
		});
		await rerender({
			...baseProps,
			layoutMode: "inline",
			selectedPath: "B.md",
		});

		first.resolve({
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>FIRST</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		});
		await tick();
		await vi.waitFor(() => expect(scheduler.pending).toBe(1));
		expect(screen.queryByText("FIRST")).toBeNull();

		scheduler.advanceBy(200);
		await vi.waitFor(() => expect(safeInvoke).toHaveBeenCalledTimes(2));

		second.resolve({
			rows: [
				{
					kind: "unchanged",
					blockKind: "paragraph",
					html: aMarkup("<p>SECOND</p>"),
					afterStart: 1,
					afterEnd: 1,
				},
			],
			whitespaceOnly: false,
			changedLines: [],
		});
		expect(await screen.findByText("SECOND")).toBeInTheDocument();

		expect(screen.queryByText("FIRST")).toBeNull();
		expect(screen.getByText("SECOND")).toBeInTheDocument();
	});

	describe("when a copy of a changed block comes back empty", () => {
		// Each copy holds "tail" once, apart from the folded hunk copies, which
		// hide it: the count says which copies the view drew.
		const changed: DiffRow = {
			kind: "changed",
			beforeHtml: aMarkup("<ul><li>a</li><li>old</li><li>tail</li></ul>"),
			afterHtml: aMarkup("<ul><li>a</li><li>new</li><li>tail</li></ul>"),
			mergedHtml: aMarkup("<ul><li>a</li><li>new</li><li>tail</li></ul>"),
			hunkMergedHtml: aMarkup("<ul><li>a</li><li>new</li></ul>"),
			hunkBeforeHtml: aMarkup("<ul><li>a</li><li>old</li></ul>"),
			hunkAfterHtml: aMarkup("<ul><li>a</li><li>new</li></ul>"),
			beforeSpan: [1, 3],
			afterStart: 1,
			afterEnd: 3,
		};

		it.each([
			[
				"an empty merged copy falls back to the before and after copies",
				{ mergedHtml: aMarkup("") },
				"inline",
				"full",
				2,
			],
			[
				"an empty folded merged copy falls back to the whole merged copy",
				{ hunkMergedHtml: aMarkup("") },
				"inline",
				"hunk",
				1,
			],
			[
				"an empty folded before copy falls back to both whole copies",
				{ hunkBeforeHtml: aMarkup("") },
				"split",
				"hunk",
				2,
			],
			[
				"an empty folded after copy falls back to both whole copies",
				{ hunkAfterHtml: aMarkup("") },
				"split",
				"hunk",
				2,
			],
		] as const)("%s", async (_, empty, layoutMode, contentMode, tails) => {
			safeInvoke.mockResolvedValue({
				rows: [{ ...changed, ...empty }],
				whitespaceOnly: false,
				changedLines: [2],
			});

			const { container } = render(RenderedDiff, {
				props: { ...baseProps, layoutMode, contentMode },
			});
			await screen.findAllByText("new");

			expect(container.textContent?.match(/tail/g)).toHaveLength(tails);
		});
	});
});
