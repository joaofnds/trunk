import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { itemAt } from "../src/lib/item-at.js";
import { lintReport } from "./biome/lint-report.js";
import { codeOf } from "./frontend-sources.js";

const ONE_RULE = {
	linter: {
		rules: { preset: "none", nursery: { noFloatingPromises: "error" } },
	},
};

/** Not `.svelte.ts`, which names a module written with runes. */
const SCRIPT = ".component.ts";

/**
 * Each statement of a component's script that starts work and drops its promise.
 *
 * Biome judges a call by its type, which it reads in TypeScript files alone, so each
 * script is linted as one, beside the modules it imports.
 */
export function droppedPromises(
	sources: ReadonlyMap<string, string>,
): string[] {
	const root = mkdtempSync(join(tmpdir(), "trunk-dropped-promises-"));
	try {
		const code = asTypeScript(sources);
		write(code, { root });

		return lintReport({ configDir: root, target: root })
			.map(({ location }) => ({
				script: relative(root, location.path),
				line: location.start.line,
			}))
			.filter(({ script }) => script.endsWith(SCRIPT))
			.map(({ script, line }) => {
				const lines = code.get(script)?.split("\n") ?? [];
				const statement = itemAt(lines, line - 1).trim();

				return `${script.replace(SCRIPT, ".svelte")}: ${statement}`;
			});
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
}

function asTypeScript(
	sources: ReadonlyMap<string, string>,
): ReadonlyMap<string, string> {
	return new Map(
		Array.from(sources, ([path, source]) => [
			path.replace(/\.svelte$/, SCRIPT),
			codeOf(path, { source }),
		]),
	);
}

function write(
	code: ReadonlyMap<string, string>,
	{ root }: { readonly root: string },
): void {
	writeFileSync(join(root, "biome.json"), JSON.stringify(ONE_RULE));
	for (const [path, text] of code) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), text);
	}
}
