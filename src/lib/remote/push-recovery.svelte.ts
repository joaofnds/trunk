import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { BranchName, PushTarget, RemoteName } from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { safeInvoke, type TrunkError } from "../invoke.js";
import type { Scheduler } from "../scheduler.js";
import { remoteErrorMessage } from "./remote-error.js";
import { runRemoteOp } from "./remote-op.js";
import type { RemoteState } from "./remote-state.svelte.js";

interface RecoveryTarget {
	readonly remote: RemoteName;
	readonly branch: BranchName;
}

/** Why the push was refused, where its target tells the user a way on. */
type PushRecoveryKind = "diverged" | "force_refused" | "publish";

/** What a failed remote operation leaves the user to do. */
type Recovery =
	| ({ readonly kind: PushRecoveryKind } & RecoveryTarget)
	| { readonly kind: "message"; readonly text: string };

interface PushRecoveryView {
	repository(): string;
	remote(): RemoteState;
	/** Moves on every change to the repository. */
	changes(): number;
}

/** The way out of the remote operation that failed last, for the banner to offer.
 *  Overwriting the remote is offered only for a push refused because the branches
 *  diverged, while no merge or rebase is under way and the push's target is known. */
export class PushRecovery {
	/** Where the failed push was going, as of the failure: a checkout while the banner
	 *  is up must not relabel it. */
	#target = $state.raw<PushTarget | null>(null);
	#operation = $state<"unknown" | "none" | "in_progress">("unknown");
	readonly #reading: CoalescedTask;
	#closed = false;

	/** Null while nothing failed. */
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
			if (view.remote().error !== null) return this.#readTarget(path);

			this.#target = null;
			this.#operation = "unknown";
			return;
		});
		$effect(() => {
			view.repository();
			view.changes();
			if (view.remote().error !== null) untrack(() => this.#reading.request());
		});
	}

	dismiss(): void {
		this.view.remote().error = null;
	}

	pull(): Promise<void> {
		return runRemoteOp(
			this.view.remote(),
			"git_pull",
			{ path: this.view.repository() },
			"Pulled. Push again to send your commits.",
		);
	}

	publish({ remote, branch }: RecoveryTarget): Promise<void> {
		return runRemoteOp(
			this.view.remote(),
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

		await runRemoteOp(
			this.view.remote(),
			"git_push_force",
			{ path: this.view.repository(), remote, branch },
			"Force pushed successfully",
		);
	}

	#recovery(): Recovery | null {
		const { error, failedOp } = this.view.remote();
		if (error === null) return null;

		const kind = failedOp === "push" ? this.#recoveryOf(error) : null;
		const { remote, branch } = this.#target ?? {};
		return kind && remote && branch
			? { kind, remote, branch }
			: { kind: "message", text: remoteErrorMessage(error, failedOp) };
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
		const { error } = this.view.remote();
		if (error === null) return;

		const isCurrent = () =>
			!this.#closed &&
			this.view.repository() === path &&
			this.view.remote().error === error;
		try {
			const { op_type } = await safeInvoke("get_operation_state", { path });
			if (!isCurrent()) return;

			this.#operation = op_type === "None" ? "none" : "in_progress";
			if (op_type === "None" && reportsAStop(error)) this.dismiss();
		} catch {
			if (isCurrent()) this.#operation = "unknown";
		}
	}
}

/** Whether a pull failed by stopping on a conflict, which is true only for as long as
 *  the merge or rebase it stopped in is under way. */
function reportsAStop({ code }: TrunkError): boolean {
	return code === "rebase_conflict" || code === "merge_conflict";
}
