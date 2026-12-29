export async function hear(work: () => Promise<void>, done: () => void) {
	work().catch((error: unknown) => console.error(error));
	const answer = await work().catch(() => null);
	await Promise.allSettled([work()]);
	void work().then(() => {});
	try {
		done();
	} catch (error) {
		console.error(error);
	}
	try {
		done();
	} catch {
		// The last answer stays: this one says nothing about it.
	}

	return answer;
}
