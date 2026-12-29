export function settles(promise: Promise<unknown>): () => boolean {
	let settled = false;
	promise.then(
		() => {
			settled = true;
		},
		() => {
			settled = true;
		},
	);

	return () => settled;
}

export function turnOfTheEventLoop(): Promise<void> {
	return new Promise((resolve) => setImmediate(resolve));
}
