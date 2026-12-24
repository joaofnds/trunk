import { spawnSync } from "node:child_process";
import { chmod, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

/** A `gh` first on the PATH of what it runs. Each time it is called it prints the next
 *  of its answers, and the last one from then on. */
export class FakeGh {
	private constructor(private readonly bin: string) {}

	static async answering(...answers: readonly string[]): Promise<FakeGh> {
		const bin = await mkdtemp(join(tmpdir(), "trunk-gh-"));
		onTestFinished(() => rm(bin, { recursive: true, force: true }));
		await writeFile(join(bin, "answers"), `${answers.join("\n")}\n`);
		await writeFile(
			join(bin, "gh"),
			`#!/bin/bash
cd "$(dirname "$0")"
head -1 answers
if [ "$(wc -l < answers)" -gt 1 ]; then
	tail -n +2 answers > rest
	mv rest answers
fi
`,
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
