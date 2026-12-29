import type { ReadingAnchor } from "../diff/diff-reading-place.svelte.js";
import type { SelectionState } from "../graph/compare-select.js";
import type { GraphPlace } from "../graph/graph-scroller.svelte.js";
import type {
	FileHistoryVisit,
	KeptHistory,
} from "../history/file-history-visit.svelte.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { OpenDiff } from "./open-diffs.svelte.js";
import type { OpenFiles } from "./open-files.svelte.js";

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
	readonly files: OpenFiles;
	readonly history: FileHistoryVisit;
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
		$effect(() => {
			if (this.#returned === null || this.#returning) return;

			if (view.files.diffs.name !== this.#returned.diffName) {
				this.#returned = null;
			}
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
		return returned !== null && returned.diffName === this.view.files.diffs.name
			? returned.diffAt
			: null;
	}

	readonly here = (): Place => {
		const { files, history, review } = this.view;
		const { commit, comparison, diffs } = files;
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
		const { files, history, review } = this.view;
		const cover = this.#cover();
		if (cover === "version") {
			void history.backToDiff();
		} else if (cover === "comparison") {
			files.navigation.closeComparison();
		} else if (review.open) {
			history.close();
			review.session.showPanel();
		} else {
			this.view.closeDiff();
		}
	};

	readonly goTo = async (place: Place): Promise<boolean> => {
		const { files, review } = this.view;
		// A commit still being read would open its diff over what is shown here.
		files.navigation.cancelPress();
		review.setOpen(place.review !== null);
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
		const { files, history } = this.view;
		history.close();
		const reopened = files.again(place.diff, place.selection);
		if (place.graph) this.view.graph()?.showPlace(place.graph);
		await reopened;

		const reached =
			files.diffs.name === place.diffName &&
			files.commit.requestedOid === place.selection.selectedOid;
		if (reached && place.history) await history.resume(place.history);

		return reached;
	}

	#cover(): Cover | null {
		const { files, history } = this.view;
		if (history.version !== null) return "version";

		if (files.diffs.open) return "diff";

		return files.comparison.requested === null ? null : "comparison";
	}
}
