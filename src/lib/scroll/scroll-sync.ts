/** Pans the columns it is attached to as one: each gives its `scrollLeft` to the
 *  others. */
export function createHorizontalScrollSync(): (
	node: HTMLElement,
) => () => void {
	const cols: Set<HTMLElement> = new Set();
	const written = new WeakMap<HTMLElement, number>();
	let syncing = false;

	return (node) => {
		cols.add(node);

		function onScroll() {
			if (syncing) return;

			// The scroll event for an offset this sync wrote arrives a frame later,
			// when the column it came from may have moved on. Mirrored back, it
			// drags that column to where it was, and every per-frame scroll stalls.
			// Each event consumes the entry, or a later scroll by the user back to
			// that same offset would be taken for the echo too.
			const echo = written.get(node);
			written.delete(node);
			if (echo === node.scrollLeft) return;

			syncing = true;
			for (const col of cols) {
				if (col === node) continue;

				col.scrollLeft = node.scrollLeft;
				written.set(col, col.scrollLeft);
			}
			syncing = false;
		}

		node.addEventListener("scroll", onScroll);

		return () => {
			node.removeEventListener("scroll", onScroll);
			cols.delete(node);
		};
	};
}
