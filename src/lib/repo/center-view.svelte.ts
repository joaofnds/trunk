import type { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { OpenDiffs } from "./open-diffs.svelte.js";

/** A view the Find command searches, named apart from its component so a Find
 *  pressed while that component's code still loads can wait for it. */
export type FindRoute =
	| "graph"
	| "rebase-diff"
	| "rebase-plan"
	| "version"
	| "diff";

interface CenterViewParts {
	readonly tabActive: () => boolean;
	readonly review: RepoReview;
	readonly rebase: RebasePreview;
	readonly diffs: OpenDiffs;
	/** Whether a version from a file's history is open. */
	readonly versionOpen: () => boolean;
}

/**
 * Which view the center of the window shows. The graph stays mounted under
 * whatever covers it, as a background tab stays mounted under the active one, so
 * closing a diff returns to the rows and the scroll position the user left.
 */
export class CenterView {
	readonly showsRebase = $derived.by(
		() => this.parts.rebase.previewed !== null,
	);
	/** Whether the review has the center. It keeps it until a file opens. */
	readonly showsReview = $derived.by(() => {
		const { review, diffs } = this.parts;
		const showsDiff =
			review.session.state.rightPaneMode === "diff" && diffs.open;

		return review.open && !showsDiff;
	});
	readonly showsVersion = $derived.by(() => this.parts.versionOpen());
	readonly coversGraph = $derived.by(
		() =>
			this.showsReview ||
			this.parts.diffs.open ||
			this.showsRebase ||
			this.showsVersion,
	);
	/** Whether the user sees the review. */
	readonly reviewVisible = $derived.by(
		() => this.parts.tabActive() && this.showsReview && !this.showsRebase,
	);
	/** Whether the window's keys reach the open diff or merge. */
	readonly diffHasKeys = $derived.by(
		() =>
			this.parts.tabActive() &&
			!this.showsRebase &&
			!this.showsReview &&
			!this.showsVersion,
	);
	/** The view a Find searches, or null when nothing on show has a find bar. */
	readonly findRoute: FindRoute | null = $derived.by(() => this.#findRoute());

	constructor(private readonly parts: CenterViewParts) {}

	#findRoute(): FindRoute | null {
		if (!this.coversGraph) return "graph";
		if (this.showsVersion) return "version";
		if (this.showsRebase)
			return this.parts.rebase.diff.path ? "rebase-diff" : "rebase-plan";

		return this.showsReview ? null : "diff";
	}
}
