import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	fileRowAt,
	firstMatching,
	openContextMenu,
	outsideInert,
	pressButton,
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
const FILE_ROW = '[data-testid="staging-file"]';
const HUNK_TOOLBAR = ".hunk-toolbar";
const STAGING_ACTION = `${HUNK_TOOLBAR} button, .file-actions button`;
const HUNK_HEADER = `${HUNK_TOOLBAR} .hunk-header-text`;
const DIFF_LINE = ".diff-line";
const LINE_CONTENT = ".diff-line-content";
const ADDED_LINE = `.diff-line-add ${LINE_CONTENT}`;
const REMOVED_LINE = `.diff-line-delete ${LINE_CONTENT}`;
const GRIP = "[data-gutter-grip]";
const TREE_ROW = '[role="treeitem"]';
const TREE_VIEW = '[aria-label="Switch to tree view"]';
const STAGE_HUNK = "Stage Hunk";
const DISCARD_LINES = "Discard Lines";
const STAGE_LINES = "Stage Lines";
const UNSTAGE_LINES = "Unstage Lines";
const MARK_ALL_RESOLVED = "Mark All Resolved";
const CONTINUE_REBASE = "Continue Rebase";
const ABORT_REBASE = "Abort";

/** The working-tree view: what the graph's top row opens onto, and the commit
 *  the user builds there. */
export class StagingDriver {
	constructor(private readonly menu: FakeMenu) {}

	async open(): Promise<void> {
		const row = await waitFor("the working-tree row", workingTreeRow);

		row.click();
	}

	/**
	 * Returns once nothing is left unstaged. The button clears itself when the
	 * unstaged section empties, and waiting for that is the difference between a
	 * commit that carries the change and one that races the staging call.
	 */
	async stageEverything(): Promise<void> {
		const button = await waitFor("the stage-all button", stageAllButton);

		button.click();

		await waitFor("an empty unstaged section", () =>
			stageAllButton() ? null : true,
		);
	}

	/** Discards every unstaged change. The confirmation goes to the dialog Fake,
	 *  which dismisses unless the test has said otherwise. */
	async discardEverything(): Promise<void> {
		const button = await waitFor("the discard-all button", () =>
			document.querySelector<HTMLElement>(DISCARD_ALL),
		);

		button.click();
	}

	/** Opens the unstaged file's diff in the center pane. */
	async openFile(path: string): Promise<void> {
		const row = await waitFor(`the unstaged ${path} row`, () =>
			fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path),
		);

		row.click();
	}

	/** Stages one file with its row's + action, which is painted only on hover.
	 *  Returns once the file has crossed into the staged section. */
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

	/** Opens the staged file's diff in the center pane. */
	async openStagedFile(path: string): Promise<void> {
		const row = await waitFor(`the staged ${path} row`, () =>
			fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path),
		);

		row.click();
	}

	/** Right-clicks an unstaged file, returning once the menu it opens is on
	 *  screen. */
	async unstagedFileContextMenu(path: string): Promise<void> {
		const row = await waitFor(`the unstaged ${path} row`, () =>
			fileRowAt(`${UNSTAGED_SECTION} ${FILE_ROW}`, path),
		);

		await openContextMenu(row, this.menu, path);
	}

	/** Right-clicks a staged file, returning once the menu it opens is on screen. */
	async stagedFileContextMenu(path: string): Promise<void> {
		const row = await waitFor(`the staged ${path} row`, () =>
			fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path),
		);

		await openContextMenu(row, this.menu, path);
	}

	/** Opens a conflicted file, the click that mounts the merge editor. The
	 *  unstaged section is hidden during an operation, so the bare row lookup
	 *  cannot land on the wrong section. */
	async openConflictedFile(path: string): Promise<void> {
		const row = await waitFor(`the conflicted ${path} row`, () =>
			fileRowAt(FILE_ROW, path),
		);

		row.click();
	}

	/** The `@@` header of each hunk the diff pane is showing, topmost first. */
	hunkHeaders(): string[] {
		const headers = document.querySelectorAll<HTMLElement>(HUNK_HEADER);

		return [...headers].map((header) => header.textContent?.trim() ?? "");
	}

	/** The files the panel is showing as unstaged, topmost first. */
	unstagedFiles(): string[] {
		return filesIn(UNSTAGED_SECTION);
	}

	/** The files the panel is showing as staged, topmost first. */
	stagedFiles(): string[] {
		return filesIn(STAGED_SECTION);
	}

	/** Switches the staging lists to tree view. */
	async switchToTreeView(): Promise<void> {
		const control = await waitFor("the tree-view control", () =>
			document.querySelector<HTMLButtonElement>(TREE_VIEW),
		);
		control.click();
		await waitFor("a staging tree row", () => document.querySelector(TREE_ROW));
	}

	/** Folds the staged and unstaged directories to show their aggregate badges. */
	async collapseDirectories(): Promise<void> {
		const control = await waitFor("the collapse-all control", () =>
			document.querySelector<HTMLButtonElement>(
				'[aria-label="Collapse all directories"]:enabled',
			),
		);
		control.click();
	}

	/** The aggregate review count pill on one unstaged directory. */
	unstagedDirectoryCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(
			firstMatching(`${UNSTAGED_SECTION} ${TREE_ROW}`, (text) =>
				text.includes(path),
			),
		);
	}

	/** The review count pill on one staged file. */
	stagedFileCommentBadge(path: string): CommentBadge | null {
		return commentBadgeIn(fileRowAt(`${STAGED_SECTION} ${FILE_ROW}`, path));
	}

	/** The content of every added row in the diff pane, topmost first. */
	addedLines(): string[] {
		return contentsOf(ADDED_LINE);
	}

	/** The content of every removed row in the diff pane, topmost first. */
	removedLines(): string[] {
		return contentsOf(REMOVED_LINE);
	}

	/** The word-emphasized text on removed rows, topmost first. */
	emphasizedRemoved(): string[] {
		return contentsOf(`${REMOVED_LINE} .word-delete`);
	}

	/** The word-emphasized text on added rows, topmost first. */
	emphasizedAdded(): string[] {
		return contentsOf(`${ADDED_LINE} .word-add`);
	}

	/** Stages the hunk at `ordinal`, topmost first. */
	async stageHunk(ordinal: number): Promise<void> {
		const button = await waitFor(`${STAGE_HUNK} on hunk ${ordinal}`, () =>
			enabledIn(toolbars()[ordinal], STAGE_HUNK),
		);

		button.click();
	}

	/** Selects every row from the one reading `first` to the one reading `last`,
	 *  the shift-click a user makes on the gutter. */
	async selectLines(first: string, last: string): Promise<void> {
		const from = await waitFor(`the grip on ${first}`, () => grip(first));
		const to = await waitFor(`the grip on ${last}`, () => grip(last));

		from.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		to.dispatchEvent(
			new MouseEvent("mousedown", { bubbles: true, shiftKey: true }),
		);
	}

	/** Presses the gutter of the row reading `first` and, the button held, moves
	 *  the pointer over each of `rest` in turn. The button is never released. */
	async dragLines(first: string, ...rest: string[]): Promise<void> {
		const from = await waitFor(`the grip on ${first}`, () => grip(first));

		from.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		for (const content of rest) movePointerOnto(content, HELD);
	}

	/** Moves the pointer onto the row reading `content` with no button held. */
	hoverLine(content: string): void {
		movePointerOnto(content, RELEASED);
	}

	/** The actions that change the selected lines, by accessible name. */
	lineActions(): string[] {
		return toolbars().flatMap((toolbar) =>
			[...toolbar.querySelectorAll("button")]
				.map((action) => action.getAttribute("aria-label") ?? "")
				.filter((label) =>
					/^(Discard|Stage|Unstage) Lines \(\d+\)$/.test(label),
				),
		);
	}

	/** The staging actions the diff on screen offers, on its hunks and on its
	 *  file, by accessible name, leaving out a diff mounted out of reach under
	 *  another. */
	stagingActions(): string[] {
		return [...document.querySelectorAll(STAGING_ACTION)]
			.filter(outsideInert)
			.map((action) => action.getAttribute("aria-label") ?? "")
			.filter((label) => /^(Discard|Stage|Unstage) /.test(label));
	}

	/** Discards the selected lines. The confirmation goes to the dialog Fake,
	 *  which dismisses unless the test has said otherwise. */
	async discardSelectedLines(): Promise<void> {
		const button = await waitFor(`${DISCARD_LINES} on the selection`, () =>
			offeredAnywhere(DISCARD_LINES),
		);

		button.click();
	}

	/** Stages the selected lines. */
	async stageSelectedLines(): Promise<void> {
		const button = await waitFor(`${STAGE_LINES} on the selection`, () =>
			offeredAnywhere(STAGE_LINES),
		);

		button.click();
	}

	/** Unstages the selected lines. */
	async unstageSelectedLines(): Promise<void> {
		const button = await waitFor(`${UNSTAGE_LINES} on the selection`, () =>
			offeredAnywhere(UNSTAGE_LINES),
		);

		button.click();
	}

	/** What the rebase banner is offering the user, or null while the panel is
	 *  showing no operation in progress. */
	banner(): string[] | null {
		const panel = firstMatching("div", (text) =>
			text.startsWith(REBASE_PROGRESS),
		);
		if (!panel) return null;

		return [...panel.querySelectorAll("button")].map(
			(action) => action.textContent?.trim() ?? "",
		);
	}

	/** Marks every conflicted file resolved, the button on the conflicted
	 *  section's header. */
	async markAllResolved(): Promise<void> {
		await pressButton(MARK_ALL_RESOLVED);
	}

	/** Continues the stopped rebase. The button holds itself disabled while
	 *  anything is still conflicted, so waiting for it is the resolve gate. */
	async continueRebase(): Promise<void> {
		await pressButton(CONTINUE_REBASE);
	}

	/** Abandons the stopped rebase. The confirmation goes to the dialog Fake,
	 *  which dismisses unless the test has said otherwise. */
	async abortRebase(): Promise<void> {
		await pressButton(ABORT_REBASE);
	}

	/** Amends HEAD with what is staged, leaving the message the form shows for
	 *  it as it is. */
	async amendKeepingMessage(): Promise<void> {
		const tab = await waitFor(
			"the Amend tab",
			() =>
				[...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(
					(candidate) => candidate.textContent?.trim() === "Amend",
				) ?? null,
		);
		tab.click();
		await waitFor("HEAD's message in the subject field", () =>
			document.querySelector<HTMLInputElement>(SUBJECT)?.value ? true : null,
		);

		const submit = await waitFor("an enabled amend button", () => {
			const button = document.querySelector<HTMLButtonElement>(SUBMIT);
			return button && !button.disabled ? button : null;
		});
		submit.click();
	}

	async commit(subject: string): Promise<void> {
		const field = await waitFor("the commit subject field", () =>
			document.querySelector<HTMLInputElement>(SUBJECT),
		);
		field.value = subject;
		field.dispatchEvent(new Event("input", { bubbles: true }));

		const submit = await waitFor("an enabled commit button", () => {
			const button = document.querySelector<HTMLButtonElement>(SUBMIT);
			return button && !button.disabled ? button : null;
		});
		submit.click();
	}
}

function contentsOf(selector: string): string[] {
	const rows = document.querySelectorAll<HTMLElement>(selector);

	return [...rows].map((row) => row.textContent?.trim() ?? "");
}

/**
 * A row reads as its badge letter and path separated by single spaces. The
 * markup nests those in their own elements — a renamed row holds two paths and
 * an arrow — so runs of layout whitespace collapse to one, leaving the driver
 * describing what a user sees rather than how the row is built.
 */
function filesIn(section: string): string[] {
	const rows = document.querySelectorAll<HTMLElement>(`${section} ${FILE_ROW}`);

	return [...rows].map((row) =>
		(row.textContent ?? "").replace(/\s+/g, " ").trim(),
	);
}

function toolbars(): HTMLElement[] {
	return [...document.querySelectorAll<HTMLElement>(HUNK_TOOLBAR)];
}

/**
 * The toolbar's action, or null while it is disabled. A staging action under way
 * disables every staging button for the length of a call, and jsdom dispatches
 * no click on a disabled button: a gesture issued early does nothing, quietly.
 */
function enabledIn(
	toolbar: HTMLElement | undefined,
	label: string,
): HTMLButtonElement | null {
	if (!toolbar) return null;

	const action = [...toolbar.querySelectorAll("button")].find((button) =>
		button.getAttribute("aria-label")?.startsWith(label),
	);

	return action && !action.disabled ? action : null;
}

/** The action wherever a toolbar is offering it. A line selection lives in one
 *  hunk, so the toolbar carrying the action is the one holding the selection. */
function offeredAnywhere(label: string): HTMLButtonElement | null {
	for (const toolbar of toolbars()) {
		const action = enabledIn(toolbar, label);
		if (action) return action;
	}

	return null;
}

const HELD = 1;
const RELEASED = 0;

/** What a drag follows as the pointer crosses onto a row: the mouseover a
 *  webview dispatches on the element under it. */
function movePointerOnto(content: string, buttons: number): void {
	const cell = firstMatching(LINE_CONTENT, (text) => text === content);
	if (!cell) throw new Error(`no diff line reads ${content}`);

	cell.dispatchEvent(new MouseEvent("mouseover", { bubbles: true, buttons }));
}

function grip(content: string): HTMLElement | null {
	const cell = firstMatching(LINE_CONTENT, (text) => text === content);

	return cell?.closest(DIFF_LINE)?.querySelector<HTMLElement>(GRIP) ?? null;
}

/** A row's action sits beside its button, never inside it. */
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
