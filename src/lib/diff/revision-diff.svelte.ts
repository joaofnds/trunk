import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import { sameData } from "../same-data.js";
import {
	type LoadedDiff,
	loadedDiffFor,
	loadedModeFor,
	noLoadedDiffs,
	shownDiff,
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
	readonly files: () => readonly FileDiff[];
	readonly read: (
		request: RevisionFileRequest<Source>,
	) => Promise<readonly FileDiff[]>;
	readonly onError?: (error: unknown) => void;
}

export class RevisionDiff<Source> {
	#loaded = $state.raw(noLoadedDiffs<Source>());
	#path = $state<FileKey | null>(null);
	#loading = $state(false);
	#error = $state<string | null>(null);
	#generation = 0;

	constructor(private readonly view: RevisionView<Source>) {}

	get path() {
		return this.#path;
	}

	get loading() {
		return this.#loading;
	}

	get error() {
		return this.#error;
	}

	get mode() {
		if (!this.#path) return null;

		return loadedModeFor(this.#loaded, {
			source: this.view.source(),
			path: this.#path,
		});
	}

	get shown() {
		if (!this.#path) return [];

		return shownDiff(this.view.files(), this.#loaded, {
			source: this.view.source(),
			path: this.#path,
		});
	}

	#select(path: FileKey | null) {
		this.#generation++;
		this.#path = path;
		this.#loading = false;
		this.#error = null;
	}

	close() {
		this.#select(null);
	}

	reset() {
		this.close();

		this.#loaded = noLoadedDiffs();
	}

	async open(path: FileKey, options: DiffRequestOptions) {
		if (this.#path === path || this.reuse(path, options)) return;

		await this.reload(path, options);
	}

	reuse(path: FileKey, options: DiffRequestOptions) {
		const loaded = loadedDiffFor(this.#loaded, {
			source: this.view.source(),
			path,
		});
		if (!loaded || !sameData(loaded.options, options)) return false;

		this.#select(path);

		return true;
	}

	remember(slot: RevisionFile<Source>, loaded: LoadedDiff) {
		this.#loaded = withLoadedDiff(this.#loaded, slot, loaded);
	}

	show(
		slot: RevisionFile<Source>,
		result: LoadedDiff | { readonly error: string },
	) {
		this.#select(slot.path);

		if ("error" in result) this.#error = result.error;
		else this.remember(slot, result);
	}

	beginSwap() {
		const generation = ++this.#generation;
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
				path === this.#path,
		};
	}

	async reconcile(options: DiffRequestOptions) {
		const path = this.#path;
		if (path === null) return;

		if (!this.view.files().some((file) => fileKey(file) === path)) {
			this.close();
			return;
		}

		await this.reload(path, options);
	}

	/** Reads the file on show again, or nothing while none is. */
	async reread(options: DiffRequestOptions) {
		if (this.#path !== null) await this.reload(this.#path, options);
	}

	async fullFile(path: FileKey, options: DiffRequestOptions) {
		if (path !== this.#path) return null;

		const read = this.#request(path, { ...options, showFullFile: true });
		if (!read) return null;

		return fileFromCurrentRead(
			this.view.read(read.request),
			path,
			read.current,
		);
	}

	async reload(path: FileKey, options: DiffRequestOptions) {
		this.#select(path);
		const read = this.#request(path, options);
		if (!read) return;

		this.#loading = true;

		try {
			const files = await this.view.read(read.request);
			if (!read.current()) return;

			const loaded = { diff: files[0], options: { ...options } };
			this.remember(read.request, loaded);
			this.#loading = false;

			return loaded;
		} catch (error) {
			if (!read.current()) return;

			this.#loading = false;
			this.#error = errorMessage(error, "Failed to load diff");
			this.view.onError?.(error);

			return;
		}
	}
}

export async function fileFromCurrentRead(
	request: Promise<readonly FileDiff[]>,
	filePath: FileKey,
	requestIsCurrent: () => boolean,
): Promise<FileDiff | null> {
	try {
		const files = await request;
		if (!requestIsCurrent()) return null;

		return files.find((file) => file.path === filePath) ?? null;
	} catch (error) {
		if (!requestIsCurrent()) return null;

		throw error;
	}
}
