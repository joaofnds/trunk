import { CoalescedTask } from "../coalesced-task.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import {
	type CouldNot,
	errorMessage,
	reportErrorToast,
} from "../error-report.js";
import { type ContentMode, modeFor } from "../files/diff-modes.js";
import type { FileKey } from "../files/file-status.js";
import { failedForNoConnection } from "../machines/no-connection.js";
import { sameData } from "../same-data.js";
import type { Scheduler } from "../scheduler.js";
import { fileFromCurrentRead } from "./revision-diff.svelte.js";

type ReadCause = "opened" | "reread" | "repository changed";

interface LiveFile {
	readonly path: FileKey;
}

interface ReadLines {
	readonly file: FileDiff | null;
	readonly mode: ContentMode;
}

interface OpenLiveFile<File extends LiveFile> {
	readonly selected: File;
	readonly lines: ReadLines | null;
	readonly error: string | null;
}

interface LiveFileRead<File extends LiveFile> {
	readonly file: File;
	readonly options: DiffRequestOptions;
	readonly cause: ReadCause;
	readonly generation: number;
}

interface LiveFileView<File extends LiveFile> {
	readonly scheduler: Scheduler;
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly read: (
		repository: string,
		file: File,
		options: DiffRequestOptions,
	) => Promise<FileDiff | null>;
	readonly reads: (file: File) => boolean;
	readonly couldNotOpen: (file: File) => CouldNot;
	readonly keepsLinesOnFailure: boolean;
}

/** Every read goes through one coalesced owner, so a burst of changes puts
 *  no two reads of the same file in flight. */
export class LiveFileDiff<File extends LiveFile> {
	#open = $state.raw<OpenLiveFile<File> | null>(null);
	#pending = $state.raw<LiveFileRead<File> | null>(null);
	// Each selection and each read the user asked for advances it, so a read in flight
	// when they leave the file is dropped, even once they return to it.
	#generation = 0;
	readonly #reading: CoalescedTask;
	readonly selected = $derived(this.#open?.selected ?? null);
	readonly file = $derived(this.#open?.lines?.file ?? null);
	readonly mode = $derived(this.#open?.lines?.mode ?? null);
	readonly error = $derived(this.#open?.error ?? null);
	readonly loading = $derived(this.#pending !== null);

	constructor(private readonly view: LiveFileView<File>) {
		this.#reading = new CoalescedTask(view.scheduler, () => this.#read());
	}

	select(file: File | null) {
		this.#generation += 1;
		this.#pending = null;
		this.#open =
			file === null ? null : { selected: file, lines: null, error: null };
	}

	close() {
		this.select(null);
	}

	async open(file: File) {
		this.select(file);

		await this.#readNow("opened");
	}

	async reread() {
		await this.#readNow("reread");
	}

	readAfterChange(): CoalescedTask | null {
		return this.#prepare("repository changed") ? this.#reading : null;
	}

	async fullFile(path: FileKey): Promise<FileDiff | null> {
		const file = this.selected;
		const repository = this.view.repository();
		if (file?.path !== path || !this.view.reads(file) || repository === null) {
			return null;
		}

		const generation = this.#generation;
		const options = { ...this.view.options(), showFullFile: true };

		return fileFromCurrentRead(
			this.view.read(repository, file, options),
			() =>
				generation === this.#generation &&
				repository === this.view.repository(),
		);
	}

	dispose() {
		this.#generation += 1;
		this.#reading.dispose();
	}

	async #readNow(cause: ReadCause) {
		if (this.#prepare(cause)) await this.#reading.run();
	}

	#prepare(cause: ReadCause): boolean {
		const open = this.#open;
		if (open === null || !this.view.reads(open.selected)) return false;

		if (cause !== "repository changed") {
			this.#generation += 1;
			this.#open = { ...open, error: null };
		}
		this.#pending = {
			file: open.selected,
			options: this.view.options(),
			cause,
			generation: this.#generation,
		};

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
			const file = await this.view.read(repository, read.file, read.options);
			if (isCurrent()) this.#show(file, read);
		} catch (error) {
			if (isCurrent()) this.#fail(error, read);
		} finally {
			if (this.#pending === read) this.#pending = null;
		}
	}

	#show(
		read: FileDiff | null,
		{ file: selected, options }: LiveFileRead<File>,
	) {
		// A fresh object, even of identical data, resets the pane's selection and
		// folds. Every index write reads the open file again, so only a real change
		// may replace it.
		const file = sameData(this.file, read) ? this.file : read;
		this.#open = {
			selected,
			lines: { file, mode: modeFor(options) },
			error: null,
		};
	}

	#fail(error: unknown, { cause, file }: LiveFileRead<File>) {
		if (cause === "repository changed" && failedForNoConnection(error)) return;

		if (cause === "opened") {
			reportErrorToast(error, this.view.couldNotOpen(file));
		}
		const kept = this.view.keepsLinesOnFailure ? this.#open?.lines : null;
		this.#open = {
			selected: file,
			lines: kept ?? null,
			error: errorMessage(error, "Could not load the diff"),
		};
	}
}
