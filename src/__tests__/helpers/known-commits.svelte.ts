/** The commits a repository holds, which a fetch can add to. */
export class KnownCommits {
	#oids = $state.raw<readonly string[]>([]);
	readonly visited: string[] = [];

	constructor(...oids: readonly string[]) {
		this.#oids = oids;
	}

	async resolve(hashes: readonly string[]): Promise<Record<string, string>> {
		const oids = this.#oids;
		return Object.fromEntries(
			hashes.flatMap((hash) =>
				oids.filter((oid) => oid.startsWith(hash)).map((oid) => [hash, oid]),
			),
		);
	}

	navigate(oid: string): void {
		this.visited.push(oid);
	}

	become(...oids: readonly string[]): void {
		this.#oids = oids;
	}
}
