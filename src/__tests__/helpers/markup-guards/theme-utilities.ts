import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { __unstable__loadDesignSystem } from "tailwindcss";
import { root, stripped } from "./source-files.js";

const require = createRequire(import.meta.url);

/** The design system the app builds: Tailwind over theme.css and nothing else,
 *  so a class the reset removed generates no CSS here either. */
export const theme = await __unstable__loadDesignSystem(
	`@import "tailwindcss";\n${stripped(join(root, "theme.css"))}`,
	{
		base: root,
		loadStylesheet: async (id, base) => ({
			path: id,
			base,
			content: readFileSync(
				require.resolve(id === "tailwindcss" ? "tailwindcss/index.css" : id),
				"utf8",
			),
		}),
	},
);
const generated = new Map<string, boolean>();
export function utility(word: string): boolean {
	const known = generated.get(word);
	if (known !== undefined) return known;

	const result = theme.candidatesToCss([word])[0] !== null;
	generated.set(word, result);
	return result;
}
