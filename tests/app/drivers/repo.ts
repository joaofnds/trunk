import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	fileRowAt,
	firstMatching,
	openContextMenu,
	outsideInert,
	textOf,
} from "./dom.js";

const RECENT_ENTRY = "li button[title]";
const COMMIT_ROW = '[data-testid="commit-row"]';
const COMMIT_SUMMARY = '[data-testid="commit-row-summary"]';
const COMMIT_SHA = '[title="Copy SHA"]';
const COMMIT_DETAIL = '[data-testid="commit-detail"]';
const COMMIT_DETAIL_SHA = '[data-testid="commit-detail"] [title="Copy SHA"]';
const REF_PILL = "g.overlay-pills foreignObject > span";
const OVERFLOW_BADGE = /^\+\d+$/;
const REF_HIT_AREA = "g.overlay-pills button";
const HOVERED_REFS = '[role="menu"][aria-label="Refs on this commit"]';
const HOVERED_REF = '[role="menuitem"]';
const COMMIT_LIST = '[role="listbox"][aria-multiselectable="true"]';
const FILE_ROW = '[data-testid="staging-file"]';
const DETAIL_SPLITTER = '[role="slider"][aria-label="Resize detail pane"]';
const GRAPH_VIEWPORT = ".virtual-list-viewport";
const GRAPH_CONTENT = ".virtual-list-content";
const GRAPH_ROW = "[data-original-index]";

export class RepoDriver {
	constructor(
		readonly path: string,
		private readonly menu: FakeMenu,
	) {}

	async open(path: string = this.path): Promise<void> {
		await this.pick(path);

		await waitFor("the repository's commits", () =>
			this.rows().length > 0 ? true : null,
		);
	}

	async pick(path: string = this.path): Promise<void> {
		const entry = await waitFor(`the recent entry for ${path}`, () =>
			recentEntry(path),
		);

		entry.click();
	}

	async close(): Promise<void> {
		const close = await waitFor("the tab's close control", () =>
			document.querySelector<HTMLButtonElement>('[aria-label="Close tab"]'),
		);
		close.click();

		await waitFor("the repository's commits to go", () =>
			this.rows().length === 0 ? true : null,
		);
	}

	async pressCommit(summary: string): Promise<void> {
		const row = await waitFor(`the ${summary} row`, () => commitRow(summary));

		row.click();
	}

	async selectCommit(summary: string): Promise<void> {
		const row = await waitFor(`the ${summary} row`, () => commitRow(summary));
		const expectedSha = row
			.querySelector<HTMLElement>(COMMIT_SHA)
			?.textContent?.trim();

		row.click();

		await waitFor(`the files ${summary} touched`, () =>
			document
				.querySelector<HTMLElement>(COMMIT_DETAIL_SHA)
				?.textContent?.trim() === expectedSha &&
			document.querySelector<HTMLElement>(FILE_ROW)
				? true
				: null,
		);
	}

	async selectStash(): Promise<void> {
		const cell = await waitFor("a stash in the graph", () =>
			firstMatching(COMMIT_SUMMARY, (text) => text.startsWith("WIP on ")),
		);
		const summary = cell.textContent?.trim() ?? "";

		found("the stash row", cell.closest<HTMLElement>(COMMIT_ROW)).click();

		await waitFor(`the files ${summary} touched`, () =>
			document
				.querySelector<HTMLElement>(COMMIT_DETAIL)
				?.textContent?.includes(summary) &&
			document.querySelector<HTMLElement>(FILE_ROW)
				? true
				: null,
		);
	}

	async selectCompare(
		baseSummary: string,
		targetSummary: string,
	): Promise<void> {
		await this.selectCommit(baseSummary);

		await this.pressToCompareWith(targetSummary);

		await waitFor("the compare panel's files", () =>
			document.querySelector<HTMLElement>('[data-testid="compare-header"]')
				? true
				: null,
		);
	}

	async pressToCompareWith(summary: string): Promise<void> {
		const row = await waitFor(`the ${summary} row`, () => commitRow(summary));

		row.dispatchEvent(
			new MouseEvent("click", { bubbles: true, ctrlKey: true }),
		);
	}

	pendingCommitSays(): string | null {
		return (
			document
				.querySelector('[data-testid="commit-detail-pending"] [role="status"]')
				?.textContent?.trim() ?? null
		);
	}

	selectedInShownGraph(): string | null {
		const row = document.querySelector<HTMLElement>(
			`${COMMIT_ROW}[aria-selected="true"]`,
		);
		if (row === null || !outsideInert(row)) return null;

		return row.querySelector(COMMIT_SUMMARY)?.textContent?.trim() ?? null;
	}

	showsAsSelected(summary: string): boolean {
		return commitRow(summary)?.getAttribute("aria-selected") === "true";
	}

	async readCommitBody(): Promise<void> {
		const prose = await waitFor("the selected commit's body", () =>
			document.querySelector<HTMLElement>(
				'[data-testid="commit-body"] [data-prose-block]',
			),
		);
		prose.dispatchEvent(
			new MouseEvent("pointerdown", { bubbles: true, cancelable: true }),
		);
		prose.click();
	}

	markedPassage(): string | null {
		return (
			document.querySelector('[aria-label="Commit message"] mark')
				?.textContent ?? null
		);
	}

	async toggleDetailPane(): Promise<void> {
		const splitter = await waitFor("the detail pane's splitter", () =>
			document.querySelector<HTMLElement>(DETAIL_SPLITTER),
		);
		const width = splitter.getAttribute("aria-valuenow");

		splitter.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
		);
		await waitFor("the detail pane to close or open", () =>
			splitter.getAttribute("aria-valuenow") === width ? null : true,
		);
	}

	async openCompareFile(path: string): Promise<void> {
		await this.clickFileRow(path, `the ${path} compare row`);
	}

	async openCommitFile(path: string): Promise<void> {
		await this.clickFileRow(path, `the ${path} row`);
	}

	private async clickFileRow(path: string, waitMessage: string): Promise<void> {
		const row = await waitFor(waitMessage, () => fileRowAt(FILE_ROW, path));

		row.click();
	}

	commitFiles(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(FILE_ROW);

		return Array.from(rows).map(textOf);
	}

	commitCommentBadge(summary: string): CommentBadge | null {
		return commentBadgeIn(commitRow(summary));
	}

	workingTreeCommentBadge(): CommentBadge | null {
		return commentBadgeIn(
			firstMatching(COMMIT_ROW, (text) => text.includes("// WIP")),
		);
	}

	commitFileCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(fileRowAt(FILE_ROW, path));
	}

	async contextMenu(summary: string): Promise<void> {
		const row = await waitFor(`the ${summary} row`, () => commitRow(summary));

		await openContextMenu(row, this.menu, summary);
	}

	selectedCommitSummary(): string | null {
		return (
			document
				.querySelector('[data-testid="commit-detail"] .summary')
				?.textContent?.trim() ?? null
		);
	}

	async followParent(): Promise<void> {
		const link = await waitFor(
			"the link to the commit's parent",
			() =>
				Array.from(
					document.querySelectorAll<HTMLElement>(
						'[data-testid="commit-detail"] [title^="Go to parent"]',
					),
				).find(outsideInert) ?? null,
		);
		link.click();
	}

	async stepToNewerCommit(): Promise<void> {
		const button = await waitFor("the newer commit in the pager", () =>
			document.querySelector<HTMLButtonElement>(
				'[aria-label="Go to newer commit"]:enabled',
			),
		);
		button.click();
	}

	async openFileMenuWithKey(key: "Shift+F10" | "ContextMenu"): Promise<void> {
		const list = await waitFor("the selected commit's file list", () =>
			document.querySelector<HTMLElement>(
				'[data-testid="commit-detail"] :is([role="tree"], [role="listbox"])',
			),
		);
		list.focus();
		list.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: key === "Shift+F10" ? "F10" : key,
				shiftKey: key === "Shift+F10",
				bubbles: true,
				cancelable: true,
			}),
		);

		await waitFor(
			"the focused file's context menu",
			() => this.menu.items().length > 0 || null,
		);
	}

	async commitFileContextMenu(path: string): Promise<void> {
		await this.fileRowContextMenu(path, `the ${path} row`);
	}

	async compareFileContextMenu(path: string): Promise<void> {
		await this.fileRowContextMenu(path, `the ${path} compare row`);
	}

	private async fileRowContextMenu(
		path: string,
		waitMessage: string,
	): Promise<void> {
		const row = await waitFor(waitMessage, () => fileRowAt(FILE_ROW, path));

		await openContextMenu(row, this.menu, path);
	}

	commitRows(): string[] {
		return this.rows().map((row) => row.textContent?.trim() ?? "");
	}

	showsWorkingTreeRow(): boolean {
		return (
			firstMatching(COMMIT_ROW, (text) => text.includes("// WIP")) !== null
		);
	}

	commitShas(): string[] {
		const shas = document.querySelectorAll<HTMLElement>(
			`${COMMIT_ROW} ${COMMIT_SHA}`,
		);

		return Array.from(shas).map((sha) => sha.textContent?.trim() ?? "");
	}

	refPills(): string[] {
		const labels = document.querySelectorAll<SVGElement>(REF_PILL);

		return Array.from(labels)
			.map((label) => label.textContent?.trim() ?? "")
			.filter((label) => !OVERFLOW_BADGE.test(label));
	}

	async hoverOverflowBadge(label: string): Promise<void> {
		const badge = await waitFor(`the overflow badge beside ${label}`, () =>
			overflowBadge(label),
		);

		badge.dispatchEvent(new MouseEvent("mouseenter"));

		await waitFor(`the refs folded beside ${label}`, () =>
			this.hoveredRefs()?.length ? true : null,
		);
	}

	leaveOverflowBadge(label: string): void {
		found(
			`the overflow badge beside ${label}`,
			overflowBadge(label),
		).dispatchEvent(new MouseEvent("mouseleave"));
	}

	enterHoveredRefs(): void {
		found(
			"the open list of refs",
			document.querySelector(HOVERED_REFS),
		).dispatchEvent(new MouseEvent("mouseenter"));
	}

	hoveredRefs(): string[] | null {
		const list = document.querySelector(HOVERED_REFS);
		if (!list) return null;

		return Array.from(list.querySelectorAll(HOVERED_REF)).map(
			(ref) => ref.textContent?.trim() ?? "",
		);
	}

	async pressRefPill(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		pill.focus();
	}

	pressHoveredRef(name: string): void {
		const refs = document.querySelectorAll<HTMLElement>(
			`${HOVERED_REFS} ${HOVERED_REF}`,
		);

		found(
			`${name} in the open list of refs`,
			Array.from(refs).find((ref) => ref.textContent?.trim() === name) ?? null,
		).focus();
	}

	async hoverRefPill(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		pill.dispatchEvent(new MouseEvent("mouseenter"));
	}

	commitListHasFocus(): boolean {
		return document.activeElement === document.querySelector(COMMIT_LIST);
	}

	async openRefPillMenu(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		await openContextMenu(pill, this.menu, `the ${label} pill`);
	}

	workingTreeFile(relativePath: string): string {
		return readFileSync(join(this.path, relativePath), "utf8");
	}

	workingTreeFileIfPresent(relativePath: string): string | null {
		try {
			return this.workingTreeFile(relativePath);
		} catch (e) {
			if ((e as NodeJS.ErrnoException).code === "ENOENT") return null;

			throw e;
		}
	}

	writeWorkingTreeFile(relativePath: string, content: string): void {
		writeFileSync(join(this.path, relativePath), content);
	}

	deleteWorkingTreeFile(relativePath: string): void {
		rmSync(join(this.path, relativePath));
	}

	/**
	 * Scrolls the graph to the end of the rows it has loaded and returns once the
	 * list is rendering them, which is the gesture that asks for the next page.
	 *
	 * Each attempt moves away from the tail first, so the assignment is a change
	 * the list can notice. Re-issuing a position it already holds produces no
	 * scroll it acts on.
	 */
	async scrollToTail(): Promise<void> {
		const viewport = await waitFor("the graph's scroll viewport", () =>
			document.querySelector<HTMLElement>(GRAPH_VIEWPORT),
		);

		// The list acts on a scroll a frame later, ignores one that moves less than
		// half a row, and right after mount is still settling its own scroll to
		// HEAD, which swallows the first gesture whole. So keep asking until the
		// window holds the deepest loaded row.
		//
		// That reading says the viewport arrived, not that a page followed, so a
		// stalled pager satisfies it and fails on the caller's assertion rather
		// than on this wait.
		await waitFor("the graph to render its deepest loaded row", () => {
			if (this.renderedEnd() >= this.loadedDepth()) return true;

			this.scrollTo(viewport, 0);
			this.scrollTo(viewport, this.contentHeight());

			return null;
		});
	}

	/**
	 * How many commit rows the graph has paged in, which is what paging deeper
	 * grows.
	 *
	 * Read from the scroll range the list sized itself to, divided by the height
	 * of a row. Neither the rendered rows nor their `data-original-index` can
	 * answer it: both describe the virtual list's window over the loaded rows,
	 * which stays small however deep the list goes, so a stalled pager and a
	 * working one look identical through them.
	 */
	loadedDepth(): number {
		const row = document.querySelector<HTMLElement>(GRAPH_ROW);
		const rowHeight = row?.getBoundingClientRect().height ?? 0;
		if (rowHeight <= 0) return 0;

		return Math.round(this.contentHeight() / rowHeight);
	}

	private scrollTo(viewport: HTMLElement, top: number): void {
		viewport.scrollTop = top;
		viewport.dispatchEvent(new Event("scroll"));
	}

	private renderedEnd(): number {
		const rows = document.querySelectorAll<HTMLElement>(GRAPH_ROW);

		let deepest = -1;
		for (const row of rows) {
			const index = Number.parseInt(row.dataset.originalIndex ?? "", 10);
			if (Number.isFinite(index) && index > deepest) deepest = index;
		}

		return deepest + 1;
	}

	/** How tall the list has made its content, which is the scroll range. jsdom
	 *  reports 0 for `scrollHeight`, so the list's own inline height is the only
	 *  reading of it available here. */
	private contentHeight(): number {
		const content = document.querySelector<HTMLElement>(GRAPH_CONTENT);
		const declared = Number.parseFloat(content?.style.height ?? "");

		return Number.isFinite(declared) ? declared : 0;
	}

	shaOf(summary: string): string {
		const at = this.commitRows().indexOf(summary);
		if (at === -1) throw new Error(`the graph is not showing ${summary}`);

		return this.commitShas()[at];
	}

	private rows(): HTMLElement[] {
		return Array.from(document.querySelectorAll<HTMLElement>(COMMIT_SUMMARY));
	}
}

function recentEntry(path: string): HTMLElement | null {
	return (
		Array.from(document.querySelectorAll<HTMLButtonElement>(RECENT_ENTRY)).find(
			(button) => button.title === path,
		) ?? null
	);
}

function commitRow(summary: string): HTMLElement | null {
	const cell = firstMatching(COMMIT_SUMMARY, (text) => text === summary);

	return cell?.closest<HTMLElement>(COMMIT_ROW) ?? null;
}

function found<T>(description: string, element: T | null): T {
	if (element === null) throw new Error(`${description} is not on screen`);

	return element;
}

function refHitArea(name: string): HTMLButtonElement | null {
	const areas = document.querySelectorAll<HTMLButtonElement>(REF_HIT_AREA);

	return (
		Array.from(areas).find(
			(area) => area.getAttribute("aria-label") === name,
		) ?? null
	);
}

function overflowBadge(label: string): HTMLButtonElement | null {
	const areas = document.querySelectorAll<HTMLButtonElement>(REF_HIT_AREA);

	return (
		Array.from(areas).find((area) =>
			area.getAttribute("aria-label")?.startsWith(`${label} and `),
		) ?? null
	);
}
