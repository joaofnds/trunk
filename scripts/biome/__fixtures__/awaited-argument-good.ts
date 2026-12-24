export async function read(
	names: () => Promise<string[]>,
): Promise<readonly unknown[]> {
	const shown = await names();
	for (const name of shown) console.log(name);

	return [shown, String(shown), `${shown}`, ["main", ...shown]];
}
