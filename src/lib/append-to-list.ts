/** Adds `item` to the list kept under `key`, starting the list where there is none. */
export function appendToList<Key, Item>(
	lists: Map<Key, Item[]>,
	key: Key,
	item: Item,
): void {
	const list = lists.get(key);
	if (list) list.push(item);
	else lists.set(key, [item]);
}
