async function saveUnexplained(
	work: () => Promise<number>,
	say: (words: string) => void,
) {
	work().catch(() => say("Could not save"));
	work().catch((): number => {
		say("Could not save");

		return 0;
	});
	try {
		await work();
	} catch {
		say("Could not save");
	}
	try {
		await work();
	} catch {
		say(`Could not save ${work.name}`);
	} finally {
		say("Done");
	}
}
