import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff, FileStatus } from "../command-replies.js";
import {
	type LoadedComparison,
	RevisionDetails,
	readComparison,
} from "../diff/revision-details.svelte.js";
import {
	RevisionDiff,
	type RevisionFileRequest,
} from "../diff/revision-diff.svelte.js";
import { errorMessage, reportErrorToast } from "../error-report.js";
import {
	atEitherPath,
	type FileKey,
	fileKey,
	gitPathArgument,
} from "../files/file-status.js";
import { type ComparePair, swapCompare } from "../graph/compare-select.js";
import { safeInvoke } from "../invoke.js";

function readFile({
	repository,
	source,
	path,
	options,
}: RevisionFileRequest<ComparePair>): Promise<FileDiff | null> {
	return safeInvoke("diff_compare_file", {
		path: repository,
		baseOid: source.baseOid,
		targetOid: source.targetOid,
		filePath: gitPathArgument(path),
		options,
	});
}

function reversedPath(files: readonly FileStatus[], path: FileKey | null) {
	if (path === null) return null;

	const file = atEitherPath(files, path);

	return file ? fileKey(file) : null;
}

interface ComparisonRequest {
	readonly pair: ComparePair;
	readonly kind: "selection" | "swap";
}

interface ComparisonRead {
	readonly repository: string;
	readonly pair: ComparePair;
	/** Whether no later request, and no other repository, took its place. */
	readonly current: () => boolean;
}

/** The comparison `read` asks for, or null where it could not be read, which is
 *  reported unless another took its place. */
async function loadedFrom({
	repository,
	pair,
	current,
}: ComparisonRead): Promise<LoadedComparison | null> {
	try {
		return await readComparison(repository, pair);
	} catch (error) {
		if (current()) reportErrorToast(error, "Failed to load comparison");

		return null;
	}
}

export class Comparison {
	readonly details = new RevisionDetails();
	readonly diff: RevisionDiff<ComparePair>;
	#requested = $state.raw<ComparePair | null>(null);
	#pending: ComparisonRequest | null = null;

	constructor(
		private readonly repository: () => string | null,
		private readonly options: () => DiffRequestOptions,
	) {
		this.diff = new RevisionDiff({
			repository,
			source: () => this.details.pair,
			files: () => this.details.files,
			read: readFile,
		});
	}

	get requested() {
		return this.#requested;
	}

	close() {
		this.#pending = null;
		this.#requested = null;
		this.details.show(null);
		this.diff.reset();
	}

	async select(pair: ComparePair) {
		this.#requested = pair;
		this.diff.close();
		const read = this.#begin({ kind: "selection", pair });
		if (!read) return;

		const loaded = await loadedFrom(read);
		if (!read.current()) return;
		if (!loaded) {
			this.close();
			return;
		}

		this.#pending = null;
		this.details.show(loaded);
		await this.diff.reconcile(this.options());
	}

	async swap(selectedOid: string | null) {
		const compare =
			this.#pending?.kind === "swap" ? this.#pending.pair : this.details.pair;
		const pair = swapCompare({ selectedOid, compare }).compare;
		if (!pair || pair === compare) return;

		const read = this.#begin({ kind: "swap", pair });
		if (!read) return;

		const fileUnchanged = this.diff.intent();
		const loaded = await loadedFrom(read);
		if (!read.current()) return;
		if (!loaded) {
			this.#pending = null;
			return;
		}

		// Publish a reversed file with its header. A later file choice
		// still belongs to the old header until the swap lands.
		const path = fileUnchanged()
			? reversedPath(loaded.files, this.diff.path)
			: null;
		const opened =
			path === null ? null : await this.#readReversed(loaded, path);
		if (!read.current()) return;

		this.#pending = null;
		this.#requested = pair;
		this.details.show(loaded);
		if (opened && path !== null && fileUnchanged()) {
			this.diff.show({ source: pair, path }, opened);
			return;
		}

		const selected = fileUnchanged()
			? path
			: reversedPath(loaded.files, this.diff.path);
		if (selected === null) this.diff.close();
		else await this.diff.reload(selected, this.options());
	}

	#begin(request: ComparisonRequest): ComparisonRead | null {
		const repository = this.repository();
		if (!repository) return null;

		this.#pending = request;

		return {
			repository,
			pair: request.pair,
			current: () =>
				this.#pending === request && this.repository() === repository,
		};
	}

	async #readReversed(loaded: LoadedComparison, path: FileKey) {
		const options = this.options();
		try {
			const diff = await readFile({
				repository: loaded.path,
				source: loaded.pair,
				path,
				options,
			});

			return { diff, options };
		} catch (error) {
			return { error: errorMessage(error, "Failed to load diff") };
		}
	}
}
