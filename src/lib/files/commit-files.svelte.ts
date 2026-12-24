import { errorMessage } from "../error-report.js";

export type FilesRead<F> =
	| { readonly status: "loading" }
	| { readonly status: "ready"; readonly files: readonly F[] }
	| { readonly status: "failed"; readonly message: string };

export class CommitFiles<F> {
	readonly #read: (commit: string) => Promise<readonly F[]>;
	readonly #failure: string;
	#state = $state.raw<FilesRead<F> | null>(null);
	#listing: {
		readonly commit: string;
		readonly read: Promise<void>;
	} | null = null;
	/** Counts the reads, so one the reader moved on from is dropped. */
	#reads = 0;

	constructor(props: {
		read: (commit: string) => Promise<readonly F[]>;
		failure: string;
	}) {
		this.#read = props.read;
		this.#failure = props.failure;
	}

	get state(): FilesRead<F> | null {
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
