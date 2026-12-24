export function copies(names: ReadonlySet<string>): readonly unknown[] {
	return [
		[...names],
		[...names].sort(),
		[...new Set("trunk")],
		[
			...Array.from(names, (name) => ({
				name,
			})),
		],
	];
}
