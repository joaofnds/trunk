import type { CenterView } from "./center-view.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import { focusInEditable, keyChord, keyInDialog, onMac } from "./keyboard.js";
import type { LeftHistory } from "./left-history.svelte.js";
import type { OpenDiffs } from "./open-diffs.svelte.js";
import type { RebasePreview } from "./rebase-preview.svelte.js";
import { isUpdateFrozen } from "./updates-lifecycle.js";

const MOUSE_BACK = 3;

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
	readonly navigation: CommitNavigation;
	readonly rebase: RebasePreview;
	/** Closes the diff on show, and the history read from it. */
	readonly closeDiff: () => void;
}

/** The keys and the mouse button that work wherever the focus is in a
 *  repository: Escape, and the way through a file's history. */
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
				: this.#historyKey(keyChord(event));
		if (run === null) return;

		event.preventDefault();
		run();
	};

	readonly releaseMouse = (event: MouseEvent): void => {
		if (event.button !== MOUSE_BACK) return;
		if (!this.view.tabActive() || isUpdateFrozen() || keyInDialog()) return;

		const { center, leftHistory } = this.view;
		if (center.showsRebase || !leftHistory.canGoBack) return;

		event.preventDefault();
		leftHistory.goBack();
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
	#historyKey(chord: string): (() => void) | null {
		const { center, history, leftHistory } = this.view;
		if (center.showsRebase) return null;
		if (chord === (onMac() ? "Meta+[" : "Alt+ArrowLeft"))
			return leftHistory.canGoBack ? () => leftHistory.goBack() : null;
		if (!history.shown) return null;
		if (chord === "Ctrl+n") return () => void history.older();
		if (chord === "Ctrl+p") return () => void history.newer();

		return null;
	}
}
