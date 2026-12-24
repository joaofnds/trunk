import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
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
}: RevisionFileRequest<ComparePair>) {
	return safeInvoke("diff_compare_file", {
		path: repository,
		baseOid: source.baseOid,
		targetOid: source.targetOid,
		filePath: gitPathArgument(path),
		options,
	});
}

function reversedPath(files: FileDiff[], path: FileKey | null) {
	if (path === null) return null;

	const file = atEitherPath(files, path);

	return file ? fileKey(file) : null;
}

interface ComparisonRequest {
	readonly pair: ComparePair;
	readonly kind: "selection" | "swap";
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

	// The graph highlights the requested pair immediately. File reads stay
	// with the header and file list still on screen.
	get requested() {
		return this.#requested;
	}

	close() {
		this.#pending = null;
		this.#requested = null;
		this.details.show(null);
		this.diff.reset();
	}

	select(pair: ComparePair) {
		this.#requested = pair;
		this.diff.close();

		return this.#load({ kind: "selection", pair });
	}

	swap(selectedOid: string | null) {
		const compare =
			this.#pending?.kind === "swap" ? this.#pending.pair : this.details.pair;
		const { compare: pair } = swapCompare({ selectedOid, compare });
		if (!pair || pair === compare) return;

		return this.#load({ kind: "swap", pair });
	}

	async #load(request: ComparisonRequest) {
		const repository = this.repository();
		if (!repository) return;

		this.#pending = request;
		const current = () =>
			this.#pending === request && this.repository() === repository;
		const fileUnchanged =
			request.kind === "swap" ? this.diff.beginSwap() : null;
		let loaded: LoadedComparison;
		try {
			loaded = await readComparison(repository, request.pair);
		} catch (error) {
			if (!current()) return;

			reportErrorToast(error, "Failed to load comparison");
			this.close();
			return;
		}
		if (!current()) return;

		if (!fileUnchanged) {
			this.#pending = null;
			this.details.show(loaded);
			await this.diff.reconcile(this.options());
			return;
		}

		// Publish a reversed file with its header. A later file choice
		// still belongs to the old header until the swap lands.
		const path = fileUnchanged()
			? reversedPath(loaded.files, this.diff.path)
			: null;
		const opened =
			path === null ? null : await this.#readReversed(loaded, path);
		if (!current()) return;

		this.#pending = null;
		this.#requested = request.pair;
		this.details.show(loaded);
		if (opened && path !== null && fileUnchanged()) {
			this.diff.show({ source: request.pair, path }, opened);
			return;
		}

		const selected = fileUnchanged()
			? path
			: reversedPath(loaded.files, this.diff.path);
		if (selected === null) this.diff.close();
		else await this.diff.reload(selected, this.options());
	}

	async #readReversed(loaded: LoadedComparison, path: FileKey) {
		const options = this.options();
		try {
			const [diff] = await readFile({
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
