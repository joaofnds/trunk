import { spawnSync } from "node:child_process";
import { mkdtemp, readdir, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

const SCRIPT = join(import.meta.dirname, "homebrew-cask.sh");

const INTEL = "a".repeat(64);
export const ARM = "b".repeat(64);

export class HomebrewTap {
	private constructor(private readonly casks: string) {}

	static async empty(): Promise<HomebrewTap> {
		const casks = await mkdtemp(join(tmpdir(), "trunk-casks-"));
		onTestFinished(() => rm(casks, { recursive: true, force: true }));

		return new HomebrewTap(casks);
	}

	release(
		version: string,
		{
			tag = `v${version}`,
			intel = INTEL,
			arm = ARM,
		}: { tag?: string; intel?: string; arm?: string } = {},
	): number | null {
		const run = spawnSync("bash", [
			SCRIPT,
			tag,
			version,
			intel,
			arm,
			this.casks,
		]);

		return run.status;
	}

	cask(token: string): Promise<string> {
		return readFile(join(this.casks, `${token}.rb`), "utf8");
	}

	files(): Promise<string[]> {
		return readdir(this.casks);
	}
}
