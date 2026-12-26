import {
	DELETED_LINE,
	DIFF_LINE,
	DIFF_VIEWPORT,
	LINE_CODE,
	ROW_CREDIT,
} from "../../../src/__tests__/helpers/diff-parts.js";
import { insideInert } from "../../../src/__tests__/helpers/inert.js";
import { isEnabled } from "../../../src/drive-gestures.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { openContextMenu, typeInto } from "./dom.js";

const PANEL =
	'section:is([aria-label="File history"], [aria-label="Line history"])';
const CHANGE = `${PANEL} [role="option"]`;
const STATUS = `${PANEL} [role="status"]`;
const SUMMARY = '[data-testid="file-change-summary"]';
const EVENT = '[data-testid="file-change-event"]';
const BACK_TO_DIFF = 'button[aria-label="Back to diff"]';
const FROM_DIFF = 'button[aria-label="File history"]';
const DIFF_PATH = '[data-testid="diff-path"]';
const NEW_SIDE_LINE = `${DIFF_LINE}:not(${DELETED_LINE}) ${LINE_CODE}`;
const GRIP = "[data-gutter-grip]";
const BEFORE_CHANGE = 'button[aria-label="Show the file before this change"]';
const FIND_TRACKED_FILE =
	'[aria-label="Find a tracked file to see its history"]';
const COMMIT_PANE = '[data-testid="commit-detail"]';
const COMMIT_PANE_SUMMARY = `${COMMIT_PANE} [data-testid="commit-summary"]`;
const COMMIT_PANE_FILE = `${COMMIT_PANE} [data-testid="staging-file"]`;
const LAST_CHANGE = 'button[aria-label^="Show where this line last changed"]';
const TRACKED_FILE = '[aria-label="Tracked files"] [role="option"]';

interface ListedChange {
	readonly summary: string;
	readonly event: string | null;
	readonly path: string | null;
}

interface ShownVersion {
	readonly path: string;
	readonly lines: readonly string[];
}

interface ShownCommit {
	readonly summary: string;
	readonly files: readonly string[];
}

/**
 * The history of a file, its lines or its characters, and the versions it
 * opens. A version covers the diff the reader came from, which stays mounted
 * and inert beneath it, so every read here skips what an inert region holds.
 */
export class FileHistoryDriver {
	constructor(private readonly menu: FakeMenu) {}

	async changes(): Promise<ListedChange[]> {
		const rows = await waitFor("the file's history", () => {
			const listed = shown<HTMLElement>(CHANGE).filter(
				(row) => row.querySelector(SUMMARY) !== null,
			);
			return listed.length > 0 ? listed : null;
		});

		return rows.map((row) => ({
			summary: trimmedText(row.querySelector(SUMMARY)) ?? "",
			event: trimmedText(row.querySelector(EVENT)),
			path: row.dataset.tooltip?.split("\n").at(-1) ?? null,
		}));
	}

	async findFile(query: string): Promise<void> {
		const field = await waitFor("the file history finder", () =>
			document.querySelector<HTMLInputElement>(FIND_TRACKED_FILE),
		);
		typeInto(field, query);
		const row = await waitFor(`the one file ${query} names`, () => {
			const rows = document.querySelectorAll<HTMLButtonElement>(TRACKED_FILE);
			return rows.length === 1 && !rows[0].disabled ? rows[0] : null;
		});

		row.click();
	}

	finderOpen(): boolean {
		return document.querySelector(FIND_TRACKED_FILE) !== null;
	}

	async choose(summary: string): Promise<void> {
		const row = await waitFor(
			`the ${summary} change`,
			() =>
				shown<HTMLElement>(CHANGE).find(
					(candidate) =>
						trimmedText(candidate.querySelector(SUMMARY)) === summary,
				) ?? null,
		);

		row.click();
	}

	async contextMenu(summary: string): Promise<void> {
		const row = await waitFor(
			`the ${summary} change`,
			() =>
				shown<HTMLElement>(CHANGE).find(
					(candidate) =>
						trimmedText(candidate.querySelector(SUMMARY)) === summary,
				) ?? null,
		);

		await openContextMenu(row, this.menu, summary);
	}

	async summaries(): Promise<string[]> {
		const changes = await this.changes();
		return changes.map((change) => change.summary);
	}

	async version(): Promise<ShownVersion> {
		return waitFor("a version of the file", () => {
			const path = this.shownPath();
			const lines = shown(NEW_SIDE_LINE).map((line) => trimmedText(line) ?? "");
			const open = shown(BACK_TO_DIFF).length > 0;

			return open && path !== null && lines.length > 0 ? { path, lines } : null;
		});
	}

	async showBeforeChangeOf(text: string, path: string): Promise<void> {
		const before = await this.pressForCredit(text, (credit) =>
			credit.querySelector<HTMLButtonElement>(BEFORE_CHANGE),
		);

		before.click();
		await waitFor(`a version of ${path}`, () =>
			shown(BACK_TO_DIFF).length > 0 && this.shownPath() === path ? true : null,
		);
	}

	async listsHistoryOf(path: string): Promise<void> {
		await waitFor(`the history of ${path}`, () =>
			shown(`${PANEL} [aria-label="Versions of ${path}"]`).length > 0 &&
			this.shownPath() === path
				? true
				: null,
		);
	}

	async showLastChangeOf(text: string, path: string): Promise<void> {
		const change = await this.pressForCredit(text, (credit) =>
			credit.querySelector<HTMLButtonElement>(LAST_CHANGE),
		);

		change.click();
		await waitFor(`a version of ${path}`, () =>
			shown(BACK_TO_DIFF).length > 0 && this.shownPath() === path ? true : null,
		);
	}

	async versionCommit(): Promise<ShownCommit> {
		return waitFor("the version's commit", () => {
			if (shown(BACK_TO_DIFF).length === 0) return null;

			const summary = trimmedText(shown(COMMIT_PANE_SUMMARY)[0] ?? null);
			const files = shown<HTMLElement>(COMMIT_PANE_FILE).map(
				(row) => row.dataset.path ?? "",
			);
			return summary && files.length > 0 ? { summary, files } : null;
		});
	}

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

	async creditOf(text: string): Promise<string> {
		return this.pressForCredit(text, (credit) => trimmedText(credit) || null);
	}

	/** Presses the line that reads `text`, and returns what `read` finds in its
	 *  credit once it finds something. One credit serves every line, so it is
	 *  read only while this line is the credited one, never while it still
	 *  names the line pressed before. */
	private async pressForCredit<T>(
		text: string,
		read: (credit: HTMLElement) => T | null,
	): Promise<T> {
		const line = await waitFor(
			`the line ${text}`,
			() =>
				shown<HTMLElement>(NEW_SIDE_LINE).find(
					(candidate) => trimmedText(candidate) === text,
				) ?? null,
		);
		const row = line.closest(DIFF_LINE);

		line.click();

		return waitFor(`the credit of ${text}`, () => {
			if (!row?.hasAttribute("data-credited")) return null;

			const [credit] = shown<HTMLElement>(ROW_CREDIT);
			return credit ? read(credit) : null;
		});
	}

	drawnCredits(): string[] {
		return Array.from(document.querySelectorAll<HTMLElement>(ROW_CREDIT))
			.filter((credit) => getComputedStyle(credit).visibility === "visible")
			.map((credit) => trimmedText(credit) ?? "");
	}

	async historyOfLine(text: string): Promise<void> {
		const grip = await waitFor(
			`the gutter of ${text}`,
			() =>
				shown<HTMLElement>(DIFF_LINE)
					.find((line) => trimmedText(line.querySelector(LINE_CODE)) === text)
					?.querySelector<HTMLElement>(GRIP) ?? null,
		);
		grip.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		grip.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
		const history = await waitFor(
			"the selection's Line history",
			() =>
				shown<HTMLButtonElement>("button").find(
					(button) => trimmedText(button) === "Line history",
				) ?? null,
		);

		history.click();
	}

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

	async escape(): Promise<void> {
		await waitFor("the file's history", () => (this.listed() ? true : null));
		if (document.activeElement instanceof HTMLElement) {
			document.activeElement.blur();
		}

		document.body.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Escape",
				bubbles: true,
				cancelable: true,
			}),
		);
		await waitFor("the history to close", () => (this.listed() ? null : true));
	}

	async showCommitInGraph(summary: string): Promise<void> {
		await this.contextMenu(summary);

		this.menu.choose("Show in graph");
		await waitFor("the version to step aside", () =>
			shown(BACK_TO_DIFF).length === 0 ? true : null,
		);
	}

	marked(): string[] {
		return shown(`${CHANGE}[aria-selected="true"]`).map(
			(row) =>
				trimmedText(row.querySelector(SUMMARY)) ?? trimmedText(row) ?? "",
		);
	}

	pressOnCode(key: string, modifiers: { ctrlKey: boolean }): void {
		const code = shown<HTMLElement>(DIFF_VIEWPORT)[0];
		code.focus();
		code.dispatchEvent(
			new KeyboardEvent("keydown", {
				key,
				...modifiers,
				bubbles: true,
				cancelable: true,
			}),
		);
	}

	async showChangedFile(path: string): Promise<void> {
		const row = await waitFor(
			`${path} in the version's commit`,
			() =>
				shown<HTMLElement>(
					`${COMMIT_PANE_FILE}[data-path="${CSS.escape(path)}"]`,
				)[0] ?? null,
		);

		row.click();
		await waitFor(`the version of ${path}`, () =>
			this.shownPath() === path ? true : null,
		);
	}

	async pressFromDiff(): Promise<void> {
		const button = await waitFor(
			"the diff's File history button",
			() => shown<HTMLButtonElement>(FROM_DIFF).find(isEnabled) ?? null,
		);
		const before = button.getAttribute("aria-pressed");

		button.click();
		await waitFor("the File history button to take the press", () =>
			shown(FROM_DIFF)[0]?.getAttribute("aria-pressed") === before
				? null
				: true,
		);
	}

	fromDiffPressed(): boolean {
		return shown(FROM_DIFF)[0]?.getAttribute("aria-pressed") === "true";
	}

	listed(): boolean {
		return shown(PANEL).length > 0;
	}

	async says(): Promise<string> {
		return waitFor("the history to read", () => {
			const said = trimmedText(shown(STATUS)[0] ?? null);
			return said && !said.startsWith("Reading") ? said : null;
		});
	}

	shownPath(): string | null {
		return shown<HTMLElement>(DIFF_PATH)[0]?.dataset.path ?? null;
	}
}

function shown<E extends Element = Element>(selector: string): E[] {
	return Array.from(document.querySelectorAll<E>(selector)).filter(
		(element) => !insideInert(element),
	);
}

function trimmedText(element: Element | null): string | null {
	return element?.textContent?.trim() ?? null;
}
