import { CommitHashLookups } from "../commit-hash-lookups.js";
import { safeInvoke } from "../invoke.js";
import { provideReviewCommitLinks } from "../review/review-commit-links.svelte.js";
import type { RefreshSignals } from "./refresh-signals.svelte.js";

interface RepoCommitLinksView {
	readonly repoPath: string;
	readonly signals: RefreshSignals;
	readonly navigate: (oid: string) => void;
}

/** Makes the hashes in a repository's comments links to its commits. Call during
 *  component initialisation. */
export function linkRepoCommits({
	repoPath: path,
	signals,
	navigate,
}: RepoCommitLinksView): void {
	const lookups = $derived.by(() => {
		// A fetch or a change of history can bring a commit that was missing.
		void signals.repository;
		void signals.graphRevision;
		return new CommitHashLookups((hashes) =>
			safeInvoke("resolve_commit_hashes", { path, hashes }),
		);
	});
	provideReviewCommitLinks({
		resolve: (hashes) => lookups.resolve(hashes),
		navigate,
	});
}
