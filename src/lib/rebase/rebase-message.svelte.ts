import type { RebaseAction } from "../command-arguments.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import {
	joinMessage,
	type MessageParts,
	splitMessage,
} from "../message-parts.js";
import type { PlannedCommit, RebasePlan } from "./rebase-plan.svelte.js";

interface RebaseMessageView {
	readonly plan: RebasePlan;
	/** Whether git is running the plan, which holds it as it is. */
	held(): boolean;
	/** The editor closed. */
	onclose(): void;
}

/** What the message editor opened on. */
interface Opened {
	readonly oid: string;
	/** The message it opened with, so an edit that changed nothing changes
	 *  nothing in the plan either. */
	readonly given: MessageParts;
	/** Whether opening it is what made a pick a reword. */
	readonly wasPick: boolean;
}

/** The message being written for one commit of a rebase plan. */
export class RebaseMessage {
	summary = $state("");
	body = $state("");
	#opened = $state.raw<Opened | null>(null);
	#openings = 0;

	constructor(
		private readonly repo: string,
		private readonly view: RebaseMessageView,
	) {}

	get open(): boolean {
		return this.#opened !== null;
	}

	isOn(commit: PlannedCommit): boolean {
		return this.#opened?.oid === commit.oid;
	}

	async edit(index: number): Promise<void> {
		const { plan } = this.view;
		const commit = plan.items[index];
		// A squash has no message of its own without a commit to fold into.
		const alone = commit.action === "squash" && !plan.olderThan(index);
		if (this.view.held() || commit.action === "drop" || alone) return;

		plan.place(index);
		const opening = ++this.#openings;
		let given: MessageParts;
		try {
			given = await this.#messageOf(index);
		} catch (e) {
			if (opening === this.#openings) {
				reportErrorToast(e, "Could not load the commit's message");
			}
			return;
		}
		const changed = this.#actionOf(commit.oid) !== commit.action;
		if (opening !== this.#openings || this.view.held() || changed) return;

		this.#putBack();
		this.summary = given.summary;
		this.body = given.body;
		this.#opened = {
			oid: commit.oid,
			given,
			wasPick: commit.action === "pick",
		};
		if (commit.action === "pick") plan.act(commit.oid, "reword");
	}

	update(): void {
		const opened = this.#opened;
		if (opened === null) return;

		const message = joinMessage(this);
		if (message === joinMessage(opened.given)) {
			this.cancel();
			return;
		}

		this.view.plan.write(opened.oid, { message, summary: this.summary.trim() });
		this.#opened = null;
		this.view.onclose();
	}

	cancel(): void {
		this.#putBack();
		this.view.onclose();
	}

	/** Leaves the commit as it was before the editor opened on it, or as the
	 *  user has since chosen in the plan. */
	#putBack(): void {
		const opened = this.#opened;
		if (opened?.wasPick && this.#actionOf(opened.oid) === "reword") {
			this.view.plan.act(opened.oid, "pick");
		}
		this.#opened = null;
	}

	#actionOf(oid: string): RebaseAction | undefined {
		return this.view.plan.items.find((item) => item.oid === oid)?.action;
	}

	/** The message written here before, or the commit's own, with the message
	 *  of the commit a squash folds into above it as git would combine them. */
	async #messageOf(index: number): Promise<MessageParts> {
		const { plan } = this.view;
		const commit = plan.items[index];
		if (commit.newMessage !== null) return splitMessage(commit.newMessage);

		const older =
			commit.action === "squash" ? plan.olderThan(index) : undefined;
		const combined = older ? [older, commit] : [commit];
		const messages = await Promise.all(
			combined.map(({ oid }) => this.#read(oid)),
		);

		return splitMessage(messages.join("\n\n"));
	}

	async #read(oid: string): Promise<string> {
		const { summary, body } = await safeInvoke("get_commit_detail", {
			path: this.repo,
			oid,
		});
		return joinMessage({ summary, body: body ?? "" });
	}
}
