import { extendedMatch, Fzf } from "fzf";
import type { FontFamily } from "../command-replies.js";
import type { FontRole } from "./page-fonts.svelte.js";

/** A font the user can choose. One without a family is the default. */
interface FontChoice {
	readonly label: string;
	readonly family: string | undefined;
}

const DEFAULTS: Record<FontRole, string> = {
	interface: "Default",
	text: "Same as interface",
	monospace: "Default",
};

export function fontChoice(
	role: FontRole,
	family: string | undefined,
): FontChoice {
	return { label: family ?? DEFAULTS[role], family };
}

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
