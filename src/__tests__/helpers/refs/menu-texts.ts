export function menuTexts(
	groups: readonly (readonly { text: string }[])[],
): string[][] {
	return groups.map((group) => group.map((entry) => entry.text));
}
