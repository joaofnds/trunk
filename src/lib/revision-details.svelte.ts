import type { ComparePair } from "./compare-select.js";
import { gitPathArgument } from "./file-status.js";
import { safeInvoke } from "./invoke.js";
import type { RevisionFileRequest } from "./revision-diff.svelte.js";
import type { CommitDetail, DiffStat, FileDiff } from "./types.js";

interface Revision {
	readonly path: string;
	readonly detail: CommitDetail;
	readonly files: FileDiff[];
}

interface LoadedCommit extends Revision {
	readonly kind: "commit";
	readonly statistics: Promise<DiffStat | null>;
}

export interface LoadedComparison extends Revision {
	readonly kind: "comparison";
	readonly pair: ComparePair;
	readonly base: CommitDetail | null;
}

type LoadedRevision = LoadedCommit | LoadedComparison;

export async function readCommitDetails(args: {
	path: string;
	oid: string;
}): Promise<LoadedCommit> {
	const files = safeInvoke<FileDiff[]>("list_commit_files", args);
	const detail = safeInvoke<CommitDetail>("get_commit_detail", args);
	const statistics = safeInvoke<DiffStat>("commit_stat", args).catch(
		() => null,
	);
	const [listed, commit] = await Promise.all([files, detail]);

	return {
		kind: "commit",
		path: args.path,
		files: listed,
		detail: commit,
		statistics,
	};
}

export function readCommitFile({
	repository,
	source,
	path,
	options,
}: RevisionFileRequest<string>): Promise<FileDiff[]> {
	return safeInvoke<FileDiff[]>("diff_commit_file", {
		path: repository,
		oid: source,
		filePath: gitPathArgument(path),
		options,
	});
}

export async function readComparison(
	path: string,
	pair: ComparePair,
): Promise<LoadedComparison> {
	const { baseOid, targetOid } = pair;
	const args = { path, baseOid, targetOid };
	const [files, base, detail] = await Promise.all([
		safeInvoke<FileDiff[]>("list_compare_files", args),
		baseOid
			? safeInvoke<CommitDetail>("get_commit_detail", { path, oid: baseOid })
			: null,
		safeInvoke<CommitDetail>("get_commit_detail", { path, oid: targetOid }),
	]);

	return { kind: "comparison", path, pair, files, base, detail };
}

function statisticsFor(revision: LoadedRevision) {
	if (revision.kind === "commit") return revision.statistics;

	// A swap can still be waiting for the open file's reversed diff. Only
	// start counting once the pair has actually made it onto the screen.
	const { baseOid, targetOid } = revision.pair;
	return safeInvoke<DiffStat>("compare_stat", {
		path: revision.path,
		baseOid,
		targetOid,
	}).catch(() => null);
}

/** A pane keeps its visible files and details together while the next selection
 * loads. Totals belong to the displayed revision, even if a pending move is
 * cancelled or the same commit is selected again. */
export class RevisionDetails {
	#shown = $state.raw<LoadedRevision | null>(null);
	#stat = $state.raw<DiffStat | null>(null);

	get detail() {
		return this.#shown?.detail ?? null;
	}

	get base() {
		return this.#shown?.kind === "comparison" ? this.#shown.base : null;
	}

	get pair() {
		return this.#shown?.kind === "comparison" ? this.#shown.pair : null;
	}

	get files() {
		return this.#shown?.files ?? [];
	}

	get stat() {
		return this.#stat;
	}

	show(revision: LoadedRevision | null) {
		this.#shown = revision;
		this.#stat = null;
		if (!revision) return;

		void statisticsFor(revision).then((stat) => {
			const shown = this.#shown;
			if (!stat || !shown) return;

			if (
				shown === revision ||
				(shown.kind === "commit" &&
					revision.kind === "commit" &&
					shown.path === revision.path &&
					shown.detail.oid === revision.detail.oid)
			)
				this.#stat = stat;
		});
	}
}
