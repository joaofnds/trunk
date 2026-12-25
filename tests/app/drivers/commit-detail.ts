import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	fileRowAt,
	openContextMenu,
	outsideInert,
	textOf,
} from "./dom.js";

const FILE_ROW = '[data-testid="staging-file"]';
const DETAIL_SPLITTER = '[role="slider"][aria-label="Resize detail pane"]';

export class CommitDetailDriver {
	constructor(private readonly menu: FakeMenu) {}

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

	async toggle(): Promise<void> {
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

	async openFile(path: string): Promise<void> {
		const row = await waitFor(`the ${path} row`, () =>
			fileRowAt(FILE_ROW, path),
		);

		row.click();
	}

	files(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(FILE_ROW);

		return Array.from(rows).map(textOf);
	}

	fileCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(fileRowAt(FILE_ROW, path));
	}

	summary(): string | null {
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

	async stepToNewer(): Promise<void> {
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

	async openFileMenu(path: string): Promise<void> {
		const row = await waitFor(`the ${path} row`, () =>
			fileRowAt(FILE_ROW, path),
		);

		await openContextMenu(row, this.menu, path);
	}
}
