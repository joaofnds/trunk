import { itemAt, lastItem } from "./item-at.js";

export function initials(name: string): string {
	const words = name.trim().split(/\s+/).filter(Boolean);
	if (words.length === 0) return "";

	const initialed =
		words.length === 1 ? words : [itemAt(words, 0), lastItem(words)];

	return initialed.map(firstCharacter).join("").toUpperCase();
}

/** An index would take half of an emoji or a letter stored as two code units. */
function firstCharacter(word: string): string {
	return itemAt(Array.from(word), 0);
}
