import type { CommandError } from "../../lib/command-replies.js";
import type { RemoteOpKind } from "../../lib/remote/remote-error.js";
import type { RemoteNotice } from "../../lib/remote/remote-notice.js";
import { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { TrunkError } from "../../lib/trunk-error.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const COMMANDS = {
	push: "git_push",
	pull: "git_pull",
	fetch: "git_fetch",
} as const satisfies Record<RemoteOpKind, string>;

const REPO = { path: "/repo" };

const START = {
	push: (remoteState) => remoteState.push(REPO.path),
	pull: (remoteState) => remoteState.pull(REPO.path),
	fetch: (remoteState) => remoteState.run("git_fetch", REPO, "done"),
} as const satisfies Record<
	RemoteOpKind,
	(remoteState: RemoteState) => Promise<void>
>;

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
	await START[kind](remoteState);
}

export function aFailureOf(
	operation: RemoteOpKind,
	error: CommandError,
	{ path: repository } = REPO,
): RemoteNotice {
	return {
		kind: "failed",
		operation,
		error: new TrunkError({ ...error, repositoryPath: repository }),
	};
}
