import { createRouter, type Reply, WaitingEvents } from "./router.js";

interface Caller {
	readonly token?: string;
}

export const TOKEN = "secret";

/** The measurement bridge in front of a host that answers every command with
 *  nothing, or fails each one with `failure`. */
export class BridgedHost {
	readonly commands: string[] = [];
	readonly events = new WaitingEvents();
	readonly #route = createRouter({
		token: TOKEN,
		invoke: (command) => this.#answer(command),
		context: { home: "/tmp/home", repoPath: "/tmp/home/repo" },
		events: this.events,
	});
	readonly #failure: string | undefined;

	constructor(failure?: string) {
		this.#failure = failure;
	}

	get(url: string, { token }: Caller = {}): Promise<Reply> {
		return this.#route({ method: "GET", url, token });
	}

	invoke(body: string, { token }: Caller = {}): Promise<Reply> {
		return this.#route({ method: "POST", url: "/invoke", token, body });
	}

	async #answer(command: string): Promise<null> {
		if (this.#failure !== undefined) throw new Error(this.#failure);

		this.commands.push(command);

		return null;
	}
}
