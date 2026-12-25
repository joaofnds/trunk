import { execFile } from "node:child_process";
import { cliBinary } from "./host-environment.js";

export class CliRuns {
	private readonly ending = new AbortController();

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
