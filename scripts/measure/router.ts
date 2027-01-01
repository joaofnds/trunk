/**
 * The host it dispatches to is the real Trunk command set, including the
 * destructive ones, so every route is behind a per-run token: a page that cannot
 * read the token cannot reach the host, whatever origin it is served from.
 */

type Invoker = (cmd: string, args: Record<string, unknown>) => Promise<unknown>;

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

interface Invocation {
	readonly cmd: string;
	readonly args: Readonly<Record<string, unknown>>;
}

function parseInvoke(body: string | undefined): Invocation | null {
	if (body === undefined) return null;

	let parsed: unknown;
	try {
		parsed = JSON.parse(body);
	} catch {
		return null;
	}

	if (!hasFields(parsed)) return null;

	const { cmd, args = {} } = parsed;
	if (typeof cmd !== "string" || !hasFields(args)) return null;

	return { cmd, args };
}

function hasFields(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null;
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
		return json(200, { ok: false, error: refusalOf(error) });
	}
}

function refusalOf(error: unknown): unknown {
	return error instanceof Error ? String(error) : error;
}
