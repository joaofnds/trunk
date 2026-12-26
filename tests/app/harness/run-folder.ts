import { type ChildProcess, spawn } from "node:child_process";
import { once } from "node:events";
import { constants, copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

/**
 * One folder for what a run of a suite makes: the homes its hosts are given and
 * its own copies of the programs it starts. A shell removes it once this process
 * no longer holds the shell's input open, so a run that is killed leaves nothing
 * behind either. The shell leads its own group, since Ctrl-C ends every process
 * in the run's. The name is short because a home holds sockets, whose paths the
 * system caps at about a hundred characters.
 */
export class RunFolder {
	readonly #path: string;
	readonly #removal: ChildProcess;
	readonly #removed: Promise<unknown>;

	private constructor(path: string) {
		this.#path = path;
		this.#removal = spawn(
			"/bin/sh",
			["-c", 'while read -r _; do :; done; rm -rf "$0"', path],
			{ stdio: ["pipe", "ignore", "ignore"], detached: true },
		);
		this.#removed = once(this.#removal, "exit");
	}

	static create(): RunFolder {
		return new RunFolder(mkdtempSync(join(tmpdir(), "trunk-")));
	}

	get homePrefix(): string {
		return `${this.#path}/`;
	}

	/** A build replaces a program while the tests run. A listener that finds its
	 *  own program replaced starts again on another port, which no test expects. */
	ownCopyOf(program: string): string {
		const own = join(this.folder("programs"), basename(program));
		copyFileSync(program, own, constants.COPYFILE_FICLONE);

		return own;
	}

	folder(name: string): string {
		const folder = join(this.#path, name);
		mkdirSync(folder, { recursive: true });

		return folder;
	}

	async remove(): Promise<void> {
		this.#removal.stdin?.end();
		await this.#removed;
	}
}
