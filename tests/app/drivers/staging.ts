import {
	ADDED_LINE,
	CHANGED_WORD,
	DELETED_LINE,
	DIFF_LINE,
	HUNK_HEADER,
	LINE_CODE,
} from "../../../src/__tests__/helpers/diff-parts.js";
import { insideInert } from "../../../src/__tests__/helpers/inert.js";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { isEnabled } from "../../../src/drive-gestures.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	enabledIn,
	fileRowAt,
	firstMatching,
	hunkToolbars,
	openContextMenu,
	pressButton,
	pressIconButton,
	typeInto,
} from "./dom.js";

const COMMIT_ROW = '[data-testid="commit-row"]';
const STAGE_ALL = '[aria-label="Stage all changes"]';
const DISCARD_ALL = '[aria-label="Discard all changes"]';
const STAGE_FILE = '[aria-label="Stage file"]';
const SUBJECT = '[data-testid="commit-form-subject"]';
const SUBMIT = '[data-testid="commit-form-submit"]';
const WIP_PLACEHOLDER = "// WIP";
const REBASE_PROGRESS = "Rebasing commit";
const UNSTAGED_SECTION = '[data-testid="staging-unstaged-section"]';
const STAGED_SECTION = '[data-testid="staging-staged-section"]';
const CONFLICTED_SECTION = '[data-testid="staging-conflicted-section"]';
const FILE_ROW = '[data-testid="staging-file"]';
const STAGING_ACTION = `${HUNK_HEADER} button, [aria-label="File actions"] button`;
const HUNK_RANGE = `${HUNK_HEADER} [data-testid="hunk-range"]`;
const CODE = `${DIFF_LINE} ${LINE_CODE}`;
const ADDED_CODE = `${ADDED_LINE} ${LINE_CODE}`;
const DELETED_CODE = `${DELETED_LINE} ${LINE_CODE}`;
const GRIP = "[data-gutter-grip]";
const TREE_ROW = '[role="treeitem"]';
const TREE_VIEW = '[aria-label="Tree view"]';
const STAGE_HUNK = "Stage hunk";
const DISCARD_LINES = "Discard lines";
const STAGE_LINES = "Stage lines";
const UNSTAGE_LINES = "Unstage lines";
const MARK_ALL_RESOLVED = "Mark All Resolved";
const CONTINUE_REBASE = "Continue Rebase";
const ABORT_REBASE = "Abort";
const NO_BRANCH = "no branch";
const BRANCH_NAME = "#input-dialog-name";

export class StagingDriver {
	constructor(private readonly menu: FakeMenu) {}

	async createBranchWhereNoneIs(name: string): Promise<void> {
		await pressButton(NO_BRANCH);

		const input = await waitFor("the branch name field", () =>
			document.querySelector<HTMLInputElement>(BRANCH_NAME),
		);
		typeInto(input, name);
		input.form?.requestSubmit();
	}

	async open(): Promise<void> {
		const row = await waitFor("the working-tree row", workingTreeRow);

		row.click();
	}

	/** The button clears itself when the unstaged section empties, and waiting
	 *  for that is the difference between a commit that carries the change and
	 *  one that races the staging call. */
	async stageEverything(): Promise<void> {
		const button = await waitFor("the stage-all button", stageAllButton);

		button.click();

		await waitFor("an empty unstaged section", () => !stageAllButton());
	}

	async discardEverything(): Promise<void> {
		const button = await waitFor("the discard-all button", () =>
			document.querySelector<HTMLElement>(DISCARD_ALL),
		);

		button.click();
	}

	async openFile(path: string): Promise<void> {
		const row = await waitFor(`the unstaged ${path} row`, () =>
			fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path),
		);

		row.click();
	}

	async stageFile(path: string): Promise<void> {
		const row = await waitFor(`the unstaged ${path} row`, () =>
			fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path),
		);

		const button = await waitFor(`the stage action on ${path}`, () =>
			stageActionBeside(row),
		);
		button.click();

		await waitFor(`${path} in the staged section`, () =>
			fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path),
		);
	}

	async openStagedFile(path: string): Promise<void> {
		const row = await waitFor(`the staged ${path} row`, () =>
			fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path),
		);

		row.click();
	}

	async unstagedFileContextMenu(path: string): Promise<void> {
		const row = await waitFor(`the unstaged ${path} row`, () =>
			fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path),
		);

		await openContextMenu(row, this.menu, path);
	}

	async stagedFileContextMenu(path: string): Promise<void> {
		const row = await waitFor(`the staged ${path} row`, () =>
			fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path),
		);

		await openContextMenu(row, this.menu, path);
	}

	async conflictedFileContextMenu(path: string): Promise<void> {
		const row = await waitFor(`the conflicted ${path} row`, () =>
			fileRowAt(`${CONFLICTED_SECTION} ${FILE_ROW}`, path),
		);

		await openContextMenu(row, this.menu, path);
	}

	async openConflictedFile(path: string): Promise<void> {
		const row = await waitFor(`the conflicted ${path} row`, () =>
			fileRowAt(`${CONFLICTED_SECTION} ${FILE_ROW}`, path),
		);

		row.click();
	}

	hunkHeaders(): string[] {
		const headers = document.querySelectorAll<HTMLElement>(HUNK_RANGE);

		return Array.from(headers).map(
			(header) => header.textContent?.trim() ?? "",
		);
	}

	hiddenWhitespaceIn(path: string): string | null {
		const row = fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path);

		return row?.querySelector('[role="img"]')?.ariaLabel ?? null;
	}

	unstagedFiles(): string[] {
		return filesIn(UNSTAGED_SECTION);
	}

	stagedFiles(): string[] {
		return filesIn(STAGED_SECTION);
	}

	async switchToTreeView(): Promise<void> {
		const control = await waitFor("the tree-view control", () =>
			document.querySelector<HTMLButtonElement>(TREE_VIEW),
		);
		control.click();
		await waitFor("a staging tree row", () => document.querySelector(TREE_ROW));
	}

	async collapseDirectories(): Promise<void> {
		await pressIconButton("Collapse all directories", document);
	}

	unstagedDirectoryCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(
			firstMatching(`${UNSTAGED_SECTION} ${TREE_ROW}`, (text) =>
				text.includes(path),
			),
		);
	}

	stagedFileCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path));
	}

	addedLines(): string[] {
		return contentsOf(ADDED_CODE);
	}

	removedLines(): string[] {
		return contentsOf(DELETED_CODE);
	}

	emphasizedRemoved(): string[] {
		return contentsOf(`${DELETED_CODE} ${CHANGED_WORD}`);
	}

	emphasizedAdded(): string[] {
		return contentsOf(`${ADDED_CODE} ${CHANGED_WORD}`);
	}

	async stageHunk(ordinal: number): Promise<void> {
		const button = await waitFor(`${STAGE_HUNK} on hunk ${ordinal}`, () =>
			enabledIn(hunkToolbars()[ordinal], STAGE_HUNK),
		);

		button.click();
	}

	async selectLines(first: string, last: string): Promise<void> {
		const from = await waitFor(`the grip on ${first}`, () => grip(first));
		const to = await waitFor(`the grip on ${last}`, () => grip(last));

		from.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		to.dispatchEvent(
			new MouseEvent("mousedown", { bubbles: true, shiftKey: true }),
		);
	}

	async dragLines(first: string, ...rest: readonly string[]): Promise<void> {
		const from = await waitFor(`the grip on ${first}`, () => grip(first));

		from.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		for (const content of rest) movePointerOnto(content, HELD);
	}

	hoverLine(content: string): void {
		movePointerOnto(content, RELEASED);
	}

	lineActions(): string[] {
		return hunkToolbars().flatMap((toolbar) =>
			Array.from(toolbar.querySelectorAll("button"))
				.map((action) => action.getAttribute("aria-label") ?? "")
				.filter((label) =>
					/^(Discard|Stage|Unstage) lines \(\d+\)$/.test(label),
				),
		);
	}

	stagingActions(): string[] {
		return Array.from(document.querySelectorAll(STAGING_ACTION))
			.filter((action) => !insideInert(action))
			.map((action) => action.getAttribute("aria-label") ?? "")
			.filter((label) => /^(Discard|Stage|Unstage) /.test(label));
	}

	async discardSelectedLines(): Promise<void> {
		const button = await waitFor(`${DISCARD_LINES} on the selection`, () =>
			offeredAnywhere(DISCARD_LINES),
		);

		button.click();
	}

	async stageSelectedLines(): Promise<void> {
		const button = await waitFor(`${STAGE_LINES} on the selection`, () =>
			offeredAnywhere(STAGE_LINES),
		);

		button.click();
	}

	async unstageSelectedLines(): Promise<void> {
		const button = await waitFor(`${UNSTAGE_LINES} on the selection`, () =>
			offeredAnywhere(UNSTAGE_LINES),
		);

		button.click();
	}

	banner(): string[] | null {
		const panel = firstMatching("div", (text) =>
			text.startsWith(REBASE_PROGRESS),
		);
		if (!panel) return null;

		return Array.from(panel.querySelectorAll("button")).map(
			(action) => action.textContent?.trim() ?? "",
		);
	}

	async markAllResolved(): Promise<void> {
		await pressButton(MARK_ALL_RESOLVED);
	}

	async continueRebase(): Promise<void> {
		await pressButton(CONTINUE_REBASE);
	}

	async abortRebase(): Promise<void> {
		await pressButton(ABORT_REBASE);
	}

	async amendKeepingMessage(): Promise<void> {
		const tab = await waitFor("the Amend tab", () =>
			Array.from(document.querySelectorAll<HTMLElement>('[role="tab"]')).find(
				(candidate) => candidate.textContent?.trim() === "Amend",
			),
		);
		tab.click();
		await waitFor(
			"HEAD's message in the subject field",
			() =>
				(document.querySelector<HTMLInputElement>(SUBJECT)?.value ?? "") !== "",
		);

		const submit = await waitFor("an enabled amend button", () => {
			const button = document.querySelector<HTMLButtonElement>(SUBMIT);
			return button && isEnabled(button) ? button : null;
		});
		submit.click();
	}

	async commit(subject: string): Promise<void> {
		const field = await waitFor("the commit subject field", () =>
			document.querySelector<HTMLInputElement>(SUBJECT),
		);
		typeInto(field, subject);

		const submit = await waitFor("an enabled commit button", () => {
			const button = document.querySelector<HTMLButtonElement>(SUBMIT);
			return button && isEnabled(button) ? button : null;
		});
		submit.click();
	}
}

function contentsOf(selector: string): string[] {
	const rows = document.querySelectorAll<HTMLElement>(selector);

	return Array.from(rows).map((row) => row.textContent?.trim() ?? "");
}

function filesIn(section: string): string[] {
	const rows = document.querySelectorAll<HTMLElement>(`${section} ${FILE_ROW}`);

	return Array.from(rows).map(textOf);
}

function offeredAnywhere(label: string): HTMLButtonElement | null {
	for (const toolbar of hunkToolbars()) {
		const action = enabledIn(toolbar, label);
		if (action) return action;
	}

	return null;
}

const HELD = 1;
const RELEASED = 0;

function movePointerOnto(content: string, buttons: number): void {
	const cell = firstMatching(CODE, (text) => text === content);
	if (!cell) throw new Error(`no diff line reads ${content}`);

	cell.dispatchEvent(new MouseEvent("mouseover", { bubbles: true, buttons }));
}

function grip(content: string): HTMLElement | null {
	const cell = firstMatching(CODE, (text) => text === content);

	return cell?.closest(DIFF_LINE)?.querySelector<HTMLElement>(GRIP) ?? null;
}

function stageActionBeside(row: HTMLElement): HTMLButtonElement | null {
	return (
		row.parentElement?.querySelector<HTMLButtonElement>(STAGE_FILE) ?? null
	);
}

function stageAllButton(): HTMLElement | null {
	return document.querySelector<HTMLElement>(STAGE_ALL);
}

function workingTreeRow(): HTMLElement | null {
	return firstMatching(COMMIT_ROW, (text) => text.includes(WIP_PLACEHOLDER));
}
