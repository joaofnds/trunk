import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff, FileStatus } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { type ContentMode, modeFor } from "../files/diff-modes.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import {
	failedWith,
	failureOf,
	LOADING,
	READY,
	type ReadStatus,
} from "../read-status.js";
import { sameData } from "../same-data.js";
import {
	type LoadedDiff,
	loadedDiffFor,
	noLoadedDiffs,
	withLoadedDiff,
} from "./loaded-diffs.js";

interface RevisionFile<Source> {
	readonly source: Source;
	readonly path: FileKey;
}

export interface RevisionFileRequest<Source> extends RevisionFile<Source> {
	readonly repository: string;
	readonly options: DiffRequestOptions;
}

interface RevisionView<Source> {
	readonly repository: () => string | null;
	readonly source: () => Source | null;
	readonly files: () => readonly FileStatus[];
	readonly options: () => DiffRequestOptions;
	readonly read: (
		request: RevisionFileRequest<Source>,
	) => Promise<FileDiff | null>;
	readonly onError?: (error: unknown) => void;
}

interface OpenRevisionFile {
	readonly path: FileKey;
	readonly read: ReadStatus;
}

export class RevisionDiff<Source> {
	#loaded = $state.raw(noLoadedDiffs<Source>());
	#open = $state.raw<OpenRevisionFile | null>(null);
	#generation = 0;
	readonly path = $derived(this.#open?.path ?? null);
	readonly loading = $derived(this.#open?.read.status === "loading");
	readonly error = $derived(failureOf(this.#open?.read));

	constructor(private readonly view: RevisionView<Source>) {}

	get mode(): ContentMode | null {
		const held = this.#held;

		return held === undefined ? null : modeFor(held.options);
	}

	get file(): FileDiff | null {
		return this.#held?.diff ?? null;
	}

	get listed(): FileStatus | null {
		return this.path === null ? null : this.#listedAt(this.path);
	}

	get #held(): LoadedDiff | undefined {
		return this.path === null ? undefined : this.#loadedAt(this.path);
	}

	#loadedAt(path: FileKey): LoadedDiff | undefined {
		return loadedDiffFor(this.#loaded, { source: this.view.source(), path });
	}

	#listedAt(path: FileKey): FileStatus | null {
		return this.view.files().find((file) => fileKey(file) === path) ?? null;
	}

	#select(open: OpenRevisionFile | null) {
		this.#generation++;
		this.#open = open;
	}

	close() {
		this.#select(null);
	}

	reset() {
		this.close();

		this.#loaded = noLoadedDiffs();
	}

	async open(path: FileKey) {
		if (this.path === path || this.reuse(path)) return;

		await this.reload(path);
	}

	reuse(path: FileKey) {
		const loaded = this.#loadedAt(path);
		if (!loaded || !sameData(loaded.options, this.view.options())) return false;

		this.#select({ path, read: READY });

		return true;
	}

	remember(slot: RevisionFile<Source>, loaded: LoadedDiff) {
		this.#loaded = withLoadedDiff(this.#loaded, slot, loaded);
	}

	show(
		slot: RevisionFile<Source>,
		result: LoadedDiff | { readonly error: string },
	) {
		const path = slot.path;
		if ("error" in result) {
			this.#select({ path, read: failedWith(result.error) });
			return;
		}

		this.#select({ path, read: READY });
		this.remember(slot, result);
	}

	/** Whether the file on show is still the one shown when it was asked. */
	intent(): () => boolean {
		const generation = this.#generation;
		const repository = this.view.repository();

		return () =>
			generation === this.#generation && repository === this.view.repository();
	}

	#request(path: FileKey, options: DiffRequestOptions) {
		const repository = this.view.repository();
		const source = this.view.source();
		if (!repository || !source) return null;

		const generation = this.#generation;

		return {
			request: { repository, source, path, options },
			current: () =>
				generation === this.#generation &&
				repository === this.view.repository() &&
				source === this.view.source() &&
				path === this.path,
		};
	}

	async reconcile() {
		const path = this.path;
		if (path === null) return;

		if (this.#listedAt(path) === null) {
			this.close();
			return;
		}

		await this.reload(path);
	}

	async reread() {
		if (this.path !== null) await this.reload(this.path);
	}

	async fullFile(path: FileKey) {
		if (path !== this.path) return null;

		const options = { ...this.view.options(), showFullFile: true };
		const read = this.#request(path, options);
		if (!read) return null;

		return fileFromCurrentRead(this.view.read(read.request), read.current);
	}

	async reload(path: FileKey) {
		const options = this.view.options();
		this.#select({ path, read: READY });
		const read = this.#request(path, options);
		if (!read) return;

		this.#open = { path, read: LOADING };

		try {
			const diff = await this.view.read(read.request);
			if (!read.current()) return;

			const loaded = { diff, options };
			this.remember(read.request, loaded);
			this.#open = { path, read: READY };

			return loaded;
		} catch (error) {
			if (!read.current()) return;

			this.#open = {
				path,
				read: failedWith(errorMessage(error, "Failed to load diff")),
			};
			this.view.onError?.(error);

			return;
		}
	}
}

export async function fileFromCurrentRead(
	request: Promise<FileDiff | null>,
	requestIsCurrent: () => boolean,
): Promise<FileDiff | null> {
	try {
		const file = await request;
		return requestIsCurrent() ? file : null;
	} catch (error) {
		if (!requestIsCurrent()) return null;

		throw error;
	}
}
