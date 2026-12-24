import { spawnSync } from "node:child_process";
import {
	copyFileSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { onTestFinished } from "vitest";

const pluginDir = resolve(process.cwd(), "scripts/biome");
const biome = resolve(process.cwd(), "node_modules/.bin/biome");

interface Report {
	readonly diagnostics: readonly {
		readonly severity: string;
		readonly location: { readonly start: { readonly line: number } };
	}[];
}

export interface Finding {
	readonly severity: string;
	readonly line: number;
}

export function fixture(name: string): string {
	return join(pluginDir, "__fixtures__", name);
}

/** What the named plugins report in `file`, and nothing from the repository's
 *  own biome.json. A component's fixture is kept as `.svelte.txt`, out of reach
 *  of the repository's checks, and is linted under its real extension. */
export function lint(plugins: readonly string[], file: string): Finding[] {
	const dir = mkdtempSync(join(tmpdir(), "trunk-plugin-lint-"));
	onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
	writeFileSync(
		join(dir, "biome.json"),
		JSON.stringify({
			plugins: plugins.map((name) => join(pluginDir, `${name}.grit`)),
			linter: { rules: { preset: "none" } },
			html: { experimentalFullSupportEnabled: true },
		}),
	);

	return findings({ configDir: dir, file: linted({ dir, file }) });
}

function linted({
	dir,
	file,
}: {
	readonly dir: string;
	readonly file: string;
}): string {
	if (!file.endsWith(".svelte.txt")) return file;

	const component = join(dir, "component.svelte");
	copyFileSync(file, component);

	return component;
}

function findings({
	configDir,
	file,
}: {
	readonly configDir: string;
	readonly file: string;
}): Finding[] {
	const run = spawnSync(
		biome,
		["lint", "--config-path", configDir, "--reporter=json", file],
		{ encoding: "utf8" },
	);
	if (run.stdout === "") throw new Error(run.stderr);
	const report: Report = JSON.parse(run.stdout);

	return report.diagnostics.map((d) => ({
		severity: d.severity,
		line: d.location.start.line,
	}));
}

/** An error at every line of `file` that `isBad` picks out, so a fixture itself
 *  says what a plugin must report. */
export function errorsWhere(
	file: string,
	isBad: (text: string) => boolean,
): Finding[] {
	return readFileSync(file, "utf8")
		.split("\n")
		.flatMap((text, i) =>
			isBad(text) ? [{ severity: "error", line: i + 1 }] : [],
		);
}
