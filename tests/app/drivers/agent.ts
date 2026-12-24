/** A thread as `--json` prints it, with what a scenario reads of it. */
export interface AgentThread {
	readonly thread: string;
	readonly state: string;
	readonly text: string;
	readonly anchor?: {
		readonly file_path: string;
		readonly start_line: number;
		readonly end_line: number;
	};
}

/**
 * An agent working the review from outside the app, through the `trunk` CLI.
 * `trunk` runs one of its commands where the agent is and resolves to what it
 * printed.
 */
export class AgentDriver {
	constructor(
		private readonly trunk: (args: readonly string[]) => Promise<string>,
	) {}

	/** The id of each review the agent can read, off the line `list` prints for
	 *  it: `- <id> <state> "<title>" (<n> threads)`. */
	async reviews(): Promise<string[]> {
		const listed = await this.trunk(["review", "list"]);

		return lines(listed).map((line) => line.split(" ")[1]);
	}

	/** The threads of every review the agent can read, which is how its guide
	 *  has it catch up on the comments already waiting. */
	async threads(): Promise<AgentThread[]> {
		const threads: AgentThread[] = [];
		for (const review of await this.reviews()) {
			const index = await this.trunk(["review", "threads", review, "--json"]);
			threads.push(...lines(index).map((line) => JSON.parse(line)));
		}

		return threads;
	}

	/** Answers a thread on the agent channel. */
	async reply(thread: string, text: string): Promise<void> {
		await this.trunk(["review", "reply", thread, text]);
	}

	async address(thread: string, commit: string): Promise<void> {
		await this.trunk(["review", "address", thread, "--commit", commit]);
	}
}

function lines(printed: string): string[] {
	return printed.split("\n").filter((line) => line !== "");
}
