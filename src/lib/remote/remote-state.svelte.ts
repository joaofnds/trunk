import type { CommandArguments } from "../command-arguments.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import type { AutofetchReport } from "./autofetch-status.js";
import {
	type RemoteFailure,
	type RemoteOpKind,
	remoteErrorMessage,
} from "./remote-error.js";

const OP_KINDS = {
	git_push: "push",
	git_push_force: "push",
	git_push_publish: "push",
	git_pull: "pull",
	git_fetch: "fetch",
} as const satisfies Record<string, RemoteOpKind>;

type RemoteCommand = keyof typeof OP_KINDS;

const ALREADY_RUNNING = {
	code: "op_in_progress",
	message: "A remote operation is already running",
} as const;

export class RemoteState {
	#running = $state<RemoteOpKind | null>(null);
	#failure = $state.raw<RemoteFailure | null>(null);
	#autofetch = $state.raw<AutofetchReport>();
	#closedTabName: string | null = null;

	constructor(private readonly onfetched: () => void) {}

	get running(): RemoteOpKind | null {
		return this.#running;
	}

	get failure(): RemoteFailure | null {
		return this.#failure;
	}

	get autofetch(): AutofetchReport | undefined {
		return this.#autofetch;
	}

	/** Whether an operation already runs, which it then says. A menu can open before
	 *  that operation starts, so its gestures ask this again. */
	refusesAnother(): boolean {
		if (this.#running === null) return false;

		showToast(ALREADY_RUNNING.message, "error");
		return true;
	}

	async runAs<T>(kind: RemoteOpKind, talk: () => Promise<T>): Promise<T> {
		if (this.#running !== null) throw new TrunkError(ALREADY_RUNNING);

		this.#running = kind;
		try {
			return await talk();
		} finally {
			this.#running = null;
		}
	}

	async run<Command extends RemoteCommand>(
		command: Command,
		args: CommandArguments[Command],
		done: string,
	): Promise<void> {
		if (this.refusesAnother()) return;

		const kind = OP_KINDS[command];
		try {
			await this.runAs(kind, () => this.#send(command, args));
		} catch (e: unknown) {
			this.#failed(kind, e);
			return;
		}

		showToast(
			this.#closedTabName === null
				? done
				: `The ${kind} from ${this.#closedTabName} finished after its tab closed.`,
			"success",
		);
	}

	pull(repoPath: string): Promise<void> {
		return this.run(
			"git_pull",
			{ path: repoPath, strategy: null },
			"Pulled successfully",
		);
	}

	push(repoPath: string): Promise<void> {
		return this.run("git_push", { path: repoPath }, "Pushed successfully");
	}

	dismissFailure(): void {
		this.#failure = null;
	}

	fetchedInBackground(report: AutofetchReport): void {
		this.#autofetch = report;
	}

	tabClosed(repoName: string): void {
		this.#closedTabName = repoName;
	}

	tabReopened(): void {
		this.#closedTabName = null;
	}

	async #send<Command extends RemoteCommand>(
		command: Command,
		args: CommandArguments[Command],
	): Promise<void> {
		this.#failure = null;
		const report = await safeInvoke(command, args);
		if (report) this.#autofetch = report;
		if (command === "git_fetch") this.onfetched();
	}

	#failed(kind: RemoteOpKind, rejection: unknown): void {
		const error =
			rejection instanceof TrunkError
				? rejection
				: new TrunkError({
						code: "unknown_error",
						message: String(rejection),
					});
		this.#failure = { kind, error };
		if (this.#closedTabName === null) return;

		showToast(
			`The ${kind} from ${this.#closedTabName} failed after its tab closed. ${remoteErrorMessage(error, kind)}`,
			"error",
		);
	}
}
