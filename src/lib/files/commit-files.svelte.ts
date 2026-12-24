import { errorMessage } from "../error-report.js";

/** Where the read of a commit's files stands. */
export type FilesRead<F> =
	| { readonly status: "loading" }
	| { readonly status: "ready"; readonly files: readonly F[] }
	| { readonly status: "failed"; readonly message: string };

/** The files one commit names, read for the commit last asked about, so the
 *  answer for a commit the reader moved on from is dropped. */
export class CommitFiles<F> {
	readonly #read: (commit: string) => Promise<readonly F[]>;
	readonly #failure: string;
	#state = $state.raw<FilesRead<F> | null>(null);
	/** The commit whose files are listed or being read, and that read. */
	#listing: {
		readonly commit: string;
		readonly read: Promise<void>;
	} | null = null;
	/** Counts the reads, so one the reader moved on from is dropped. */
	#reads = 0;

	constructor(props: {
		read: (commit: string) => Promise<readonly F[]>;
		/** What the read says went wrong where the error names nothing. */
		failure: string;
	}) {
		this.#read = props.read;
		this.#failure = props.failure;
	}

	/** Where the read stands, or null while no commit's files are asked for. */
	get state(): FilesRead<F> | null {
		return this.#state;
	}

	/** Reads the files of `commit`, unless they are listed or being read already. */
	list(commit: string): Promise<void> {
		const listing = this.#listing;
		if (listing?.commit === commit) return listing.read;

		const read = this.#readFiles(commit);
		this.#listing = { commit, read };
		return read;
	}

	/** Reads the files of `commit` again, as after a read that failed. */
	retry(commit: string): Promise<void> {
		this.#listing = null;
		return this.list(commit);
	}

	/** Forgets the files, and drops a read under way. */
	clear(): void {
		this.#reads++;
		this.#listing = null;
		this.#state = null;
	}

	async #readFiles(commit: string): Promise<void> {
		const read = ++this.#reads;
		this.#state = { status: "loading" };

		try {
			const files = await this.#read(commit);
			if (read !== this.#reads) return;

			this.#state = { status: "ready", files };
		} catch (e) {
			if (read !== this.#reads) return;

			this.#state = {
				status: "failed",
				message: errorMessage(e, this.#failure),
			};
		}
	}
}
