/**
 * The agent's half of the drive route: it sends a drive instance of Trunk one
 * request per connection over the instance's socket (src-tauri/src/drive.rs).
 */

import { createConnection } from "node:net";
import { join } from "node:path";

const SOCKET = "drive.sock";

/** A request the instance names a failure for, carried back to the caller. */
export class DriveError extends Error {}

/** What an instance can be asked, as its server
 *  (src-tauri/src/drive/requests.rs) names it. */
export type DriveRequest =
	| { readonly op: "ping" }
	| { readonly op: "eval"; readonly js: string }
	| { readonly op: "snapshot"; readonly path: string }
	| { readonly op: "alert" }
	| { readonly op: "press"; readonly button: string }
	| { readonly op: "menu-bar"; readonly path: readonly string[] }
	| { readonly op: "chord"; readonly chord: string }
	| { readonly op: "drawing" }
	| { readonly op: "quit"; readonly discard?: boolean };

/** One running drive instance, addressed by the private directory it owns, and
 *  given `deadlineMs` to answer each request. */
export class Instance {
	constructor(
		readonly dir: string,
		private readonly deadlineMs: number,
	) {}

	/** Sends one request and resolves with the value the instance answered. */
	async request(body: DriveRequest): Promise<unknown> {
		const answer = await this.exchange(body);
		if (answer.trim() === "") {
			throw new DriveError(
				`the instance closed the connection without answering ${body.op}`,
			);
		}

		const reply = JSON.parse(answer) as
			| { ok: true; value: unknown }
			| { ok: false; error: string };
		if (!reply.ok) throw new DriveError(reply.error);

		return reply.value;
	}

	/** Evaluates `expression` in the page and resolves with its awaited value. */
	evaluate(expression: string): Promise<unknown> {
		return this.request({ op: "eval", js: expression });
	}

	/**
	 * Resolves with the first truthy value `expression` takes, re-reading it after
	 * every change to the page's DOM, so a caller waits on a condition and never on
	 * a duration.
	 */
	until(expression: string): Promise<unknown> {
		return this.hook("until", expression);
	}

	/**
	 * Calls one of the page's drive hooks (src/drive.ts) with string arguments. A
	 * failure names the call, because the server's own timeout, for a page that
	 * never became ready, names nothing.
	 */
	async hook(
		name: keyof Window["__trunkDrive"],
		...args: readonly string[]
	): Promise<unknown> {
		const call = args.map((arg) => JSON.stringify(arg)).join(", ");
		try {
			return await this.evaluate(`window.__trunkDrive.${name}(${call})`);
		} catch (error) {
			if (!(error instanceof DriveError)) throw error;

			throw new DriveError(`${name}(${call}): ${error.message}`);
		}
	}

	/** Calls a Tauri command from the page, through the same IPC the UI uses. */
	invoke(command: string, args: unknown): Promise<unknown> {
		return this.evaluate(
			`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`,
		);
	}

	/** Every commit summary the graph shows, once it shows at least one. */
	async commitRows(): Promise<string[]> {
		const rows = await this.until(`(() => {
			const rows = [...document.querySelectorAll('[data-testid="commit-row-summary"]')]
				.map((cell) => cell.textContent.trim());
			return rows.length > 0 ? rows : null;
		})()`);

		return rows as string[];
	}

	private exchange(body: DriveRequest): Promise<string> {
		return new Promise((resolve, reject) => {
			const socket = createConnection(join(this.dir, SOCKET));
			// Decoding as one stream keeps a character split across chunks whole.
			socket.setEncoding("utf8");
			let received = "";

			socket.setTimeout(this.deadlineMs, () => {
				socket.destroy();
				reject(
					new DriveError(`no answer to ${body.op} in ${this.deadlineMs}ms`),
				);
			});
			socket.on("error", reject);
			socket.on("data", (chunk) => {
				received += chunk;
			});
			socket.on("end", () => resolve(received));
			socket.write(`${JSON.stringify(body)}\n`);
		});
	}
}
