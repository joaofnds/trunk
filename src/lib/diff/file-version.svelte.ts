import type { DiffRequestOptions } from "../command-arguments.js";
import type { CommitDetail, FileDiff } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { type ContentMode, modeFor } from "../files/diff-modes.js";
import { type FileKey, gitPathArgument } from "../files/file-status.js";
import type { FileAtCommit } from "../history/file-history.js";
import { safeInvoke } from "../invoke.js";
import {
	failedWith,
	failureOf,
	LOADING,
	READY,
	type ReadStatus,
} from "../read-status.js";
import type { PanelDiff } from "./panel-diff.js";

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

interface AskedVersion {
	readonly file: FileAtCommit;
	readonly options: DiffRequestOptions;
	readonly read: ReadStatus;
}

interface ShownVersion {
	readonly file: FileAtCommit;
	readonly content: VersionContent;
	readonly mode: ContentMode;
}

export class VersionRead implements PanelDiff {
	readonly kind = "commit";
	readonly comparison = null;
	readonly listed = null;
	readonly emptyCommit = false;
	readonly superseded = false;
	readonly fullFile = null;
	readonly #versions: FileVersions;
	#asked = $state.raw<AskedVersion | null>(null);
	#shown = $state.raw<ShownVersion | null>(null);

	constructor(props: { versions: FileVersions }) {
		this.#versions = props.versions;
	}

	get path(): FileKey | null {
		return this.#shown?.file.path ?? null;
	}

	get file(): FileDiff | null {
		return this.#shown?.content.file ?? null;
	}

	get commitDetail(): CommitDetail | null {
		return this.#shown?.content.detail ?? null;
	}

	get mode(): ContentMode | null {
		return this.#shown?.mode ?? null;
	}

	get loading(): boolean {
		return this.#asked?.read.status === "loading";
	}

	get error(): string | null {
		return failureOf(this.#asked?.read);
	}

	async read(file: FileAtCommit, options: DiffRequestOptions): Promise<void> {
		const asked: AskedVersion = { file, options, read: LOADING };
		this.#asked = asked;

		try {
			const content = await this.#versions.contentOf(file, options);
			if (this.#asked !== asked) return;

			this.#shown = { file, content, mode: modeFor(options) };
			this.#asked = { ...asked, read: READY };
		} catch (e) {
			if (this.#asked !== asked) return;

			const message = errorMessage(
				e,
				"Could not read this version of the file",
			);
			this.#asked = { ...asked, read: failedWith(message) };
		}
	}

	retry(): Promise<void> {
		const asked = this.#asked;
		if (asked === null) return Promise.resolve();

		return this.read(asked.file, asked.options);
	}
}
