import type { CenterView } from "./center-view.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import { focusInEditable, keyChord, keyInDialog, onMac } from "./keyboard.js";
import type { LeftHistory } from "./left-history.svelte.js";
import type { LeftReview } from "./left-review.svelte.js";
import type { OpenDiffs } from "./open-diffs.svelte.js";
import type { RebasePreview } from "./rebase-preview.svelte.js";
import { isUpdateFrozen } from "./updates-lifecycle.js";

const MOUSE_BACK = 3;
const MOUSE_FORWARD = 4;

interface RepoKeysView {
	/** Whether the tab is on screen. The window's keys reach the hidden tabs
	 *  too, since a visited tab stays mounted. */
	readonly tabActive: () => boolean;
	readonly center: CenterView;
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	readonly diffs: OpenDiffs;
	readonly history: FileHistoryVisit;
	readonly leftHistory: LeftHistory;
	readonly leftReview: LeftReview;
	readonly navigation: CommitNavigation;
	readonly rebase: RebasePreview;
	/** Closes the diff on show, and the history read from it. */
	readonly closeDiff: () => void;
}

/** The keys and the mouse buttons that work wherever the focus is in a
 *  repository: Escape, back and forward, and the way through a file's
 *  history. */
export class RepoKeys {
	constructor(private readonly view: RepoKeysView) {}

	readonly press = (event: KeyboardEvent): void => {
		if (!this.view.tabActive() || isUpdateFrozen()) return;
		// The diff's own Escape, which clears a line selection, has already run,
		// and a key typed into a field, the merge output included, is the field's.
		if (event.defaultPrevented || keyInDialog(event)) return;
		if (focusInEditable(document.activeElement)) return;

		const run =
			event.key === "Escape"
				? this.#closedByEscape()
				: this.#chordKey(keyChord(event));
		if (run === null) return;

		event.preventDefault();
		run();
	};

	readonly releaseMouse = (event: MouseEvent): void => {
		if (!this.view.tabActive() || isUpdateFrozen() || keyInDialog()) return;
		if (this.view.center.showsRebase) return;

		const run = this.#mouseButton(event.button);
		if (run === null) return;

		event.preventDefault();
		run();
	};

	/** What an Escape closes, the topmost thing over the graph first. */
	#closedByEscape(): (() => void) | null {
		const { center, commit, comparison, diffs, history, navigation, rebase } =
			this.view;
		// A file's history, and a version of the file it lays over the code, end
		// in one step on the code the reader opened the history from.
		if (history.shown || center.showsVersion) return () => history.close();
		// The diff or merge editor under the review panel is the one ending the
		// review returns to, so an Escape on the panel leaves it.
		if (center.showsReview) return null;
		// The plan the rebase editor holds is lost when it closes, so Escape only
		// closes the diff open over it.
		if (center.showsRebase)
			return rebase.diff.path === null ? null : () => rebase.diff.close();
		if (diffs.open) return this.view.closeDiff;
		if (comparison.requested !== null)
			return () => navigation.closeComparison();

		return commit.requestedOid === null ? null : () => navigation.clear();
	}

	/** Works wherever the focus is, so a click into the code leaves the keys
	 *  working. */
	#chordKey(chord: string): (() => void) | null {
		const { center, history } = this.view;
		if (center.showsRebase) return null;
		if (chord === (onMac() ? "Meta+[" : "Alt+ArrowLeft")) return this.#back();
		if (chord === (onMac() ? "Meta+]" : "Alt+ArrowRight"))
			return this.#forward();
		if (!history.shown) return null;
		if (chord === "Ctrl+n") return () => void history.older();
		if (chord === "Ctrl+p") return () => void history.newer();

		return null;
	}

	#mouseButton(button: number): (() => void) | null {
		if (button === MOUSE_BACK) return this.#back();
		if (button === MOUSE_FORWARD) return this.#forward();

		return null;
	}

	/** Leaves what lies on top first: a version, then a diff over the review.
	 *  From the graph it returns to the history or the review the reader left. */
	#back(): (() => void) | null {
		const { history, leftHistory, leftReview } = this.view;
		if (leftReview.covered && history.version === null)
			return () => leftReview.goBack();
		if (leftHistory.canGoBack) return () => leftHistory.goBack();

		return leftReview.canGoBack ? () => leftReview.goBack() : null;
	}

	#forward(): (() => void) | null {
		const { center, leftReview } = this.view;
		if (center.showsVersion || !leftReview.canGoForward) return null;

		return () => leftReview.goForward();
	}
}
