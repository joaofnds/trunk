import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const BIOME = resolve(process.cwd(), "node_modules/.bin/biome");

interface Place {
	readonly line: number;
}

interface Diagnostic {
	readonly severity: string;
	readonly location: { readonly path: string; readonly start: Place };
}

interface Report {
	readonly diagnostics: readonly Diagnostic[];
}

/** What Biome reports for `target` under the configuration in `configDir`. */
export function lintReport({
	configDir,
	target,
}: {
	readonly configDir: string;
	readonly target: string;
}): readonly Diagnostic[] {
	const run = spawnSync(
		BIOME,
		[
			"lint",
			"--config-path",
			configDir,
			"--max-diagnostics=none",
			"--reporter=json",
			target,
		],
		{ encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
	);
	if (run.stdout === "") throw new Error(run.stderr);
	const report: Report = JSON.parse(run.stdout);

	return report.diagnostics;
}
