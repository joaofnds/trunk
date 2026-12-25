import type { FileStatus } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { FileHistories } from "./file-history.js";

export type FilesRead =
	| { readonly status: "loading" }
	| { readonly status: "ready"; readonly files: readonly FileStatus[] }
	| { readonly status: "failed"; readonly message: string };

export class CommitFiles {
	readonly #histories: FileHistories;
	#state = $state.raw<FilesRead | null>(null);
	#listing: {
		readonly commit: string;
		readonly read: Promise<void>;
	} | null = null;
	/** Counts the reads, so one the reader moved on from is dropped. */
	#reads = 0;

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

	get state(): FilesRead | null {
		return this.#state;
	}

	list(commit: string): Promise<void> {
		const listing = this.#listing;
		if (listing?.commit === commit) return listing.read;

		const read = this.#readFiles(commit);
		this.#listing = { commit, read };
		return read;
	}

	retry(commit: string): Promise<void> {
		this.#listing = null;
		return this.list(commit);
	}

	clear(): void {
		this.#reads++;
		this.#listing = null;
		this.#state = null;
	}

	async #readFiles(commit: string): Promise<void> {
		const read = ++this.#reads;
		this.#state = { status: "loading" };

		try {
			const files = await this.#histories.filesOf(commit);
			if (read !== this.#reads) return;

			this.#state = { status: "ready", files };
		} catch (e) {
			if (read !== this.#reads) return;

			this.#state = {
				status: "failed",
				message: errorMessage(e, "Could not list the commit's files"),
			};
		}
	}
}
