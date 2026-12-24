export type ResolvedHashes = Record<string, string | undefined>;
type ResolveHashes = (hashes: readonly string[]) => Promise<ResolvedHashes>;

const LOOKUP_BATCH_SIZE = 128;

/** The commits that hashes stand for, asked for together when several comments
 *  appear at once and kept until the lookup's owner drops it, as it does when
 *  the repository changes. */
export class CommitHashLookups {
	readonly #answers = new Map<string, Promise<string | undefined>>();
	#queued: string[] = [];
	#batch: Promise<ResolvedHashes> | undefined;

	constructor(private readonly lookup: ResolveHashes) {}

	async resolve(hashes: readonly string[]): Promise<ResolvedHashes> {
		const answers = await Promise.all(
			hashes.map(async (hash) => {
				const oid = await this.#resolve(hash);
				return [hash, oid];
			}),
		);
		return Object.fromEntries(answers);
	}

	#resolve(hash: string): Promise<string | undefined> {
		const known = this.#answers.get(hash);
		if (known) return known;

		const answer = this.#ask(hash);
		this.#answers.set(hash, answer);
		return answer;
	}

	async #ask(hash: string): Promise<string | undefined> {
		this.#queued.push(hash);
		this.#batch ??= Promise.resolve().then(() => this.#flush());
		try {
			const resolved = await this.#batch;
			return resolved[hash];
		} catch (error) {
			this.#answers.delete(hash);
			throw error;
		}
	}

	async #flush(): Promise<ResolvedHashes> {
		const hashes = this.#queued;
		this.#queued = [];
		this.#batch = undefined;

		const resolved: ResolvedHashes = {};
		for (let at = 0; at < hashes.length; at += LOOKUP_BATCH_SIZE) {
			const batch = hashes.slice(at, at + LOOKUP_BATCH_SIZE);
			const found = await this.lookup(batch);
			Object.assign(resolved, found);
		}
		return resolved;
	}
}
