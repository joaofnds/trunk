import type { FileStatus } from "../command-replies.js";
import { CommitFiles, type FilesRead } from "../files/commit-files.svelte.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import type { FileHistories } from "./file-history.js";

export interface FileVersion {
	readonly commit: string;
	readonly path: FileKey;
	readonly line: number | null;
}

export class VersionOnShow {
	readonly #commitFiles: CommitFiles<FileStatus>;
	#version = $state.raw<FileVersion | null>(null);

	constructor(histories: FileHistories) {
		this.#commitFiles = new CommitFiles({
			read: (commit) => histories.filesOf(commit),
			failure: "Could not list the commit's files",
		});
	}

	get version(): FileVersion | null {
		return this.#version;
	}

	get commitFiles(): FilesRead<FileStatus> | null {
		return this.#commitFiles.state;
	}

	show(version: FileVersion): Promise<void> {
		const current = this.#version;
		if (current === null || !sameVersion(current, version)) {
			this.#version = version;
		}

		return this.#commitFiles.list(version.commit);
	}

	clear(): void {
		this.#version = null;
		this.#commitFiles.clear();
	}

	async retryCommitFiles(): Promise<void> {
		if (this.#version === null) return;

		await this.#commitFiles.retry(this.#version.commit);
	}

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
