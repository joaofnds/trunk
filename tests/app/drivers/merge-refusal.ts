export function mergeRefusal(summary: string): RegExp {
	return new RegExp(
		`^Interactive rebase can't replay merge commits\\. [0-9a-f]{7} ${summary} is a merge in this range\\.$`,
	);
}
