import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path/posix";
import { type AST, parse } from "svelte/compiler";
import { blanked, withoutComments } from "./source-text.js";

const SVELTE_SCRIPT = /(?<=<script\b(?:"[^"]*"|[^">])*>).*?(?=<\/script>)/gs;

export function sourcesUnder(root: string): Map<string, string> {
	return new Map(
		readdirSync(root, { recursive: true, encoding: "utf8" })
			.filter((path) => /\.(ts|svelte)$/.test(path))
			.filter((path) => !/\.(test|types)\.ts$|(^|\/)__tests__\//.test(path))
			.map((path) => [path, readFileSync(join(root, path), "utf8")]),
	);
}

export const NO_FEATURE = "";

export function featureOf(path: string): string {
	return dirname(path).split("/").slice(1).join("/");
}

export function codeOf(
	path: string,
	{ source }: { readonly source: string },
): string {
	if (!path.endsWith(".svelte")) return source;

	return scriptsIn(source)
		.map(({ start, end }) => source.slice(start, end))
		.join("\n");
}

export interface Span {
	readonly start: number;
	readonly end: number;
}

export function scriptsIn(component: string): Span[] {
	return Array.from(component.matchAll(SVELTE_SCRIPT)).map(
		({ 0: script, index }) => ({ start: index, end: index + script.length }),
	);
}

export function templateOf(
	path: string,
	{ source }: { readonly source: string },
): AST.Fragment | null {
	return path.endsWith(".svelte")
		? parse(source, { modern: true }).fragment
		: null;
}

export function cssOf(
	path: string,
	{ source }: { readonly source: string },
): string {
	if (!path.endsWith(".svelte")) return withoutComments(source);

	const style = parse(source, { modern: true }).css?.content;
	if (!style) return "";

	return blanked(source.slice(0, style.start)) + withoutComments(style.styles);
}
