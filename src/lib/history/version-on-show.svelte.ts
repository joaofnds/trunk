import type { FileDiff } from "../command-replies.js";
import { CommitFiles, type FilesRead } from "../files/commit-files.svelte.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import type { FileHistories } from "./file-history.js";

/** A version of a file the reader reads: the file as one commit holds it, with
 *  that commit's change to it, at a line or from its top. */
export interface FileVersion {
	readonly commit: string;
	/** The file's path key in that commit. */
	readonly path: FileKey;
	readonly line: number | null;
}

/** The version of a file the reader reads, with the files its commit changed. */
export class VersionOnShow {
	readonly #commitFiles: CommitFiles<FileDiff>;
	#version = $state.raw<FileVersion | null>(null);

	constructor(histories: FileHistories) {
		this.#commitFiles = new CommitFiles({
			read: (commit) => histories.filesOf(commit),
			failure: "Could not list the commit's files",
		});
	}

	/** The version read, or null while the reader reads none. */
	get version(): FileVersion | null {
		return this.#version;
	}

	/** The files the version's commit changed, or null while none is read. */
	get commitFiles(): FilesRead<FileDiff> | null {
		return this.#commitFiles.state;
	}

	/** Shows `version`, and lists the files its commit changed where they are
	 *  not listed already. */
	show(version: FileVersion): Promise<void> {
		const current = this.#version;
		if (current === null || !sameVersion(current, version))
			this.#version = version;

		return this.#commitFiles.list(version.commit);
	}

	clear(): void {
		this.#version = null;
		this.#commitFiles.clear();
	}

	/** Reads the commit's files again, as after a read that failed. */
	async retryCommitFiles(): Promise<void> {
		if (this.#version === null) return;

		await this.#commitFiles.retry(this.#version.commit);
	}

	/** The path of the file listed `step` places from the one shown, or null
	 *  where the commit lists none there. */
	fileBeside(step: 1 | -1): FileKey | null {
		const version = this.#version;
		const listed = this.#commitFiles.state;
		if (version === null || listed?.status !== "ready") return null;

		const paths = listed.files.map(fileKey);
		const shown = paths.indexOf(version.path);
		return paths[shown + step] ?? null;
	}
}

export function sameVersion(a: FileVersion, b: FileVersion): boolean {
	return a.commit === b.commit && a.path === b.path && a.line === b.line;
}
