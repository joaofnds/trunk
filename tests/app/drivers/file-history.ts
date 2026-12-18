import { waitFor } from "../harness/wait.js";

const PANEL = 'section[aria-label="File history"]';
const CHANGE = `${PANEL} [role="option"]`;
const SUMMARY = '[data-testid="file-change-summary"]';
const EVENT = '[data-testid="file-change-event"]';
const BACK_TO_DIFF = 'button[aria-label="Back to diff"]';
const DIFF_PATH = '[data-testid="diff-path"]';
const NEW_SIDE_LINE = ".diff-line:not(.diff-line-delete) .diff-line-content";

/** One change the file history lists: its commit's subject, and what it did to
 *  the file beyond its text, or null where it only edited the text. */
export interface ListedChange {
	summary: string;
	event: string | null;
}

/** A version of the file: the path it had in that commit, and every line it
 *  held there, unchanged and added, topmost first. */
export interface ShownVersion {
	path: string;
	lines: string[];
}

/**
 * The file history and the versions it opens. A version covers the diff the
 * reader came from, which stays mounted and inert beneath it, so every read
 * here skips what an inert region holds.
 */
export class FileHistoryDriver {
	/** The changes the history lists, newest first, once it has read them. */
	async changes(): Promise<ListedChange[]> {
		const rows = await waitFor("the file's history", () => {
			const listed = shown<HTMLElement>(CHANGE);
			return listed.length > 0 ? listed : null;
		});

		return rows.map((row) => ({
			summary: textOf(row.querySelector(SUMMARY)) ?? "",
			event: textOf(row.querySelector(EVENT)),
		}));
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

	/** The version on screen, once its lines are read. */
	async version(): Promise<ShownVersion> {
		return waitFor("a version of the file", () => {
			const path = this.shownPath();
			const lines = shown(NEW_SIDE_LINE).map((line) => textOf(line) ?? "");
			const open = shown(BACK_TO_DIFF).length > 0;

			return open && path !== null && lines.length > 0 ? { path, lines } : null;
		});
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

	/** The path the header of the diff or version on screen names. */
	shownPath(): string | null {
		return shown<HTMLElement>(DIFF_PATH)[0]?.dataset.path ?? null;
	}
}

function shown<E extends Element = Element>(selector: string): E[] {
	return [...document.querySelectorAll<E>(selector)].filter(
		(element) => element.closest("[inert]") === null,
	);
}

function textOf(element: Element | null): string | null {
	return element?.textContent?.trim() ?? null;
}
