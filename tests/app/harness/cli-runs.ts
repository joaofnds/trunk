import { execFile } from "node:child_process";
import { cliBinary } from "./host-environment.js";

/** The runs of the `trunk` CLI a host's tests start, ended together when the
 *  host is. */
export class CliRuns {
	private readonly ending = new AbortController();

	/** Resolves to what the run printed and rejects when it exits non-zero, or
	 *  when the host shuts down before it exits. `onOutput` sees what it prints as
	 *  it prints it, for a verb that never exits. */
	start(
		args: readonly string[],
		where: { env: NodeJS.ProcessEnv; cwd?: string },
		onOutput?: (chunk: string) => void,
	): Promise<string> {
		if (this.ending.signal.aborted) {
			return Promise.reject(
				new Error(`trunk ${args.join(" ")}: host shut down`),
			);
		}

		return new Promise((resolve, reject) => {
			const run = execFile(
				cliBinary(),
				args,
				{
					...where,
					signal: this.ending.signal,
					killSignal: "SIGKILL",
				},
				(error, stdout, stderr) => {
					if (error) {
						reject(
							new Error(`trunk ${args.join(" ")}: ${stderr || error.message}`, {
								cause: error,
							}),
						);
					} else {
						resolve(stdout);
					}
				},
			);
			if (onOutput) run.stdout?.on("data", (chunk) => onOutput(String(chunk)));
		});
	}

	end(): void {
		this.ending.abort();
	}
}
