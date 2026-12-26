/** Adds the entry, or moves it, to the end of a map that keeps the least recent
 *  first, and drops the first one once the map holds more than `capacity`. */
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
