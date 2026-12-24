export async function read(
	names: () => Promise<string[]>,
): Promise<readonly unknown[]> {
	for (const name of await names()) console.log(name);

	return [
		await names(),
		String(await names()),
		`${await names()}`,
		["main", ...(await names())],
	];
}
