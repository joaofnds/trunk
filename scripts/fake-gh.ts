import { spawnSync } from "node:child_process";
import { chmod, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

interface Release {
	readonly tagName: string;
	readonly assets: readonly object[];
}

/** A `gh` first on the PATH of what it runs. `answering` prints the next of its answers
 *  each time it is called, and the last one from then on. `releasing` prints the release
 *  whose tag it is given, and the latest one without a tag. */
export class FakeGh {
	private constructor(private readonly bin: string) {}

	static async answering(...answers: readonly string[]): Promise<FakeGh> {
		const bin = await mkdtemp(join(tmpdir(), "trunk-gh-"));
		onTestFinished(() => rm(bin, { recursive: true, force: true }));
		await writeFile(join(bin, "answers"), `${answers.join("\n")}\n`);

		return FakeGh.installed({
			bin,
			script: `head -1 answers
if [ "$(wc -l < answers)" -gt 1 ]; then
	tail -n +2 answers > rest
	mv rest answers
fi
`,
		});
	}

	static async releasing(
		latest: Release,
		...older: readonly Release[]
	): Promise<FakeGh> {
		const bin = await mkdtemp(join(tmpdir(), "trunk-gh-"));
		onTestFinished(() => rm(bin, { recursive: true, force: true }));
		for (const release of [latest, ...older]) {
			await writeFile(join(bin, release.tagName), JSON.stringify(release));
		}

		return FakeGh.installed({
			bin,
			script: `tag=$3
[[ $tag == v* ]] || tag=${latest.tagName}
cat "$tag"
`,
		});
	}

	private static async installed({
		bin,
		script,
	}: {
		readonly bin: string;
		readonly script: string;
	}): Promise<FakeGh> {
		await writeFile(
			join(bin, "gh"),
			`#!/bin/bash\ncd "$(dirname "$0")"\n${script}`,
		);
		await chmod(join(bin, "gh"), 0o755);

		return new FakeGh(bin);
	}

	run(script: string, ...args: readonly string[]) {
		return spawnSync("bash", [script, ...args], {
			encoding: "utf8",
			env: { ...process.env, PATH: `${this.bin}:${process.env.PATH}` },
		});
	}
}
