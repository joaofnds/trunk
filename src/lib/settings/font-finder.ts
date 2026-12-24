import { extendedMatch, Fzf } from "fzf";
import type { FontFamily } from "../command-replies.js";
import type { FontRole } from "./page-fonts.svelte.js";

/** A font the user can choose. One without a family is the default. */
interface FontChoice {
	readonly label: string;
	readonly family: string | undefined;
}

/** What each font's default is called. */
const DEFAULTS: Record<FontRole, string> = {
	interface: "Default",
	text: "Same as interface",
	monospace: "Default",
};

/** `family` as a choice for `role`, or its default when it is undefined. */
export function fontChoice(
	role: FontRole,
	family: string | undefined,
): FontChoice {
	return { label: family ?? DEFAULTS[role], family };
}

/** Finds the fonts whose name matches a query, best first. An empty query
 *  finds all of them, led by the one in use, so that taking the first changes
 *  nothing. Where no installed family is known, the name typed is a choice. */
export function createFontFinder(
	role: FontRole,
	current: string | undefined,
	installed: readonly FontFamily[],
): (query: string) => readonly FontChoice[] {
	const families = new Set([
		current,
		undefined,
		...inOrder(role, installed).map(({ name }) => name),
	]);
	const choices = Array.from(families).map((family) =>
		fontChoice(role, family),
	);
	const finder = new Fzf(choices, {
		selector: ({ label }) => label,
		match: extendedMatch,
		casing: "case-insensitive",
	});

	return (query) => {
		const typed = query.trim();
		if (installed.length === 0 && typed !== "") {
			return [fontChoice(role, typed)];
		}

		return finder.find(typed).map(({ item }) => item);
	};
}

/** The monospace families before the rest where the font is for code. */
function inOrder(
	role: FontRole,
	installed: readonly FontFamily[],
): readonly FontFamily[] {
	if (role !== "monospace") return installed;

	return [
		...installed.filter(({ monospace }) => monospace),
		...installed.filter(({ monospace }) => !monospace),
	];
}
