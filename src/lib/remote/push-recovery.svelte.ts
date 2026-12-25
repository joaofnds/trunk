import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { BranchName, PushTarget, RemoteName } from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { safeInvoke, type TrunkError } from "../invoke.js";
import type { RepositoryChanges } from "../repository-changes.js";
import type { Scheduler } from "../scheduler.js";
import { remoteErrorMessage } from "./remote-error.js";
import type { RemoteState } from "./remote-state.svelte.js";

interface RecoveryTarget {
	readonly remote: RemoteName;
	readonly branch: BranchName;
}

type PushRecoveryKind = "diverged" | "force_refused" | "publish";

type Recovery =
	| ({ readonly kind: PushRecoveryKind } & RecoveryTarget)
	| { readonly kind: "message"; readonly text: string };

interface PushRecoveryView {
	repository(): string;
	remote(): RemoteState;
	readonly changes: RepositoryChanges;
}

export class PushRecovery {
	/** Where the push was going as it failed, since a checkout while the
	 *  banner is up must not relabel it. */
	#target = $state.raw<PushTarget | null>(null);
	#operation = $state<"unknown" | "none" | "in_progress">("unknown");
	readonly #reading: CoalescedTask;
	#closed = false;

	readonly shown = $derived.by(() => this.#recovery());

	constructor(
		scheduler: Scheduler,
		private readonly view: PushRecoveryView,
	) {
		this.#reading = new CoalescedTask(scheduler, () => this.#readOperation());
		onDestroy(() => {
			this.#closed = true;
			this.#reading.dispose();
		});

		$effect(() => {
			const path = view.repository();
			if (view.remote().failure) {
				untrack(() => this.#reading.request());
				return this.#readTarget(path);
			}

			this.#target = null;
			this.#operation = "unknown";
			return;
		});
		view.changes.follow("operation", (start) => {
			if (view.remote().failure) start(this.#reading);
		});
	}

	dismiss(): void {
		this.view.remote().dismissFailure();
	}

	pull(): Promise<void> {
		return this.view
			.remote()
			.run(
				"git_pull",
				{ path: this.view.repository(), strategy: null },
				"Pulled. Push again to send your commits.",
			);
	}

	publish({ remote, branch }: RecoveryTarget): Promise<void> {
		return this.view
			.remote()
			.run(
				"git_push_publish",
				{ path: this.view.repository(), remote, branch },
				`Pushed ${branch} to ${remote}/${branch}`,
			);
	}

	async forcePush({ remote, branch }: RecoveryTarget): Promise<void> {
		const confirmed = await ask(
			[
				"Force push? This overwrites the remote branch.",
				"",
				`Branch: ${forDisplay(branch)}`,
				`Remote: ${forDisplay(remote)}`,
			],
			{ title: "Force Push", kind: "warning", okLabel: "Force Push" },
		);
		if (!confirmed) return;

		await this.view
			.remote()
			.run(
				"git_push_force",
				{ path: this.view.repository(), remote, branch },
				"Force pushed successfully",
			);
	}

	#recovery(): Recovery | null {
		const failure = this.view.remote().failure;
		if (failure === null) return null;

		const kind =
			failure.kind === "push" ? this.#recoveryOf(failure.error) : null;
		const { remote, branch } = this.#target ?? {};
		return kind && remote && branch
			? { kind, remote, branch }
			: {
					kind: "message",
					text: remoteErrorMessage(failure.error, failure.kind),
				};
	}

	#recoveryOf(refused: TrunkError): PushRecoveryKind | null {
		if (refused.code === "no_upstream") return "publish";
		if (this.#operation !== "none") return null;
		if (refused.code === "non_fast_forward") return "diverged";
		if (refused.code === "push_lease_refused") return "force_refused";

		return null;
	}

	#readTarget(path: string): () => void {
		let current = true;
		const show = (target: PushTarget | null) => {
			if (current) this.#target = target;
		};
		safeInvoke("get_push_target", { path }).then(show, () => show(null));

		return () => {
			current = false;
		};
	}

	async #readOperation(): Promise<void> {
		const path = this.view.repository();
		const failure = this.view.remote().failure;
		if (failure === null) return;

		const isCurrent = () =>
			!this.#closed &&
			this.view.repository() === path &&
			this.view.remote().failure === failure;
		try {
			const operation = await safeInvoke("get_operation_state", { path });
			if (!isCurrent()) return;

			const idle = operation.op_type === "None";
			this.#operation = idle ? "none" : "in_progress";
			if (idle && reportsAStop(failure.error)) this.dismiss();
		} catch {
			if (isCurrent()) this.#operation = "unknown";
		}
	}
}

/** True only for as long as the merge or rebase the pull stopped in is under
 *  way. */
function reportsAStop({ code }: TrunkError): boolean {
	return code === "rebase_conflict" || code === "merge_conflict";
}
