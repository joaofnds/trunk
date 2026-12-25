import { CommitHashLookups } from "../commit-hash-lookups.js";
import { safeInvoke } from "../invoke.js";
import type { RepositoryChanges } from "../repository-changes.js";
import { provideReviewCommitLinks } from "../review/review-commit-links.svelte.js";

interface RepoCommitLinksView {
	readonly repoPath: string;
	readonly changes: RepositoryChanges;
	readonly navigate: (oid: string) => void;
}

/** Makes the hashes in a repository's comments links to its commits. Call during
 *  component initialisation. */
export function linkRepoCommits({
	repoPath: path,
	changes,
	navigate,
}: RepoCommitLinksView): void {
	const newLookups = () =>
		new CommitHashLookups((hashes) =>
			safeInvoke("resolve_commit_hashes", { path, hashes }),
		);
	let lookups = $state.raw(newLookups());
	// A fetch or a change of history can bring a commit that was missing.
	changes.follow("refs", () => {
		lookups = newLookups();
	});
	provideReviewCommitLinks({
		resolve: (hashes) => lookups.resolve(hashes),
		navigate,
	});
}
