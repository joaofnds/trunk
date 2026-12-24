import type { FileHistoryVisit } from "../history/file-history-visit.svelte.js";
import { focusInEditable, keyChord, keyInDialog, onMac } from "../keyboard.js";
import type { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import { isUpdateFrozen } from "../update-freeze.js";
import type { CenterView } from "./center-view.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { OpenDiffs } from "./open-diffs.svelte.js";
import type { WayBack } from "./way-back.js";

const MOUSE_BACK = 3;
const MOUSE_FORWARD = 4;

interface RepoKeysView {
	/** A visited tab stays mounted, so the window's keys reach the hidden tabs
	 *  too. */
	readonly tabActive: () => boolean;
	readonly center: CenterView;
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	readonly diffs: OpenDiffs;
	readonly history: FileHistoryVisit;
	readonly navigation: CommitNavigation;
	readonly rebase: RebasePreview;
	readonly wayBack: WayBack;
	readonly closeDiff: () => void;
}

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

		const run = this.#mouseButton(event.button);
		if (run === null) return;

		event.preventDefault();
		run();
	};

	#closedByEscape(): (() => void) | null {
		const { center, commit, comparison, diffs, history, navigation } =
			this.view;
		// A file's history, and a version of the file it lays over the code, end
		// in one step on the code the reader opened the history from.
		if (history.shown || center.showsVersion) return () => history.close();
		// The diff or merge editor under the review panel is the one ending the
		// review returns to, so an Escape on the panel leaves it.
		if (center.showsReview) return null;
		// The plan the rebase editor holds is lost when it closes, so Escape only
		// closes the diff open over it.
		if (center.showsRebase) return this.#rebaseDiffClosed();
		if (diffs.open) return this.view.closeDiff;
		if (comparison.requested !== null) {
			return () => navigation.closeComparison();
		}

		return commit.requestedOid === null ? null : () => navigation.clear();
	}

	#chordKey(chord: string): (() => void) | null {
		const { center, history } = this.view;
		if (chord === (onMac() ? "Meta+[" : "Alt+ArrowLeft")) return this.#back();
		if (chord === (onMac() ? "Meta+]" : "Alt+ArrowRight")) {
			return this.#forward();
		}
		if (center.showsRebase || !history.shown) return null;
		if (chord === "Ctrl+n") return () => void history.older();
		if (chord === "Ctrl+p") return () => void history.newer();

		return null;
	}

	#mouseButton(button: number): (() => void) | null {
		if (button === MOUSE_BACK) return this.#back();
		if (button === MOUSE_FORWARD) return this.#forward();

		return null;
	}

	/** Going back from the rebase editor would lose its plan, so there Back
	 *  only closes the diff open over it. */
	#back(): (() => void) | null {
		return this.view.center.showsRebase
			? this.#rebaseDiffClosed()
			: this.view.wayBack.back();
	}

	#forward(): (() => void) | null {
		return this.view.center.showsRebase ? null : this.view.wayBack.forward();
	}

	#rebaseDiffClosed(): (() => void) | null {
		const diff = this.view.rebase.diff;

		return diff.path === null ? null : () => diff.close();
	}
}
