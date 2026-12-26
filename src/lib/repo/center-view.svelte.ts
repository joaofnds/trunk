import type { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { OpenDiffs } from "./open-diffs.svelte.js";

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
	readonly versionOpen: () => boolean;
}

export class CenterView {
	readonly showsRebase = $derived.by(
		() => this.parts.rebase.previewed !== null,
	);
	readonly showsReview = $derived.by(() => {
		const { review, diffs } = this.parts;
		const shown = review.session.shows;

		return shown === "panel" || (shown === "code" && !diffs.open);
	});
	readonly showsVersion = $derived.by(() => this.parts.versionOpen());
	readonly coversGraph = $derived.by(
		() =>
			this.showsReview ||
			this.parts.diffs.open ||
			this.showsRebase ||
			this.showsVersion,
	);
	readonly reviewVisible = $derived.by(
		() => this.parts.tabActive() && this.showsReview && !this.showsRebase,
	);
	readonly diffHasKeys = $derived.by(
		() =>
			this.parts.tabActive() &&
			!this.showsRebase &&
			!this.showsReview &&
			!this.showsVersion,
	);
	readonly findRoute: FindRoute | null = $derived.by(() => this.#findRoute());

	constructor(private readonly parts: CenterViewParts) {}

	#findRoute(): FindRoute | null {
		if (!this.coversGraph) return "graph";

		if (this.showsVersion) return "version";

		if (this.showsRebase) {
			return this.parts.rebase.diff.path ? "rebase-diff" : "rebase-plan";
		}

		return this.showsReview ? null : "diff";
	}
}
