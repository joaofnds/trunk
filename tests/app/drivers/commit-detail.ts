import { insideInert } from "../../../src/__tests__/helpers/inert.js";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	fileRowAt,
	type MenuKey,
	openContextMenu,
	pressIconButton,
	pressMenuKey,
} from "./dom.js";

const FILE_ROW = '[data-testid="staging-file"]';
const LINE_COUNTS = '[data-testid="line-counts"]';
const DETAIL_SPLITTER = '[role="slider"][aria-label="Resize detail pane"]';

export class CommitDetailDriver {
	constructor(private readonly menu: FakeMenu) {}

	waitsFor(machine: string): boolean {
		return this.pendingSays()?.includes(machine) === true;
	}

	pendingSays(): string | null {
		return (
			document
				.querySelector('[data-testid="commit-detail-pending"] [role="status"]')
				?.textContent?.trim() ?? null
		);
	}

	async readBody(): Promise<void> {
		const prose = await waitFor("the selected commit's body", () =>
			document.querySelector<HTMLElement>(
				'[data-testid="commit-body"] [data-prose]',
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

	async toggle(): Promise<void> {
		const splitter = await waitFor("the detail pane's splitter", () =>
			document.querySelector<HTMLElement>(DETAIL_SPLITTER),
		);
		const width = splitter.getAttribute("aria-valuenow");

		splitter.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
		);
		await waitFor(
			"the detail pane to close or open",
			() => splitter.getAttribute("aria-valuenow") !== width,
		);
	}

	async openFile(path: string): Promise<void> {
		const row = await waitFor(`the ${path} row`, () =>
			fileRowAt(FILE_ROW, path),
		);

		row.click();
	}

	files(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(FILE_ROW);

		return Array.from(rows).map(textBesideLineCounts);
	}

	async linesChanged(path: string): Promise<string> {
		const counts = await waitFor(`the line counts of ${path}`, () =>
			fileRowAt(FILE_ROW, path)?.querySelector(LINE_COUNTS),
		);

		return textOf(counts);
	}

	fileCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(fileRowAt(FILE_ROW, path));
	}

	summary(): string | null {
		return (
			document
				.querySelector(
					'[data-testid="commit-detail"] [data-testid="commit-summary"]',
				)
				?.textContent?.trim() ?? null
		);
	}

	async followParent(): Promise<void> {
		const link = await waitFor("the link to the commit's parent", () =>
			Array.from(
				document.querySelectorAll<HTMLElement>(
					'[data-testid="commit-detail"] [data-tooltip^="Go to parent"]',
				),
			).find((link) => !insideInert(link)),
		);
		link.click();
	}

	async stepToNewer(): Promise<void> {
		await pressIconButton("Go to newer commit", document);
	}

	async openFileMenuWithKey(key: MenuKey): Promise<void> {
		const list = await waitFor("the selected commit's file list", () =>
			document.querySelector<HTMLElement>(
				'[data-testid="commit-detail"] :is([role="tree"], [role="listbox"])',
			),
		);
		pressMenuKey(list, key);

		await waitFor(
			"the focused file's context menu",
			() => this.menu.items().length > 0,
		);
	}

	async openFileMenu(path: string): Promise<void> {
		const row = await waitFor(`the ${path} row`, () =>
			fileRowAt(FILE_ROW, path),
		);

		await openContextMenu(row, this.menu, path);
	}
}

/** The counts arrive after the files, so a row's whole text depends on when it is read. */
function textBesideLineCounts(row: HTMLElement): string {
	const copy = document.importNode(row, true);
	copy.querySelector(LINE_COUNTS)?.remove();

	return textOf(copy);
}
