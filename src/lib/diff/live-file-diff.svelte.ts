import { CoalescedTask } from "../coalesced-task.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import { errorMessage, reportErrorToast } from "../error-report.js";
import type { FileKey } from "../files/file-status.js";
import { failedForNoConnection } from "../machines/machine-connections.svelte.js";
import { sameData } from "../same-data.js";
import type { Scheduler } from "../scheduler.js";
import type { ContentMode } from "../types.js";
import { modeFor } from "./loaded-diffs.js";
import { fileFromCurrentRead } from "./revision-diff.svelte.js";

/** Why the file is read: the user opened it, something the user did reads it
 *  again, or the repository changed under it, which nobody asked for. */
type ReadCause = "opened" | "reloaded" | "repository changed";

interface LiveFile {
	readonly path: FileKey;
}

interface LiveFileRead<File extends LiveFile> {
	readonly file: File;
	readonly options: DiffRequestOptions;
	readonly cause: ReadCause;
	readonly generation: number;
}

export interface LiveFileView<File extends LiveFile> {
	readonly scheduler: Scheduler;
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly read: (
		repository: string,
		file: File,
		options: DiffRequestOptions,
	) => Promise<FileDiff[]>;
	/** Whether `file` is read here, as a file another view reads is not. */
	readonly reads: (file: File) => boolean;
	/** What the notice says of a file that could not be opened. */
	readonly couldNotOpen: (file: File) => string;
	/** Whether a read that fails leaves the lines of the last one on show. */
	readonly keepsLinesOnFailure: boolean;
}

/**
 * The diff of a file that can change while it is open, read again each time the
 * repository changes. Every read goes through one coalesced owner, so a burst of
 * changes puts no two reads of the same file in flight.
 */
export class LiveFileDiff<File extends LiveFile> {
	#selected = $state.raw<File | null>(null);
	#files = $state.raw<FileDiff[]>([]);
	#loading = $state(false);
	#error = $state<string | null>(null);
	#mode = $state<ContentMode | null>(null);
	// Each selection and each read the user asked for advances it, so a read in
	// flight when they leave the file is dropped, even once they return to it.
	#generation = 0;
	#pending: LiveFileRead<File> | null = null;
	readonly #reading: CoalescedTask;

	constructor(private readonly view: LiveFileView<File>) {
		this.#reading = new CoalescedTask(view.scheduler, () => this.#read());
	}

	get selected() {
		return this.#selected;
	}

	get files() {
		return this.#files;
	}

	get loading() {
		return this.#loading;
	}

	get error() {
		return this.#error;
	}

	get mode() {
		return this.#mode;
	}

	/** Names `file` as the one on show, with nothing read of it yet. */
	select(file: File | null) {
		this.#generation += 1;
		this.#pending = null;
		this.#selected = file;
		this.#files = [];
		this.#loading = false;
		this.#error = null;
		this.#mode = null;
	}

	close() {
		this.select(null);
	}

	async open(file: File) {
		this.select(file);

		await this.#readNow("opened", this.view.options());
	}

	async reload(options = this.view.options()) {
		await this.#readNow("reloaded", options);
	}

	/** The read a change in the repository calls for, for the caller to schedule,
	 *  or null with no file open to read. */
	readAfterChange(): CoalescedTask | null {
		return this.#prepare("repository changed", this.view.options())
			? this.#reading
			: null;
	}

	async fullFile(options: DiffRequestOptions): Promise<FileDiff | null> {
		const file = this.#selected;
		const repository = this.view.repository();
		if (file === null || !this.view.reads(file) || repository === null)
			return null;

		const generation = this.#generation;

		return fileFromCurrentRead(
			this.view.read(repository, file, { ...options, showFullFile: true }),
			file.path,
			() =>
				generation === this.#generation &&
				repository === this.view.repository(),
		);
	}

	dispose() {
		this.#generation += 1;
		this.#reading.dispose();
	}

	async #readNow(cause: ReadCause, options: DiffRequestOptions) {
		if (this.#prepare(cause, options)) await this.#reading.run();
	}

	#prepare(cause: ReadCause, options: DiffRequestOptions): boolean {
		const file = this.#selected;
		if (file === null || !this.view.reads(file)) return false;

		if (cause !== "repository changed") {
			this.#generation += 1;
			this.#error = null;
		}
		this.#pending = { file, options, cause, generation: this.#generation };
		this.#loading = true;

		return true;
	}

	async #read() {
		const read = this.#pending;
		const repository = this.view.repository();
		if (read === null || repository === null) return;

		const isCurrent = () =>
			read.generation === this.#generation &&
			repository === this.view.repository();

		try {
			const files = await this.view.read(repository, read.file, read.options);
			if (isCurrent()) this.#show(files, read.options);
		} catch (error) {
			if (isCurrent()) this.#fail(error, read);
		} finally {
			if (isCurrent()) this.#loading = false;
		}
	}

	#show(files: FileDiff[], options: DiffRequestOptions) {
		// A fresh array, even of identical data, resets the pane's selection and
		// folds. Every index write reads the open file again, so only a real change
		// may replace it.
		if (!sameData(this.#files, files)) this.#files = files;
		this.#mode = modeFor(options);
		this.#error = null;
	}

	#fail(error: unknown, { cause, file }: LiveFileRead<File>) {
		if (cause === "repository changed" && failedForNoConnection(error)) return;

		if (cause === "opened")
			reportErrorToast(error, this.view.couldNotOpen(file));
		if (!this.view.keepsLinesOnFailure) this.#files = [];
		this.#error = errorMessage(error, "Failed to load diff");
	}
}
