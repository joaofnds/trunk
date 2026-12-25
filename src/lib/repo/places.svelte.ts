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
import type { OpenDiff, OpenDiffs } from "./open-diffs.svelte.js";

type Cover = "version" | "diff" | "comparison";

export interface Place {
	readonly review: "panel" | "code" | null;
	readonly cover: Cover | null;
	readonly selection: SelectionState;
	readonly diff: OpenDiff | null;
	readonly diffName: string | null;
	readonly diffAt: ReadingAnchor | null;
	readonly history: KeptHistory | null;
	readonly versionAt: ReadingAnchor | null;
	readonly graph: GraphPlace | null;
}

export interface PlacedGraph {
	place(): GraphPlace | null;
	showPlace(place: GraphPlace): void;
}

export interface ReadableView {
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
	readonly graph: () => PlacedGraph | null;
	readonly diff: () => ReadableView | null;
	readonly version: () => ReadableView | null;
	readonly closeDiff: () => void;
}

export class Places {
	#returned = $state.raw<Place | null>(null);
	#returning = $state(false);

	constructor(private readonly view: PlacesView) {
		// A diff the reader opens anew later opens at its top.
		$effect(() => {
			if (this.#returned === null || this.#returning) return;
			if (view.diffs.name !== this.#returned.diffName) this.#returned = null;
		});
	}

	get versionAt(): ReadingAnchor | null {
		const returned = this.#returned;
		return returned !== null &&
			returned.history?.version === this.view.history.version
			? returned.versionAt
			: null;
	}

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

	readonly uncover = (): void => {
		const { history, navigation, review } = this.view;
		const cover = this.#cover();
		if (cover === "version") {
			void history.backToDiff();
		} else if (cover === "comparison") {
			navigation.closeComparison();
		} else if (review.open) {
			history.close();
			review.session.showPanel();
		} else {
			this.view.closeDiff();
		}
	};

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
