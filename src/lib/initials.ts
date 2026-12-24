/** Derive up-to-two-letter initials from an author name, for avatar badges.
 *  First word + last word initials; a single word yields one letter. */
export function initials(name: string): string {
	const words = name.trim().split(/\s+/).filter(Boolean);
	if (words.length === 0) return "";

	const initialed =
		words.length === 1 ? words : [words[0], words[words.length - 1]];

	return initialed.map(firstCharacter).join("").toUpperCase();
}

/** An index would take half of an emoji or a letter stored as two code units. */
function firstCharacter(word: string): string {
	return Array.from(word)[0];
}
