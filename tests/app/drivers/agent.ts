interface AgentThread {
	readonly thread: string;
	readonly state: string;
	readonly text: string;
	readonly anchor?: {
		readonly file_path: string;
		readonly start_line: number;
		readonly end_line: number;
	};
}

export class AgentDriver {
	constructor(
		private readonly trunk: (args: readonly string[]) => Promise<string>,
	) {}

	async reviews(): Promise<string[]> {
		const listed = await this.trunk(["review", "list"]);

		return lines(listed).map((line) => line.split(" ")[1]);
	}

	async threads(): Promise<AgentThread[]> {
		const threads: AgentThread[] = [];
		for (const review of await this.reviews()) {
			const index = await this.trunk(["review", "threads", review, "--json"]);
			threads.push(...lines(index).map((line) => JSON.parse(line)));
		}

		return threads;
	}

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
