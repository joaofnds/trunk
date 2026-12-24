/**
 * The measurement bridge's request handling, apart from the socket that carries
 * it. The host it dispatches to is the real Trunk command set, including the
 * destructive ones, so every route is behind a per-run token: a page that cannot
 * read the token cannot reach the host, whatever origin it is served from.
 */

export type Invoker = (
	cmd: string,
	args: Record<string, unknown>,
) => Promise<unknown>;

export interface BridgeEvent {
	readonly event: string;
	readonly payload: unknown;
}

export interface BridgeContext {
	readonly home: string;
	readonly repoPath: string;
}

export interface Request {
	readonly method: string | undefined;
	readonly url: string | undefined;
	readonly token?: string | undefined;
	readonly body?: string;
}

export interface Reply {
	readonly status: number;
	readonly body: string;
}

/** The events the host sent that the page has not read yet. */
export class WaitingEvents {
	readonly #events: BridgeEvent[] = [];

	add(event: BridgeEvent): void {
		this.#events.push(event);
	}

	take(): BridgeEvent[] {
		return this.#events.splice(0);
	}
}

interface RouterOptions {
	readonly token: string;
	readonly invoke: Invoker;
	readonly context: BridgeContext;
	readonly events: WaitingEvents;
}

function json(status: number, value: unknown): Reply {
	return { status, body: JSON.stringify(value) };
}

/** `{ cmd, args }` or nothing — the body arrives from a socket, so it is parsed
 *  once here and never trusted as a shape. */
function parseInvoke(
	body: string | undefined,
): { cmd: string; args: Record<string, unknown> } | null {
	if (body === undefined) return null;
	let parsed: unknown;
	try {
		parsed = JSON.parse(body);
	} catch {
		return null;
	}
	if (typeof parsed !== "object" || parsed === null) return null;
	const { cmd, args } = parsed as { cmd?: unknown; args?: unknown };
	if (typeof cmd !== "string") return null;
	if (args !== undefined && (typeof args !== "object" || args === null)) {
		return null;
	}
	return { cmd, args: (args ?? {}) as Record<string, unknown> };
}

export function createRouter({
	token,
	invoke,
	context,
	events,
}: RouterOptions): (request: Request) => Promise<Reply> {
	return async (request) => {
		if (request.token !== token) return json(403, { error: "forbidden" });

		if (request.url === "/home" && request.method === "GET") {
			return json(200, context);
		}

		if (request.url === "/events" && request.method === "GET") {
			return json(200, events.take());
		}

		if (request.url === "/invoke" && request.method === "POST") {
			return answer(request.body, invoke);
		}

		return json(404, { error: "no such route" });
	};
}

async function answer(
	body: string | undefined,
	invoke: RouterOptions["invoke"],
): Promise<Reply> {
	const call = parseInvoke(body);
	if (call === null) return json(400, { error: "expected { cmd, args }" });

	try {
		const value = await invoke(call.cmd, call.args);
		return json(200, { ok: true, value: value ?? null });
	} catch (error) {
		return json(200, { ok: false, error: String(error) });
	}
}
