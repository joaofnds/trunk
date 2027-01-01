import { createRouter, type Reply, WaitingEvents } from "./router.js";

interface Caller {
	readonly token?: string;
}

export const TOKEN = "secret";

export class BridgedHost {
	readonly commands: string[] = [];
	readonly events = new WaitingEvents();
	readonly #route = createRouter({
		token: TOKEN,
		invoke: (command) => this.#answer(command),
		context: { home: "/tmp/home", repoPath: "/tmp/home/repo" },
		events: this.events,
	});
	readonly #refusal: unknown;

	constructor(refusal?: unknown) {
		this.#refusal = refusal;
	}

	get(url: string, { token }: Caller = {}): Promise<Reply> {
		return this.#route({ method: "GET", url, token });
	}

	invoke(body: string, { token }: Caller = {}): Promise<Reply> {
		return this.#route({ method: "POST", url: "/invoke", token, body });
	}

	async #answer(command: string): Promise<null> {
		if (this.#refusal !== undefined) throw this.#refusal;

		this.commands.push(command);

		return null;
	}
}
