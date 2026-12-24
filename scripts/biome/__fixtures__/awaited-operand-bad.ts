export async function read(
	count: () => Promise<number>,
	names: () => Promise<string[]>,
): Promise<readonly unknown[]> {
	const known = 2;

	return [
		(await names()).length,
		(await names())[0],
		(await names()).sort(),
		!(await count()),
		(await count()) === known,
		known === (await count()),
		known + (await count()),
		(await count()) || known,
		known > 1 && (await count()),
		(await count()) ?? known,
	];
}
