import type { DiffRequestOptions } from "../../lib/command-arguments.js";
import type { FileDiff } from "../../lib/command-replies.js";
import type { FileAtCommit } from "../../lib/history/file-history.js";
import type {
	FileVersions,
	VersionContent,
} from "../../lib/history/file-version.svelte.js";
import { anObjectId } from "./object-ids.js";

interface Asked {
	readonly file: FileAtCommit;
	readonly options: DiffRequestOptions;
}

/** The versions it was seeded with, and every read it was asked for. Held reads
 *  wait until the test lets them go. */
export class FakeFileVersions implements FileVersions {
	readonly asked: Asked[] = [];
	readonly #contents = new Map<string, VersionContent>();
	readonly #failures = new Map<string, string>();
	#held: (() => void)[] | null = null;

	seed(file: FileAtCommit, content = aVersionContent(file)): void {
		this.#contents.set(keyOf(file), content);
	}

	failOn(file: FileAtCommit, message: string): void {
		this.#failures.set(keyOf(file), message);
	}

	/** Makes every read from now on wait for a release. */
	hold(): void {
		this.#held ??= [];
	}

	/** Answers the held reads, the last one asked first. */
	releaseLatestFirst(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held.reverse()) answer();
	}

	reset(): void {
		this.asked.length = 0;
		this.#contents.clear();
		this.#failures.clear();
		this.#held = null;
	}

	async contentOf(
		file: FileAtCommit,
		options: DiffRequestOptions,
	): Promise<VersionContent> {
		this.asked.push({ file, options });
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const failure = this.#failures.get(keyOf(file));
		if (failure !== undefined) throw new Error(failure);

		const content = this.#contents.get(keyOf(file));
		if (content === undefined) throw new Error(`no version ${keyOf(file)}`);
		return content;
	}
}

function keyOf(file: FileAtCommit): string {
	return JSON.stringify([file.commit, file.path]);
}

/** What `file`'s commit did to it, with every field filled in, so a test names
 *  only what it reads. */
export function aVersionContent(
	file: FileAtCommit,
): VersionContent & { readonly file: FileDiff } {
	const diff: FileDiff = {
		path: file.path,
		old_path: null,
		status: "Modified",
		untracked: false,
		is_binary: false,
		old_size: 120,
		new_size: 128,
		old_id: anObjectId("0ld0000000000000000000000000000000000000"),
		new_id: anObjectId("new0000000000000000000000000000000000000"),
		hunks: [],
	};
	return {
		detail: {
			oid: file.commit,
			short_oid: file.commit.slice(0, 7),
			summary: `Change ${file.commit.slice(0, 7)}`,
			body: null,
			message: `Change ${file.commit.slice(0, 7)}`,
			author_name: "Ana Lima",
			author_email: "ana@example.com",
			author_timestamp: 1_765_000_000,
			committer_name: "Ana Lima",
			committer_email: "ana@example.com",
			committer_timestamp: 1_765_000_000,
			parent_oids: [],
			is_stash: false,
		},
		file: diff,
	};
}
