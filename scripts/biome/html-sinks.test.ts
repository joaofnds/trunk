import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, describe, expect, it } from "vitest";

const root = process.cwd();
const plugin = resolve(root, "scripts/biome/html-sinks.grit");
const fixtures = resolve(root, "scripts/biome/__fixtures__");
const biome = resolve(root, "node_modules/.bin/biome");

const configDir = mkdtempSync(join(tmpdir(), "trunk-html-sinks-"));
writeFileSync(
	join(configDir, "biome.json"),
	JSON.stringify({
		plugins: [plugin],
		linter: { rules: { preset: "none" } },
		html: { experimentalFullSupportEnabled: true },
	}),
);
afterAll(() => {
	rmSync(configDir, { recursive: true, force: true });
});

interface Report {
	diagnostics: { severity: string; location: { start: { line: number } } }[];
}

/** The lines the plugin reports in `file`, each with its severity. */
function reported(file: string): { severity: string; line: number }[] {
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

/** Every indented line of `file` writes HTML into the page. */
function sinkLines(file: string): { severity: string; line: number }[] {
	return readFileSync(file, "utf8")
		.split("\n")
		.flatMap((text, i) =>
			text.startsWith("\t") ? [{ severity: "error", line: i + 1 }] : [],
		);
}

describe("html-sinks.grit", () => {
	it("flags every way its bad fixture writes HTML into the page", () => {
		const bad = join(fixtures, "html-sinks-bad.ts");

		expect(reported(bad)).toEqual(sinkLines(bad));
	});

	it("passes its good fixture, which reads HTML and writes text", () => {
		expect(reported(join(fixtures, "html-sinks-good.ts"))).toEqual([]);
	});

	it("flags a sink inside a component's script", () => {
		const component = join(configDir, "sink.svelte");
		writeFileSync(
			component,
			readFileSync(join(fixtures, "html-sinks.svelte.txt"), "utf8"),
		);

		expect(reported(component)).toEqual([{ severity: "error", line: 5 }]);
	});
});
