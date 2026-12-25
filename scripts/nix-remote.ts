import { execFileSync, spawnSync } from "node:child_process";
import { chmod, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { onTestFinished } from "vitest";

const SCRIPT = join(import.meta.dirname, "nix-publish.sh");
const ENV = {
	...process.env,
	GIT_CONFIG_GLOBAL: "/dev/null",
	GIT_CONFIG_SYSTEM: "/dev/null",
	GIT_AUTHOR_NAME: "bot",
	GIT_AUTHOR_EMAIL: "bot@example.com",
	GIT_COMMITTER_NAME: "bot",
	GIT_COMMITTER_EMAIL: "bot@example.com",
};

/** The repository releases push their flakes to, which holds only main until one does. */
export class NixRemote {
	private constructor(private readonly folder: string) {}

	static async withoutReleases(): Promise<NixRemote> {
		const folder = await temporaryFolder();
		await mkdir(join(folder, "nix"));
		await writeFile(join(folder, "nix", "flake.nix"), "{ }\n");
		await writeFile(join(folder, ".gitignore"), "/nix/release.json\n");
		git(folder, "init", "--quiet", "--initial-branch=main");
		git(folder, "add", ".");
		git(folder, "commit", "--quiet", "--message=main");

		return new NixRemote(folder);
	}

	/** Publishes `version` from a fresh checkout, as its release job does, and answers
	 *  the script's exit code. */
	async publish({
		version,
		latest = version,
	}: {
		readonly version: string;
		readonly latest?: string;
	}): Promise<number | null> {
		const checkout = await temporaryFolder();
		const url = pathToFileURL(this.folder).href;
		git(checkout, "clone", "--quiet", "--depth=1", "--branch=main", url, ".");
		await writeFile(
			join(checkout, "nix", "release.json"),
			JSON.stringify({ version }),
		);

		const run = spawnSync("bash", [SCRIPT, `v${version}`, `v${latest}`], {
			cwd: checkout,
			env: ENV,
		});

		return run.status;
	}

	/** Refuses the next push to the nix branch, as when another release moves it first. */
	async refuseBranchOnce(): Promise<void> {
		const hook = join(this.folder, ".git", "hooks", "update");
		await mkdir(dirname(hook), { recursive: true });
		await writeFile(
			hook,
			`#!/bin/bash
if [ "$1" = refs/heads/nix ]; then
	rm "$0"
	exit 1
fi
`,
		);
		await chmod(hook, 0o755);
	}

	version(ref: string): string {
		return JSON.parse(git(this.folder, "show", `${ref}:release.json`)).version;
	}

	files(ref: string): readonly string[] {
		return lines(git(this.folder, "ls-tree", "--name-only", ref));
	}

	commits(ref: string): readonly string[] {
		return lines(git(this.folder, "log", "--format=%s", ref, "--"));
	}

	tags(): readonly string[] {
		return lines(git(this.folder, "tag", "--list"));
	}
}

async function temporaryFolder(): Promise<string> {
	const folder = await mkdtemp(join(tmpdir(), "trunk-nix-"));
	onTestFinished(() => rm(folder, { recursive: true, force: true }));

	return folder;
}

function git(folder: string, ...args: readonly string[]): string {
	return execFileSync("git", args, { cwd: folder, env: ENV, encoding: "utf8" });
}

function lines(output: string): readonly string[] {
	return output.split("\n").filter(Boolean);
}
