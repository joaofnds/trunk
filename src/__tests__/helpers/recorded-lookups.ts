export class RecordedLookups {
	readonly asked: (readonly string[])[] = [];
	failing = false;

	readonly lookup = async (hashes: readonly string[]) => {
		this.asked.push(hashes);
		if (this.failing) throw new Error("repository busy");

		return Object.fromEntries(hashes.map((hash) => [hash, `${hash}-full`]));
	};
}
