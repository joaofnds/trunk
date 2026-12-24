import { onTestFinished } from "vitest";

/** Every event of `types` that reaches the document, oldest first, from now
 *  until the test ends. */
export function eventsReachingDocument<T extends keyof DocumentEventMap>(
	types: readonly T[],
): readonly DocumentEventMap[T][] {
	const seen: DocumentEventMap[T][] = [];
	const listening = new AbortController();
	onTestFinished(() => listening.abort());
	for (const type of types) {
		document.addEventListener(type, (event) => seen.push(event), {
			signal: listening.signal,
		});
	}

	return seen;
}
