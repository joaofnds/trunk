import type { CommandArguments, PullStrategy } from "../command-arguments.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import type { AutofetchReport } from "./autofetch-status.js";
import type { RemoteOpKind } from "./remote-error.js";
import {
	noticeMessage,
	noticeOfPull,
	type RemoteNotice,
} from "./remote-notice.js";

const OP_KINDS = {
	git_push: "push",
	git_push_force: "push",
	git_push_publish: "push",
	git_fetch: "fetch",
} as const satisfies Record<string, RemoteOpKind>;

type RemoteCommand = keyof typeof OP_KINDS;

const ALREADY_RUNNING = {
	code: "op_in_progress",
	message: "A remote operation is already running",
} as const;

interface PullChoice {
	readonly strategy: PullStrategy | null;
	/** What the user reads once the pull landed. */
	readonly done: string;
}

const AS_CONFIGURED: PullChoice = {
	strategy: null,
	done: "Pulled successfully",
};

export class RemoteState {
	#running = $state<RemoteOpKind | null>(null);
	#notice = $state.raw<RemoteNotice | null>(null);
	#autofetch = $state.raw<AutofetchReport>();
	#closedTabName: string | null = null;

	constructor(private readonly onfetched: () => void) {}

	get running(): RemoteOpKind | null {
		return this.#running;
	}

	get notice(): RemoteNotice | null {
		return this.#notice;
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
		await this.#report(OP_KINDS[command], done, async () => {
			const report = await safeInvoke(command, args);
			if (report) this.#autofetch = report;
			if (command === "git_fetch") this.onfetched();

			return null;
		});
	}

	async pull(
		repoPath: string,
		{ strategy, done }: PullChoice = AS_CONFIGURED,
	): Promise<void> {
		await this.#report("pull", done, async () => {
			const pulled = await safeInvoke("git_pull", { path: repoPath, strategy });
			if (pulled.fetched) this.#autofetch = pulled.fetched;

			return noticeOfPull(pulled);
		});
	}

	push(repoPath: string): Promise<void> {
		return this.run("git_push", { path: repoPath }, "Pushed successfully");
	}

	dismissNotice(): void {
		this.#notice = null;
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

	async #report(
		kind: RemoteOpKind,
		done: string,
		talk: () => Promise<RemoteNotice | null>,
	): Promise<void> {
		if (this.refusesAnother()) return;

		this.#notice = null;
		const notice = await this.#noticeAfter(kind, talk);
		this.#notice = notice;

		if (notice === null) {
			showToast(
				this.#closedTabName === null
					? done
					: `The ${kind} from ${this.#closedTabName} finished after its tab closed.`,
				"success",
			);
			return;
		}

		if (this.#closedTabName === null) return;

		showToast(
			`The ${kind} from ${this.#closedTabName} failed after its tab closed. ${noticeMessage(notice)}`,
			"error",
		);
	}

	async #noticeAfter(
		kind: RemoteOpKind,
		talk: () => Promise<RemoteNotice | null>,
	): Promise<RemoteNotice | null> {
		try {
			return await this.runAs(kind, talk);
		} catch (e: unknown) {
			return { kind: "failed", operation: kind, error: asTrunkError(e) };
		}
	}
}

function asTrunkError(rejection: unknown): TrunkError {
	if (rejection instanceof TrunkError) return rejection;

	return new TrunkError({
		code: "unknown_error",
		message: String(rejection),
	});
}
