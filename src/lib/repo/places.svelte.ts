import type { ReadingAnchor } from "../diff/diff-reading-place.svelte.js";
import type { SelectionState } from "../graph/compare-select.js";
import type { GraphPlace } from "../graph/graph-scroller.svelte.js";
import type {
	FileHistoryVisit,
	KeptHistory,
} from "../history/file-history-visit.svelte.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { FileOpening } from "./file-opening.js";
import type { OpenDiffs, ShownDiff } from "./open-diffs.svelte.js";

/** What lies over the commit on show, topmost first: a version of a file, a
 *  file's diff, or a comparison. The review panel lies over all of them. */
export type Cover = "version" | "diff" | "comparison";

/** What a repository's tab showed at one moment, and where each part of it was
 *  scrolled. */
export interface Place {
	/** What review mode showed, or null outside it. */
	readonly review: "panel" | "code" | null;
	readonly cover: Cover | null;
	readonly selection: SelectionState;
	readonly diff: ShownDiff | null;
	readonly diffName: string | null;
	readonly diffAt: ReadingAnchor | null;
	readonly history: KeptHistory | null;
	readonly versionAt: ReadingAnchor | null;
	readonly graph: GraphPlace | null;
}

interface GraphView {
	place(): GraphPlace | null;
	showPlace(place: GraphPlace): void;
}

interface ReadableView {
	readingPlace(): ReadingAnchor | null;
}

interface PlacesView {
	readonly navigation: CommitNavigation;
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	readonly diffs: OpenDiffs;
	readonly history: FileHistoryVisit;
	readonly files: FileOpening;
	readonly review: RepoReview;
	readonly showsReview: () => boolean;
	/** Each view on screen, or null while it is not drawn. */
	readonly graph: () => GraphView | null;
	readonly diff: () => ReadableView | null;
	readonly version: () => ReadableView | null;
	/** Closes the diff on show, and the history read from it. */
	readonly closeDiff: () => void;
}

/** Reads where the reader is in a repository's tab, and shows such a place again
 *  as they left it. Construct during component initialisation. */
export class Places {
	/** The place last returned to. Its diff and its version open where they
	 *  were left. */
	#returned = $state.raw<Place | null>(null);
	#returning = $state(false);

	constructor(private readonly view: PlacesView) {
		// A diff the reader opens anew later opens at its top.
		$effect(() => {
			if (this.#returned === null || this.#returning) return;
			if (view.diffs.name !== this.#returned.diffName) this.#returned = null;
		});
	}

	/** Where the version on show opens, when it is the one returned to. */
	get versionAt(): ReadingAnchor | null {
		const returned = this.#returned;
		return returned !== null &&
			returned.history?.version === this.view.history.version
			? returned.versionAt
			: null;
	}

	/** Where the diff on show opens, when it is the one returned to. */
	get diffAt(): ReadingAnchor | null {
		const returned = this.#returned;
		return returned !== null && returned.diffName === this.view.diffs.name
			? returned.diffAt
			: null;
	}

	readonly here = (): Place => {
		const { commit, comparison, diffs, history, review } = this.view;
		const shownReview = this.view.showsReview() ? "panel" : "code";

		return {
			review: review.open ? shownReview : null,
			cover: this.#cover(),
			selection: {
				selectedOid: commit.requestedOid,
				compare: comparison.requested,
			},
			diff: diffs.shown,
			diffName: diffs.name,
			diffAt: this.view.diff()?.readingPlace() ?? null,
			history: history.kept,
			versionAt: this.view.version()?.readingPlace() ?? null,
			graph: this.view.graph()?.place() ?? null,
		};
	};

	/** Closes what covers the place the reader is in, the topmost first. A diff
	 *  over the review stays open under its panel. */
	readonly uncover = (): void => {
		const { history, navigation, review } = this.view;
		const cover = this.#cover();
		if (cover === "version") void history.backToDiff();
		else if (cover === "comparison") navigation.closeComparison();
		else if (review.open) {
			history.close();
			review.session.showPanel();
		} else this.view.closeDiff();
	};

	/** Shows `place` again, and answers whether it is on show, which it is not
	 *  where the reader went elsewhere meanwhile. */
	readonly goTo = async (place: Place): Promise<boolean> => {
		const { navigation, review } = this.view;
		// A commit still being read would open its diff over what is shown here.
		navigation.cancelPress();
		const showsReview = place.review !== null;
		await review.show(showsReview);
		if (review.open !== showsReview) return false;

		if (place.review === "panel") {
			this.view.history.close();
			review.session.showPanel();
			return true;
		}

		this.#returned = place;
		this.#returning = true;
		try {
			return await this.#reopen(place);
		} finally {
			if (this.#returned === place) this.#returning = false;
		}
	};

	async #reopen(place: Place): Promise<boolean> {
		const { commit, diffs, files, history } = this.view;
		history.close();
		const reopened = files.again(place.diff, place.selection);
		if (place.graph) this.view.graph()?.showPlace(place.graph);
		await reopened;

		const reached =
			diffs.name === place.diffName &&
			commit.requestedOid === place.selection.selectedOid;
		if (reached && place.history) await history.resume(place.history);

		return reached;
	}

	#cover(): Cover | null {
		const { comparison, diffs, history } = this.view;
		if (history.version !== null) return "version";
		if (diffs.open) return "diff";

		return comparison.requested === null ? null : "comparison";
	}
}
