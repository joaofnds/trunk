import { fireEvent, render, screen, within } from "@testing-library/svelte";
import PushRecoveryPrompt from "../../../components/repo/PushRecoveryPrompt.svelte";
import type { CommandError } from "../../../lib/command-replies.js";
import { itemAt } from "../../../lib/item-at.js";
import type { RemoteOpKind } from "../../../lib/remote/remote-error.js";
import type { RemoteState } from "../../../lib/remote/remote-state.svelte.js";
import type { Scheduler } from "../../../lib/scheduler.js";
import { clockContext } from "../clock-context.js";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { aPushTarget } from "../git-names.js";
import { aPull } from "../pulled.js";
import { failRemote, idleRemote } from "../remote-state.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";

export function commandError(
	code: CommandError["code"],
	message = "boom",
): CommandError {
	return { code, message };
}

export const DIVERGED = commandError("non_fast_forward");
export const NO_UPSTREAM = commandError("no_upstream");

interface Failed {
	readonly kind?: RemoteOpKind;
	readonly scheduler?: Scheduler;
}

/** The prompt over a repository whose `feature` branch pushes to `origin`,
 *  where a force push is confirmed and lands. */
export class ShownRecovery {
	readonly changes = new FakeRepositoryChanges();

	private constructor(readonly host: RepositoryReadHost) {}

	static untilTestEnds(): ShownRecovery {
		const host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("get_operation_state", null);
		host.seedResponse("get_push_target", aPushTarget("origin", "feature"));
		host.accepts("git_push_force", "git_push_publish");
		host.seedResponse("git_pull", aPull());
		host.dialog.confirms();

		return new ShownRecovery(host);
	}

	/** Shows the prompt for `remoteState` and what the repository answers it. */
	async show(remoteState: RemoteState, scheduler?: Scheduler): Promise<void> {
		render(PushRecoveryPrompt, {
			props: { repoPath: "/repo", remoteState, changes: this.changes },
			context: clockContext(scheduler),
		});
		await repliesShown();
	}

	async showAfter(
		error: CommandError,
		{ kind = "push", scheduler }: Failed = {},
	): Promise<RemoteState> {
		const remote = idleRemote();
		await failRemote(remote, this.host, { kind, error });
		await this.show(remote, scheduler);

		return remote;
	}

	async press(name: string): Promise<void> {
		await fireEvent.click(screen.getByRole("button", { name }));
		await repliesShown();
	}

	/** What the prompt offers to do about the failure it shows. */
	get offers(): (string | undefined)[] {
		return within(screen.getByRole("alert"))
			.getAllByRole("button")
			.map((button) => button.textContent?.trim());
	}

	/** What the dialog asks before `branch` is force pushed. */
	async confirmationFor(branch: string): Promise<string> {
		this.host.seedResponse("get_push_target", aPushTarget("origin", branch));
		await this.showAfter(DIVERGED);

		await this.press("Force Push");

		return itemAt(this.host.dialog.questions, 0);
	}
}
