import { createConnection } from "node:net";
import { join } from "node:path";
import type { DriveHooks } from "../../src/drive.js";
import type { Scope, Target } from "../../src/drive-gestures.js";
import type { Point } from "../../src/drive-points.js";
import type { TextSpan } from "../../src/drive-text.js";
import {
	type Click,
	clicking,
	dragging,
	type Held,
	type MouseStep,
} from "./mouse.js";

const SOCKET = "drive.sock";

const COMMIT_ROWS = `(() => {
	const rows = [...document.querySelectorAll('[data-testid="commit-row-summary"]')]
		.map((cell) => cell.textContent.trim());
	return rows.length > 0 ? rows : null;
})()`;

export class DriveError extends Error {}

export type DriveRequest =
	| { readonly op: "ping" }
	| { readonly op: "eval"; readonly js: string }
	| { readonly op: "snapshot"; readonly path: string }
	| { readonly op: "capture"; readonly path: string }
	| { readonly op: "alert" }
	| { readonly op: "press"; readonly button: string }
	| { readonly op: "menu-bar"; readonly path: readonly string[] }
	| { readonly op: "mouse"; readonly steps: readonly MouseStep[] }
	| (Point & {
			readonly op: "wheel";
			readonly dx: number;
			readonly dy: number;
	  })
	| { readonly op: "key"; readonly combo: string }
	| { readonly op: "insert-text"; readonly text: string }
	| { readonly op: "clipboard" }
	| { readonly op: "set-clipboard"; readonly text: string }
	| { readonly op: "resize"; readonly width: number; readonly height: number }
	| { readonly op: "active"; readonly active: boolean }
	| { readonly op: "drawing" }
	| { readonly op: "hears-user-pointer" }
	| { readonly op: "feature"; readonly name: string }
	| { readonly op: "quit"; readonly discard?: boolean };

type Reply<Value> =
	| { readonly ok: true; readonly value: Value }
	| { readonly ok: false; readonly error: string };

type Answer<Name extends keyof DriveHooks> = Awaited<
	ReturnType<DriveHooks[Name]>
>;

interface Alert {
	readonly texts: readonly string[];
	readonly buttons: readonly string[];
}

interface Drawing {
	/** Whether the page is set to go on drawing under other windows. */
	readonly whileCovered: boolean;
	readonly covered: boolean;
}

export class Instance {
	constructor(
		readonly dir: string,
		private readonly deadlineMs: number,
	) {}

	request(body: DriveRequest): Promise<unknown> {
		return this.ask(body);
	}

	/** Asks what only a caller that knows the answer's type may ask, since
	 *  nothing here checks it. */
	private async ask<Value>(body: DriveRequest): Promise<Value> {
		const answer = await this.exchange(body);
		if (answer.trim() === "") {
			throw new DriveError(
				`the instance closed the connection without answering ${body.op}`,
			);
		}

		const reply: Reply<Value> = JSON.parse(answer);
		if (!reply.ok) throw new DriveError(reply.error);

		return reply.value;
	}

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
	 * Calls one of the page's drive hooks (src/drive.ts) with JSON arguments. A
	 * failure names the call, because the server's own timeout, for a page that
	 * never became ready, names nothing.
	 */
	async hook<Name extends keyof DriveHooks>(
		name: Name,
		...args: Parameters<DriveHooks[Name]>
	): Promise<Answer<Name>> {
		const call = args.map((arg) => JSON.stringify(arg)).join(", ");
		try {
			return await this.ask<Answer<Name>>({
				op: "eval",
				js: `window.__trunkDrive.${name}(${call})`,
			});
		} catch (error) {
			if (!(error instanceof DriveError)) throw error;

			throw new DriveError(`${name}(${call}): ${error.message}`, {
				cause: error,
			});
		}
	}

	async click(
		target: Target,
		{ held, times, button }: Click = {},
	): Promise<void> {
		const at = await this.point("pointToPress", target);
		await this.mouse(clicking(at, { held, times, button }));
	}

	async hover(target: Target): Promise<void> {
		const at = await this.point("pointOver", target);
		await this.mouse([{ act: "move", ...at }]);
	}

	async drag(
		target: Target,
		{ dx, dy, held }: { dx: number; dy: number; held?: Held | undefined },
	): Promise<void> {
		const from = await this.point("pointToDrag", target);
		await this.mouse(dragging(from, { x: from.x + dx, y: from.y + dy }, held));
	}

	/** Holds the button down from the first point through each of the others,
	 *  and lets it go once `onpoint` has seen the last. */
	async dragThrough(
		[from, ...points]: readonly [Point, ...Point[]],
		onpoint: (point: Point) => Promise<void>,
	): Promise<void> {
		const button = "left";
		await this.mouse([
			{ act: "move", ...from },
			{ act: "down", button, clicks: 1, ...from },
		]);
		for (const point of points) {
			await this.mouse([{ act: "drag", button, ...point }]);
			await onpoint(point);
		}

		await this.mouse([
			{ act: "up", button, clicks: 1, ...(points.at(-1) ?? from) },
		]);
	}

	async select(span: TextSpan, scope: Scope = {}): Promise<void> {
		const ends = await this.hook("selection", span, scope);
		await this.mouse(dragging(ends.from, ends.to));
	}

	async scroll(
		target: Target,
		{ dx, dy }: { dx: number; dy: number },
	): Promise<void> {
		const at = await this.point("pointOver", target);
		await this.request({ op: "wheel", ...at, dx, dy });
	}

	async type(target: Target, text: string): Promise<void> {
		await this.hook("focusField", target);
		await this.request({ op: "insert-text", text });
	}

	async key(combo: string): Promise<void> {
		await this.request({ op: "key", combo });
	}

	private point(
		where: "pointOver" | "pointToPress" | "pointToDrag",
		target: Target,
	): Promise<Point> {
		return this.hook(where, target);
	}

	alert(): Promise<Alert> {
		return this.ask({ op: "alert" });
	}

	drawing(): Promise<Drawing> {
		return this.ask({ op: "drawing" });
	}

	hearsUserPointer(): Promise<boolean> {
		return this.ask({ op: "hears-user-pointer" });
	}

	/** Whether the page's WebKit has the feature on, or null where it lists none
	 *  of that name. */
	feature(name: string): Promise<boolean | null> {
		return this.ask({ op: "feature", name });
	}

	private mouse(steps: readonly MouseStep[]): Promise<unknown> {
		return this.request({ op: "mouse", steps });
	}

	invoke(command: string, args: unknown): Promise<unknown> {
		return this.evaluate(
			`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`,
		);
	}

	commitRows(): Promise<string[]> {
		return this.ask({
			op: "eval",
			js: `window.__trunkDrive.until(${JSON.stringify(COMMIT_ROWS)})`,
		});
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
