import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { cssOf } from "../../../../scripts/frontend-sources.js";

export const root = resolve(process.cwd(), "src");

export function files(dir: string, extension: string): string[] {
	return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) return files(full, extension);

		return entry.name.endsWith(extension) ? [full] : [];
	});
}

const named = (extension: string) =>
	files(root, extension).map((file) => relative(root, file));

export const components = named(".svelte");
export const stylesheets = named(".css");

export const sources = [...components, ...stylesheets, ...named(".ts")].filter(
	(file) => !file.endsWith(".test.ts") && !file.startsWith("__tests__/"),
);

export const callers = components.filter((file) => !file.startsWith("lib/ui/"));

export const sourceOf = (file: string) =>
	readFileSync(join(root, file), "utf8");

export const stylesOf = (file: string) =>
	cssOf(file, { source: sourceOf(file) });
