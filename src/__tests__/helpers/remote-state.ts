import type { CommandError } from "../../lib/command-replies.js";
import type { RemoteOpKind } from "../../lib/remote/remote-error.js";
import { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const COMMANDS = {
	push: "git_push",
	pull: "git_pull",
	fetch: "git_fetch",
} as const satisfies Record<RemoteOpKind, string>;

export function keepRunning(
	remoteState: RemoteState,
	kind: RemoteOpKind,
): () => Promise<void> {
	const { promise, resolve } = Promise.withResolvers<void>();
	const ended = remoteState.runAs(kind, () => promise);

	return () => {
		resolve();
		return ended;
	};
}

export function idleRemote(): RemoteState {
	return new RemoteState(() => {});
}

export function remoteRunning(kind: RemoteOpKind): RemoteState {
	const remoteState = idleRemote();
	keepRunning(remoteState, kind);

	return remoteState;
}

export async function failRemote(
	remoteState: RemoteState,
	host: RepositoryReadHost,
	{ kind, error }: { kind: RemoteOpKind; error: CommandError },
): Promise<void> {
	host.holdNextReply(COMMANDS[kind]).reject(error);
	await remoteState.run(COMMANDS[kind], { path: "/repo" }, "done");
}
