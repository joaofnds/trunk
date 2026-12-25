import type { DiffRequestOptions } from "../command-arguments.js";
import type { CommitDetail, FileDiff } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { ContentMode } from "../files/diff-modes.js";
import { gitPathArgument } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import type { FileAtCommit } from "./file-history.js";

export interface VersionContent {
	readonly detail: CommitDetail;
	readonly file: FileDiff | null;
}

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
		const [detail, diff] = await Promise.all([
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
		return { detail, file: diff };
	}
}

interface Asked {
	readonly file: FileAtCommit;
	readonly options: DiffRequestOptions;
}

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

	get shown(): FileAtCommit | null {
		return this.#shown;
	}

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

	retry(): Promise<void> {
		const asked = this.#asked;
		if (asked === null) return Promise.resolve();

		return this.read(asked.file, asked.options);
	}
}
