import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import PushRecoveryPrompt from "../../../components/repo/PushRecoveryPrompt.svelte";
import type { CommandError } from "../../../lib/command-replies.js";
import type { RemoteOpKind } from "../../../lib/remote/remote-error.js";
import type { RemoteState } from "../../../lib/remote/remote-state.svelte.js";
import { clockContext } from "../clock-context.js";
import type { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { aPushTarget } from "../git-names.js";
import { aFailureOf, failRemote, idleRemote } from "../remote-state.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

export function commandError(
	code: CommandError["code"],
	message = "boom",
): CommandError {
	return { code, message };
}

export async function stateAfter(
	host: RepositoryReadHost,
	error: CommandError,
	kind: RemoteOpKind = "push",
): Promise<RemoteState> {
	const rs = idleRemote();
	await failRemote(rs, host, { kind, error });

	return rs;
}

export function promptProps(
	changes: FakeRepositoryChanges,
	rs: RemoteState,
	overrides = {},
) {
	return {
		repoPath: "/repo",
		remoteState: rs,
		changes,
		...overrides,
	};
}

export const REFUSAL = commandError(
	"push_target_changed",
	"You confirmed a force push of feature to origin, but it would now push main to origin. Nothing was pushed.",
);

export async function refusedForcePush(
	host: RepositoryReadHost,
	changes: FakeRepositoryChanges,
) {
	const rs = await stateAfter(host, commandError("non_fast_forward"));
	host.refuses("git_push_force", REFUSAL);

	render(PushRecoveryPrompt, {
		props: promptProps(changes, rs),
		context: clockContext(),
	});
	await fireEvent.click(await screen.findByText("Force Push"));
	await waitFor(() => expect(rs.notice).toEqual(aFailureOf("push", REFUSAL)));
}

export async function confirmationFor(
	host: RepositoryReadHost,
	changes: FakeRepositoryChanges,
	branch: string,
	remote = "origin",
) {
	host.seedResponse("get_push_target", aPushTarget(remote, branch));

	render(PushRecoveryPrompt, {
		props: promptProps(
			changes,
			await stateAfter(host, commandError("non_fast_forward")),
		),
		context: clockContext(),
	});
	await fireEvent.click(await screen.findByText("Force Push"));
	await waitFor(() => expect(host.dialog.questions).toHaveLength(1));

	return host.dialog.questions[0];
}
