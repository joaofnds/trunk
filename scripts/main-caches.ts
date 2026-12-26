import { spawnSync } from "node:child_process";
import { chmod, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

const SCRIPT = join(import.meta.dirname, "prune-caches.sh");

const GH = `#!/bin/bash
cd "$(dirname "$0")"
case "$1 $2 $3 $4" in
	"cache list --ref refs/heads/main") cat caches.json ;;
	"cache delete "*)
		jq "map(select(.id != $3))" caches.json > left.json
		mv left.json caches.json ;;
	*) exit 1 ;;
esac
`;

interface Cache {
	readonly key: string;
}

/** The caches main holds, saved one day after another in the order given, behind a `gh`
 *  that lists and deletes them. */
export class MainCaches {
	private constructor(private readonly bin: string) {}

	static async saved(...keys: readonly string[]): Promise<MainCaches> {
		const bin = await mkdtemp(join(tmpdir(), "trunk-caches-"));
		onTestFinished(() => rm(bin, { recursive: true, force: true }));
		const caches = keys.map((key, day) => ({
			id: day + 1,
			key,
			createdAt: new Date(Date.UTC(2026, 0, day + 1)).toISOString(),
		}));
		await writeFile(
			join(bin, "caches.json"),
			JSON.stringify(caches.toReversed()),
		);
		await writeFile(join(bin, "gh"), GH);
		await chmod(join(bin, "gh"), 0o755);

		return new MainCaches(bin);
	}

	prune() {
		return spawnSync("bash", [SCRIPT], {
			encoding: "utf8",
			env: { ...process.env, PATH: `${this.bin}:${process.env.PATH}` },
		});
	}

	async keys(): Promise<string[]> {
		const listed = await readFile(join(this.bin, "caches.json"), "utf8");
		const caches: readonly Cache[] = JSON.parse(listed);

		return caches.map((cache) => cache.key).toSorted();
	}
}
