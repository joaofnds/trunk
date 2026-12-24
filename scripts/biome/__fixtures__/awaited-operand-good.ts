export async function read(
	count: () => Promise<number>,
	names: () => Promise<string[]>,
): Promise<readonly unknown[]> {
	const shown = await names();
	const known = shown.length > 2 ? await count() : 0;
	if (await count()) return [];

	return [shown[0], !known, { known: await count() }];
}
