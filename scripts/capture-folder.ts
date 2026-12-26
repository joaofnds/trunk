import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

const LIBRARY = join(import.meta.dirname, "record-accepted.sh");

/** A folder of committed captures beside an empty changelog, for what
 *  `record-accepted.sh` does to both. */
export class CaptureFolder {
	private constructor(private readonly root: string) {}

	static async holding(
		captures: Readonly<Record<string, string>>,
	): Promise<CaptureFolder> {
		const root = await mkdtemp(join(tmpdir(), "trunk-captures-"));
		onTestFinished(() => rm(root, { recursive: true, force: true }));
		await mkdir(join(root, "captures"));
		for (const [name, text] of Object.entries(captures)) {
			await writeFile(join(root, "captures", name), text);
		}
		await writeFile(join(root, "changelog.md"), "");

		return new CaptureFolder(root);
	}

	/** Accepts what the shell line `rewrites` does inside the folder of captures. */
	accept({
		reason,
		rewrites,
	}: {
		readonly reason: string;
		readonly rewrites: string;
	}) {
		const script = `
set -euo pipefail
. "$1"
rewrite() { (cd captures && ${rewrites}); }
record_accepted goldens changelog.md "$2" rewrite captures not-made-yet
`;
		return spawnSync("bash", ["-c", script, "accept", LIBRARY, reason], {
			cwd: this.root,
			encoding: "utf8",
		});
	}

	/** The changelog with each entry's date left out. */
	async recorded(): Promise<string> {
		const text = await readFile(join(this.root, "changelog.md"), "utf8");

		return text.replace(/^## \d{4}-\d{2}-\d{2}$/gm, "## <date>");
	}
}
