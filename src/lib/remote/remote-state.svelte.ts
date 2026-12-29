import type { CommandArguments, PullStrategy } from "../command-arguments.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import type { AutofetchReport } from "./autofetch-status.js";
import type { RemoteOpKind } from "./remote-error.js";
import {
	noticeAfterClose,
	noticeOfPull,
	type RemoteNotice,
} from "./remote-notice.js";

const OP_KINDS = {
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
	readonly done: string;
}

interface Done {
	readonly kind: "done";
	readonly says: string;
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

	/** Says so when an operation already runs. A menu can open before that
	 *  operation starts, so its gestures ask this again. */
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
		await this.#report(OP_KINDS[command], async () => {
			const report = await safeInvoke(command, args);
			if (report) this.#autofetch = report;
			if (command === "git_fetch") this.onfetched();

			return { kind: "done", says: done };
		});
	}

	async pull(
		repoPath: string,
		{ strategy, done }: PullChoice = AS_CONFIGURED,
	): Promise<void> {
		await this.#report("pull", async () => {
			const pulled = await safeInvoke("git_pull", { path: repoPath, strategy });
			if (pulled.fetched) this.#autofetch = pulled.fetched;

			const says =
				pulled.outcome.kind === "up_to_date" ? "Already up to date" : done;

			return noticeOfPull(pulled) ?? { kind: "done", says };
		});
	}

	async push(repoPath: string): Promise<void> {
		await this.#report("push", async () => {
			const pushed = await safeInvoke("git_push", { path: repoPath });
			const says =
				pushed === "nothing" ? "Nothing to push" : "Pushed successfully";

			return { kind: "done", says };
		});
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
		talk: () => Promise<RemoteNotice | Done>,
	): Promise<void> {
		if (this.refusesAnother()) return;

		this.#notice = null;
		const ended = await this.#endOf(kind, talk);

		if (ended.kind === "done") {
			showToast(
				this.#closedTabName === null
					? ended.says
					: `The ${kind} from ${this.#closedTabName} finished after its tab closed.`,
				"success",
			);
			return;
		}

		this.#notice = ended;
		if (this.#closedTabName === null) return;

		showToast(noticeAfterClose(ended, this.#closedTabName), "error");
	}

	async #endOf(
		kind: RemoteOpKind,
		talk: () => Promise<RemoteNotice | Done>,
	): Promise<RemoteNotice | Done> {
		try {
			return await this.runAs(kind, talk);
		} catch (error: unknown) {
			return { kind: "failed", operation: kind, error: asTrunkError(error) };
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
