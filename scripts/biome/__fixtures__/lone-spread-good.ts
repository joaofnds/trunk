export function joined(names: ReadonlySet<string>): readonly unknown[] {
	return [
		Array.from(names),
		["main", ...names],
		[...names, "main"],
		[...names, ...names],
		[names],
		[],
		Math.max(...Array.from(names, Number)),
		{ ...names },
	];
}
