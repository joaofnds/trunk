async function saveExplained(
	work: () => Promise<number>,
	say: (words: string) => void,
) {
	work().catch((error: unknown) => say(`Could not save: ${error}`));
	const answer = await work().catch(() => 0);
	try {
		await work();
	} catch (error) {
		say(`Could not save: ${error}`);
	}
	try {
		await work();
	} catch {
		return answer;
	}

	return 0;
}
