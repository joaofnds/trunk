/** The map keeps the least recent first. */
export function keepRecent<Key, Value>(
	recent: Map<Key, Value>,
	{ key, value }: { readonly key: Key; readonly value: Value },
	capacity: number,
): void {
	recent.delete(key);
	recent.set(key, value);

	for (const oldest of recent.keys()) {
		if (recent.size <= capacity) return;

		recent.delete(oldest);
	}
}
