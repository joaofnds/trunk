import { execFileSync, spawn } from "node:child_process";
import {
	closeSync,
	constants,
	mkdirSync,
	mkdtempSync,
	openSync,
	readSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { waitFor } from "./harness/wait.js";

const STAND_IN = "tests/support/ssh-stand-in";

/** What `ssh` ends with when it could not connect. */
const COULD_NOT_CONNECT = 255;

/**
 * Reads what is in a pipe opened without blocking, counting a pipe whose writer
 * has opened it and not yet written as holding nothing, since that read fails
 * with EAGAIN rather than returning nothing.
 */
function readWithoutWaiting(pipe: number, into: Buffer): number {
	try {
		return readSync(pipe, into);
	} catch (error) {
		if ((error as NodeJS.ErrnoException).code === "EAGAIN") return 0;
		throw error;
	}
}

/** The home of a machine the stand-in never connects to, with the pipe a
 *  connection to it waits at. */
class NeverConnecting {
	private constructor(
		private readonly home: string,
		private held: number | null,
	) {}

	static withItsPipeHeld(): NeverConnecting {
		const home = NeverConnecting.home();

		return new NeverConnecting(
			home,
			openSync(join(home, "held"), constants.O_RDONLY | constants.O_NONBLOCK),
		);
	}

	static withItsPipeHeldByNothing(): NeverConnecting {
		return new NeverConnecting(NeverConnecting.home(), null);
	}

	private static home(): string {
		const home = mkdtempSync(join(tmpdir(), "trunk-ssh-stand-in-"));
		mkdirSync(join(home, "connecting"));
		writeFileSync(join(home, "connecting", "delta"), "");
		execFileSync("mkfifo", [join(home, "held")]);

		return home;
	}

	/** Starts a connection to the machine and resolves with what it ends with. */
	connection(): Promise<number | NodeJS.Signals | null> {
		const ssh = spawn(STAND_IN, ["-T", "--", "delta", "true"], {
			env: { ...process.env, SSH_STAND_IN_HOME: this.home },
			stdio: "ignore",
		});
		this.started.push(() => ssh.kill("SIGKILL"));

		return new Promise((resolve) => {
			ssh.on("exit", (code, signal) => resolve(code ?? signal));
		});
	}

	/** Resolves once a connection has written to the pipe, which is how it waits. */
	async isWaitedAt(): Promise<void> {
		const held = this.heldEnd();
		const written = Buffer.alloc(1);

		await waitFor("a connection to write to the pipe it waits at", () =>
			readWithoutWaiting(held, written) > 0 ? true : null,
		);
	}

	letGoOfItsPipe(): void {
		closeSync(this.heldEnd());
		this.held = null;
	}

	remove(): void {
		for (const end of this.started) end();
		if (this.held !== null) closeSync(this.held);
		rmSync(this.home, { recursive: true, force: true });
	}

	private readonly started: (() => void)[] = [];

	private heldEnd(): number {
		if (this.held === null) throw new Error("nothing holds the pipe");

		return this.held;
	}
}

describe("the stand-in for ssh at a machine it never connects to", () => {
	let delta: NeverConnecting | undefined;

	afterEach(() => {
		delta?.remove();
		delta = undefined;
	});

	it("ends as an ssh that could not connect once the pipe it waits at is let go of", async () => {
		delta = NeverConnecting.withItsPipeHeld();
		const ended = delta.connection();
		await delta.isWaitedAt();

		delta.letGoOfItsPipe();

		expect(await ended).toBe(COULD_NOT_CONNECT);
	});

	describe("when nothing holds the reading end of that pipe", () => {
		it("ends at once as an ssh that could not connect", async () => {
			delta = NeverConnecting.withItsPipeHeldByNothing();

			const ended = delta.connection();

			expect(await ended).toBe(COULD_NOT_CONNECT);
		});
	});
});
