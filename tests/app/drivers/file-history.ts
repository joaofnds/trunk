import { selectText } from "../../../src/__tests__/helpers/selected-code.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { openContextMenu, outsideInert } from "./dom.js";

const PANEL =
	'section:is([aria-label="File history"], [aria-label="Line history"], [aria-label="Character history"])';
const CHANGE = `${PANEL} [role="option"]`;
const STATUS = `${PANEL} [role="status"]`;
const SUMMARY = '[data-testid="file-change-summary"]';
const EVENT = '[data-testid="file-change-event"]';
const BACK_TO_DIFF = 'button[aria-label="Back to diff"]';
const FROM_DIFF = 'button[aria-label="File history"]';
const DIFF_PATH = '[data-testid="diff-path"]';
const UNLISTED_STEP = '[data-testid="unlisted-step"]';
const CREDIT_TEXT = '[data-testid="credit-text"]';
const CREDIT_BY = '[data-testid="credit-by"]';
const CREDIT_SHA = '[data-testid="credit-sha"]';
const SHOW_IN_GRAPH =
	'section[aria-label^="Commit "] button[title="Show in graph"]';
const NEW_SIDE_LINE = ".diff-line:not(.diff-line-delete) .diff-line-content";
const LINE = ".diff-line";
const LINE_CODE = ".diff-line-content";
const GRIP = "[data-gutter-grip]";
const CHANGED_FILES = 'fieldset[aria-label="Changed files"]';
const FIND_CHANGED_FILE = 'button[aria-haspopup="dialog"]';
const CHANGED_FILE_SEARCH = '[aria-label="Find a file this commit changed"]';
const FIND_VERSION = `${PANEL} button[aria-label="Find a version"]`;
const VERSION_SEARCH = '[aria-label="Search subjects, authors or SHA"]';
const BEFORE_CHANGE = 'button[aria-label="Show the file before this change"]';
const CREDIT = ".row-credit";
const BACK = `${PANEL} button[aria-label="Back"]`;
const FIND_TRACKED_FILE =
	'[aria-label="Find a tracked file to see its history"]';
const COMMIT_PANE = '[data-testid="commit-detail"]';
const COMMIT_PANE_SUMMARY = `${COMMIT_PANE} .summary`;
const COMMIT_PANE_FILE = `${COMMIT_PANE} [data-testid="staging-file"]`;
const LAST_CHANGE = 'button[aria-label^="Show where this line last changed"]';
const TRACKED_FILE = '[aria-label="Tracked files"] [role="option"]';

/** One change the file history lists: its commit's subject, what it did to
 *  the file beyond its text, or null where it only edited the text, and the
 *  path the file had there, which the row shows on hover. */
export interface ListedChange {
	summary: string;
	event: string | null;
	path: string | null;
}

/** A run of the characters a history traces, and what last changed it: a
 *  commit's short SHA, or the name of what holds a change no commit does. */
export interface TracedRun {
	text: string;
	by: string;
}

/** A version of the file: the path it had in that commit, and every line it
 *  held there, unchanged and added, topmost first. */
export interface ShownVersion {
	path: string;
	lines: string[];
}

/** The commit a version comes from, as the commit pane shows it: its subject
 *  and the paths of the files it changed, in the order the pane lists them. */
export interface ShownCommit {
	summary: string;
	files: string[];
}

/**
 * The history of a file, its lines or its characters, and the versions it
 * opens. A version covers the diff the reader came from, which stays mounted
 * and inert beneath it, so every read here skips what an inert region holds.
 */
export class FileHistoryDriver {
	constructor(private readonly menu: FakeMenu) {}

	/** The changes the history lists, newest first, once it has read them. */
	async changes(): Promise<ListedChange[]> {
		const rows = await waitFor("the file's history", () => {
			const listed = shown<HTMLElement>(CHANGE);
			return listed.length > 0 ? listed : null;
		});

		return rows.map((row) => ({
			summary: textOf(row.querySelector(SUMMARY)) ?? "",
			event: textOf(row.querySelector(EVENT)),
			path: row.title.split("\n").at(-1) ?? null,
		}));
	}

	/** Types `query` into the open file finder and picks the one tracked file
	 *  it narrows the list to. */
	async findFile(query: string): Promise<void> {
		const field = await waitFor("the file history finder", () =>
			document.querySelector<HTMLInputElement>(FIND_TRACKED_FILE),
		);
		field.value = query;
		field.dispatchEvent(new Event("input", { bubbles: true }));
		const row = await waitFor(`the one file ${query} names`, () => {
			const rows = document.querySelectorAll<HTMLButtonElement>(TRACKED_FILE);
			return rows.length === 1 && !rows[0].disabled ? rows[0] : null;
		});

		row.click();
	}

	/** Whether the file finder that leads to a file's history is open. */
	finderOpen(): boolean {
		return document.querySelector(FIND_TRACKED_FILE) !== null;
	}

	/** Presses the listed change whose commit has this subject. */
	async choose(summary: string): Promise<void> {
		const row = await waitFor(
			`the ${summary} change`,
			() =>
				shown<HTMLElement>(CHANGE).find(
					(candidate) => textOf(candidate.querySelector(SUMMARY)) === summary,
				) ?? null,
		);

		row.click();
	}

	/** Right-clicks the listed change whose commit has this subject, returning
	 *  once the menu it opens is on screen. */
	async contextMenu(summary: string): Promise<void> {
		const row = await waitFor(
			`the ${summary} change`,
			() =>
				shown<HTMLElement>(CHANGE).find(
					(candidate) => textOf(candidate.querySelector(SUMMARY)) === summary,
				) ?? null,
		);

		await openContextMenu(row, this.menu, summary);
	}

	/** The version on screen, once its lines are read. */
	async version(): Promise<ShownVersion> {
		return waitFor("a version of the file", () => {
			const path = this.shownPath();
			const lines = shown(NEW_SIDE_LINE).map((line) => textOf(line) ?? "");
			const open = shown(BACK_TO_DIFF).length > 0;

			return open && path !== null && lines.length > 0 ? { path, lines } : null;
		});
	}

	/** Presses the line that reads `text` in the diff or version on screen,
	 *  then the way its credit offers to the file before the change that wrote
	 *  it, and waits until a version of the file at `path` shows. */
	async showBeforeChangeOf(text: string, path: string): Promise<void> {
		const line = await waitFor(
			`the line ${text}`,
			() =>
				shown<HTMLElement>(NEW_SIDE_LINE).find(
					(candidate) => textOf(candidate) === text,
				) ?? null,
		);
		line.click();
		const before = await waitFor(
			"the way to the file before the change",
			() => shown<HTMLButtonElement>(BEFORE_CHANGE)[0] ?? null,
		);

		before.click();
		await waitFor(`a version of ${path}`, () =>
			shown(BACK_TO_DIFF).length > 0 && this.shownPath() === path ? true : null,
		);
	}

	/** Waits until the history lists the file at `path` and shows a version
	 *  of it. */
	async listsHistoryOf(path: string): Promise<void> {
		await waitFor(`the history of ${path}`, () =>
			shown(`${PANEL} [aria-label="Versions of ${path}"]`).length > 0 &&
			this.shownPath() === path
				? true
				: null,
		);
	}

	/** Presses the line that reads `text` in the diff on screen, then the
	 *  name its credit gives, and waits until a version of the file at `path`
	 *  shows. */
	async showLastChangeOf(text: string, path: string): Promise<void> {
		const line = await waitFor(
			`the line ${text}`,
			() =>
				shown<HTMLElement>(NEW_SIDE_LINE).find(
					(candidate) => textOf(candidate) === text,
				) ?? null,
		);
		line.click();
		const row = line.closest(LINE);
		const credit = await waitFor(
			`the credit of ${text}`,
			() => row?.querySelector<HTMLButtonElement>(LAST_CHANGE) ?? null,
		);

		credit.click();
		await waitFor(`a version of ${path}`, () =>
			shown(BACK_TO_DIFF).length > 0 && this.shownPath() === path ? true : null,
		);
	}

	/** The commit the version on screen comes from, once the commit pane
	 *  shows it with its files. */
	async versionCommit(): Promise<ShownCommit> {
		return waitFor("the version's commit", () => {
			if (shown(BACK_TO_DIFF).length === 0) return null;

			const summary = textOf(shown(COMMIT_PANE_SUMMARY)[0] ?? null);
			const files = shown<HTMLElement>(COMMIT_PANE_FILE).map(
				(row) => row.dataset.path ?? "",
			);
			return summary && files.length > 0 ? { summary, files } : null;
		});
	}

	/** Right-clicks the file at `path` in the commit pane beside the version
	 *  on screen, returning once the menu it opens is on screen. */
	async changedFileMenu(path: string): Promise<void> {
		const row = await waitFor(
			`${path} in the version's commit`,
			() =>
				shown<HTMLElement>(
					`${COMMIT_PANE_FILE}[data-path="${CSS.escape(path)}"]`,
				)[0] ?? null,
		);

		await openContextMenu(row, this.menu, path);
	}

	/** Presses the line that reads `text` in the diff on screen, and returns
	 *  the credit it shows once read: who last changed the line and when, or
	 *  what holds a change no commit does. */
	async creditOf(text: string): Promise<string> {
		const line = await waitFor(
			`the line ${text}`,
			() =>
				shown<HTMLElement>(NEW_SIDE_LINE).find(
					(candidate) => textOf(candidate) === text,
				) ?? null,
		);

		line.click();

		// The credit sits in the row it names, so a credit still on the row
		// selected before is never read as this one's.
		const row = line.closest(LINE);
		return await waitFor(`the credit of ${text}`, () => {
			const credit = textOf(row?.querySelector<HTMLElement>(CREDIT) ?? null);
			return credit ? credit : null;
		});
	}

	/** Selects the line that reads `text` in the diff on screen from its
	 *  gutter, then presses the history its selection offers. */
	async historyOfLine(text: string): Promise<void> {
		const grip = await waitFor(
			`the gutter of ${text}`,
			() =>
				shown<HTMLElement>(LINE)
					.find((line) => textOf(line.querySelector(LINE_CODE)) === text)
					?.querySelector<HTMLElement>(GRIP) ?? null,
		);
		grip.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		grip.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
		const history = await waitFor(
			"the selection's Line history",
			() =>
				shown<HTMLButtonElement>("button").find(
					(button) => textOf(button) === "Line history",
				) ?? null,
		);

		history.click();
	}

	/** Selects `from` to `to` of the line that reads `text` in the diff on
	 *  screen, then presses the history of characters its selection offers. */
	async historyOfCharacters(
		text: string,
		{ from, to }: { from: number; to: number },
	): Promise<void> {
		const code = await waitFor(
			`the line ${text}`,
			() =>
				shown<HTMLElement>(NEW_SIDE_LINE).find(
					(candidate) => textOf(candidate) === text,
				) ?? null,
		);
		selectText(code, { from, to });
		const row = code.closest(LINE);
		const history = await waitFor(
			"the selection's Character history",
			() =>
				[...(row?.querySelectorAll<HTMLButtonElement>("button") ?? [])].find(
					(button) => textOf(button) === "Character history",
				) ?? null,
		);

		history.click();
	}

	/** The runs a history of characters credits, in the order of the text, once
	 *  it has traced them. */
	async tracedRuns(): Promise<TracedRun[]> {
		return waitFor("the traced characters", () => {
			const runs = shown<HTMLElement>(CREDIT_TEXT).map((text) => ({
				text: text.textContent ?? "",
				by:
					textOf(text.parentElement?.querySelector(CREDIT_SHA) ?? null) ??
					textOf(text.parentElement?.querySelector(CREDIT_BY) ?? null) ??
					"",
			}));
			return runs.length > 0 ? runs : null;
		});
	}

	/** Presses Back in the history's bar, and waits until the version shows
	 *  the file at `path`. */
	async back(path: string): Promise<void> {
		const back = await waitFor(
			"the history's Back button",
			() => shown<HTMLButtonElement>(BACK)[0] ?? null,
		);

		back.click();
		await waitFor(`the version of ${path}`, () =>
			this.shownPath() === path ? true : null,
		);
	}

	/** Leaves the version, and waits until it no longer covers the diff. */
	async backToDiff(): Promise<void> {
		const back = await waitFor(
			"the Back to diff button",
			() => shown<HTMLButtonElement>(BACK_TO_DIFF)[0] ?? null,
		);

		back.click();
		await waitFor("the version to close", () =>
			shown(BACK_TO_DIFF).length === 0 ? true : null,
		);
	}

	/** Presses Escape over the version with the focus on no control, as after a
	 *  press on its code, and waits until the version no longer covers the
	 *  diff. */
	async escapeToDiff(): Promise<void> {
		await waitFor("a version of the file", () =>
			shown(BACK_TO_DIFF).length > 0 ? true : null,
		);
		if (document.activeElement instanceof HTMLElement)
			document.activeElement.blur();

		document.body.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Escape",
				bubbles: true,
				cancelable: true,
			}),
		);
		await waitFor("the version to close", () =>
			shown(BACK_TO_DIFF).length === 0 ? true : null,
		);
	}

	/** Presses Escape over the listed history with the focus on no control,
	 *  and waits until the history no longer lists. */
	async escape(): Promise<void> {
		await waitFor("the file's history", () => (this.listed() ? true : null));
		if (document.activeElement instanceof HTMLElement)
			document.activeElement.blur();

		document.body.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Escape",
				bubbles: true,
				cancelable: true,
			}),
		);
		await waitFor("the history to close", () => (this.listed() ? null : true));
	}

	/** Whether the version on screen offers a way to its commit in the graph. */
	offersGraph(): boolean {
		return shown(SHOW_IN_GRAPH).length > 0;
	}

	/** Presses the subject of the commit the version on screen comes from, and
	 *  waits until the version no longer covers the graph. */
	async showCommitInGraph(): Promise<void> {
		const subject = await waitFor(
			"the subject of the version's commit",
			() => shown<HTMLButtonElement>(SHOW_IN_GRAPH)[0] ?? null,
		);

		subject.click();
		await waitFor("the version to step aside", () =>
			shown(BACK_TO_DIFF).length === 0 ? true : null,
		);
	}

	/** Presses Back to history, and waits until the history lists again. */
	async backToHistory(): Promise<void> {
		const back = await waitFor(
			"the Back to history button",
			() =>
				shown<HTMLButtonElement>("button").find(
					(button) => textOf(button) === "Back to history",
				) ?? null,
		);

		back.click();
		await waitFor("the history to list again", () =>
			this.listed() ? true : null,
		);
	}

	/** Presses the file at `path` among the files the version's commit changed,
	 *  and waits until the version on screen is that file's. */
	async showChangedFile(path: string): Promise<void> {
		const file = await waitFor(
			`${path} among the commit's files`,
			() =>
				shown<HTMLButtonElement>(`${CHANGED_FILES} button`).find((button) =>
					button.getAttribute("aria-label")?.startsWith(`${path},`),
				) ?? null,
		);

		file.click();
		await waitFor(`the version of ${path}`, () =>
			this.shownPath() === path ? true : null,
		);
	}

	/** Opens the list of the files the version's commit changed from its
	 *  count, types `query` into it, presses Enter, and waits until the
	 *  version on screen is the file at `path`. */
	async findChangedFile(query: string, path: string): Promise<void> {
		const count = await waitFor(
			"the count of the commit's files",
			() =>
				shown<HTMLButtonElement>(FIND_CHANGED_FILE).find((button) =>
					/^\d+ files?$/.test(textOf(button) ?? ""),
				) ?? null,
		);
		count.click();

		const field = await waitFor("the search of the commit's files", () =>
			document.querySelector<HTMLInputElement>(CHANGED_FILE_SEARCH),
		);
		field.value = query;
		field.dispatchEvent(new Event("input", { bubbles: true }));
		field.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
		);

		await waitFor(`the version of ${path}`, () =>
			this.shownPath() === path ? true : null,
		);
	}

	/** Opens Find a version from the history's bar, types `query` into it,
	 *  and presses Enter, which shows the first version it finds and closes
	 *  the search. */
	async findVersion(query: string): Promise<void> {
		const find = await waitFor(
			"the Find a version button",
			() => shown<HTMLButtonElement>(FIND_VERSION)[0] ?? null,
		);
		find.click();

		const field = await waitFor("the search of the file's versions", () =>
			document.querySelector<HTMLInputElement>(VERSION_SEARCH),
		);
		field.value = query;
		field.dispatchEvent(new Event("input", { bubbles: true }));
		field.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
		);

		await waitFor("the search of the file's versions to close", () =>
			document.querySelector(VERSION_SEARCH) === null ? true : null,
		);
	}

	/** Presses Follow file in the version's toolbar, and waits until the
	 *  history lists the file the version shows. */
	async followFile(): Promise<void> {
		const follow = await waitFor(
			"the Follow file button",
			() =>
				shown<HTMLButtonElement>("button").find(
					(button) => textOf(button) === "Follow file",
				) ?? null,
		);
		const path = this.shownPath();

		follow.click();
		await waitFor(`the history of ${path}`, () =>
			shown(`${PANEL} [aria-label="Versions of ${path}"]`).length > 0
				? true
				: null,
		);
	}

	/** Presses the way back above a followed history, named for the file the
	 *  history was followed from, and waits until the version shows that file
	 *  at `path`. */
	async backToFollowedFrom(name: string, path: string): Promise<void> {
		const back = await waitFor(
			`the Back to ${name} button`,
			() =>
				shown<HTMLButtonElement>(`${PANEL} button`).find((button) =>
					textOf(button)?.startsWith(`Back to ${name}`),
				) ?? null,
		);

		back.click();
		await waitFor(`the version of ${path}`, () =>
			this.shownPath() === path ? true : null,
		);
	}

	/** Presses the File history button in the diff's toolbar, and waits until
	 *  the button shows whether the history is now open. */
	async pressFromDiff(): Promise<void> {
		const button = await waitFor(
			"the diff's File history button",
			() => shown<HTMLButtonElement>(FROM_DIFF)[0] ?? null,
		);
		const before = button.getAttribute("aria-pressed");

		button.click();
		await waitFor("the File history button to take the press", () =>
			shown(FROM_DIFF)[0]?.getAttribute("aria-pressed") !== before
				? true
				: null,
		);
	}

	/** Whether the diff's File history button shows its file's history open. */
	fromDiffPressed(): boolean {
		return shown(FROM_DIFF)[0]?.getAttribute("aria-pressed") === "true";
	}

	/** How many versions of the file are mounted, a covered one included, since
	 *  each one answers the keys the reader types over the version on screen. */
	mountedVersions(): number {
		return document.querySelectorAll(BACK_TO_DIFF).length;
	}

	/** Whether a file's history is on screen. */
	listed(): boolean {
		return shown(PANEL).length > 0;
	}

	/** What the history says in its status line once it has read. */
	async says(): Promise<string> {
		return waitFor("the history to read", () => {
			const said = textOf(shown(STATUS)[0] ?? null);
			return said && !said.startsWith("Reading") ? said : null;
		});
	}

	/** The uncommitted changes the history lists above the commits, newest
	 *  first, by the name each change goes by. */
	uncommittedChanges(): string[] {
		const lists = shown<HTMLElement>(`${PANEL} ul[aria-labelledby]`).filter(
			(list) =>
				textOf(
					document.getElementById(list.getAttribute("aria-labelledby") ?? ""),
				) === "Not committed",
		);
		return lists.flatMap((list) =>
			[...list.children].map((step) => textOf(step.firstElementChild) ?? ""),
		);
	}

	/** What the history says of each uncommitted change the staging panel
	 *  leaves out, newest first. */
	unlistedNotes(): string[] {
		return shown(`${PANEL} ${UNLISTED_STEP}`).map((note) => textOf(note) ?? "");
	}

	/** The path the header of the diff or version on screen names. */
	shownPath(): string | null {
		return shown<HTMLElement>(DIFF_PATH)[0]?.dataset.path ?? null;
	}
}

function shown<E extends Element = Element>(selector: string): E[] {
	return [...document.querySelectorAll<E>(selector)].filter(outsideInert);
}

function textOf(element: Element | null): string | null {
	return element?.textContent?.trim() ?? null;
}
