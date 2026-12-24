import type { DiffRequestOptions } from "../command-arguments.js";
import type { CommitDetail, FileDiff } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { gitPathArgument } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import type { ContentMode } from "../types.js";
import type { FileAtCommit } from "./file-history.js";

/** A commit, and what it did to one file against its first parent, with every
 *  line of the file where a full-file read finds no line changed. */
export interface VersionContent {
	readonly detail: CommitDetail;
	readonly file: FileDiff | null;
}

/** Reads the version of a file a commit left. */
export interface FileVersions {
	contentOf(
		file: FileAtCommit,
		options: DiffRequestOptions,
	): Promise<VersionContent>;
}

export class GitFileVersions implements FileVersions {
	readonly #repoPath: string;

	constructor(repoPath: string) {
		this.#repoPath = repoPath;
	}

	async contentOf(
		file: FileAtCommit,
		options: DiffRequestOptions,
	): Promise<VersionContent> {
		const [detail, files] = await Promise.all([
			safeInvoke("get_commit_detail", {
				path: this.#repoPath,
				oid: file.commit,
			}),
			safeInvoke("file_version", {
				path: this.#repoPath,
				oid: file.commit,
				filePath: gitPathArgument(file.path),
				options,
			}),
		]);
		return { detail, file: files.at(0) ?? null };
	}
}

interface Asked {
	readonly file: FileAtCommit;
	readonly options: DiffRequestOptions;
}

/** The version on show: what was read of it last, and whether a read is under
 *  way or failed. A read the reader moved on from is dropped. */
export class VersionRead {
	readonly #versions: FileVersions;
	#content = $state.raw<VersionContent | null>(null);
	#shown = $state.raw<FileAtCommit | null>(null);
	#mode = $state<ContentMode | null>(null);
	#loading = $state(false);
	#error = $state<string | null>(null);
	#asked: Asked | null = null;
	#generation = 0;

	constructor(props: { versions: FileVersions }) {
		this.#versions = props.versions;
	}

	get content(): VersionContent | null {
		return this.#content;
	}

	/** The file the content is of. */
	get shown(): FileAtCommit | null {
		return this.#shown;
	}

	/** Whether the content was read as hunks or as the file whole. */
	get mode(): ContentMode | null {
		return this.#mode;
	}

	get loading(): boolean {
		return this.#loading;
	}

	get error(): string | null {
		return this.#error;
	}

	async read(file: FileAtCommit, options: DiffRequestOptions): Promise<void> {
		const generation = ++this.#generation;
		this.#asked = { file, options };
		this.#loading = true;
		this.#error = null;

		try {
			const content = await this.#versions.contentOf(file, options);
			if (generation !== this.#generation) return;

			this.#content = content;
			this.#shown = file;
			this.#mode = options.showFullFile ? "full" : "hunk";
		} catch (e) {
			if (generation !== this.#generation) return;

			this.#error = errorMessage(e, "Could not read this version of the file");
		} finally {
			if (generation === this.#generation) this.#loading = false;
		}
	}

	/** Reads again what was last asked for, as after a read that failed. */
	retry(): Promise<void> {
		const asked = this.#asked;
		if (asked === null) return Promise.resolve();

		return this.read(asked.file, asked.options);
	}
}
