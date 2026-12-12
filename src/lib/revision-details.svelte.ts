import type { ComparePair } from "./compare-select.js";
import { safeInvoke } from "./invoke.js";
import type { CommitDetail, DiffStat, FileDiff } from "./types.js";

export interface LoadedRevision {
	readonly path: string;
	readonly detail: CommitDetail;
	/** Absent for a single commit, null for a comparison against the empty tree. */
	readonly base?: CommitDetail | null;
	readonly files: FileDiff[];
	readonly statistics: Promise<DiffStat | null>;
}

export async function readCommitDetails(
	path: string,
	oid: string,
): Promise<LoadedRevision> {
	const args = { path, oid };
	const files = safeInvoke<FileDiff[]>("list_commit_files", args);
	const detail = safeInvoke<CommitDetail>("get_commit_detail", args);
	const statistics = safeInvoke<DiffStat>("commit_stat", args).catch(
		() => null,
	);
	const [listed, commit] = await Promise.all([files, detail]);

	return { path, files: listed, detail: commit, statistics };
}

export async function readComparison(
	path: string,
	{ baseOid, targetOid }: ComparePair,
): Promise<LoadedRevision> {
	const args = { path, baseOid, targetOid };
	const [files, base, detail] = await Promise.all([
		safeInvoke<FileDiff[]>("list_compare_files", args),
		baseOid
			? safeInvoke<CommitDetail>("get_commit_detail", { path, oid: baseOid })
			: null,
		safeInvoke<CommitDetail>("get_commit_detail", { path, oid: targetOid }),
	]);
	const statistics = safeInvoke<DiffStat>("compare_stat", args).catch(
		() => null,
	);

	return { path, files, base, detail, statistics };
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
		return this.#shown?.base ?? null;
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

		void revision.statistics.then((stat) => {
			const shown = this.#shown;
			if (!stat || !shown) return;

			if (
				shown === revision ||
				(shown.base === undefined &&
					revision.base === undefined &&
					shown.path === revision.path &&
					shown.detail.oid === revision.detail.oid)
			)
				this.#stat = stat;
		});
	}
}
