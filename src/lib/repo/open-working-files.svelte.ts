import { CoalescedTask } from "../coalesced-task.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import { LiveFileDiff } from "../diff/live-file-diff.svelte.js";
import type { Scheduler } from "../scheduler.js";
import {
	altersOpenFiles,
	type CurrentFile,
	readCurrentFile,
	readStagingFileDiff,
	type StagingFile,
} from "../staging/working-tree-file.js";

interface OpenWorkingFilesView {
	readonly scheduler: Scheduler;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
}

/** The files of the working tree that are open, and the reads that a change of
 *  the repository calls for in what shows them. */
export class OpenWorkingFiles {
	/** The file open from the staging panel. The merge editor reads a conflicted
	 *  one. */
	readonly staging: LiveFileDiff<StagingFile>;
	/** The file the finder opened. One that has gone, or stopped being readable,
	 *  drops its lines, so the user cannot select lines no longer in it. */
	readonly current: LiveFileDiff<CurrentFile>;
	/** The rendered Markdown reads its file for itself, so a change of the
	 *  repository has to tell it to. */
	readonly #rendered: CoalescedTask;
	#renderedReads = $state(0);

	constructor(view: OpenWorkingFilesView) {
		this.staging = new LiveFileDiff<StagingFile>({
			...view,
			read: readStagingFileDiff,
			reads: (file) => file.kind !== "conflicted",
			couldNotOpen: () => "Failed to load diff",
			keepsLinesOnFailure: true,
		});
		this.current = new LiveFileDiff<CurrentFile>({
			...view,
			read: readCurrentFile,
			reads: () => true,
			couldNotOpen: ({ path }) => `Could not open ${path}`,
			keepsLinesOnFailure: false,
		});
		this.#rendered = new CoalescedTask(view.scheduler, async () =>
			this.readRenderedAgain(),
		);
	}

	/** Grows each time the rendered Markdown has to be read again. */
	get renderedReads(): number {
		return this.#renderedReads;
	}

	readRenderedAgain(): void {
		this.#renderedReads += 1;
	}

	/** The reads that a change of `paths` calls for, for the caller to schedule. */
	readsAfter(paths: readonly string[]): CoalescedTask[] {
		if (!altersOpenFiles(paths, this.#paths())) return [];

		return [
			this.#rendered,
			this.staging.readAfterChange(),
			this.current.readAfterChange(),
		].filter((read) => read !== null);
	}

	dispose(): void {
		this.#rendered.dispose();
		this.staging.dispose();
		this.current.dispose();
	}

	#paths(): string[] {
		const staged = this.staging.selected;
		return [
			staged?.kind === "conflicted" ? undefined : staged?.path,
			this.current.selected?.path,
		].filter((path) => path !== undefined);
	}
}
