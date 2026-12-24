import type { TrunkError } from "../../lib/invoke.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const REPO = "/test/repo";

/** A branch's linear history, oldest first, with HEAD on one commit. It answers
 *  the toolbar's undo and redo commands as the backend does, refusals included,
 *  and like the backend it announces a finished undo or redo as a completed
 *  repository change before replying. */
export class LinearHistory {
	/** What it refused, oldest first. */
	readonly refused: string[] = [];
	/** Redraws the graph the toolbar reads HEAD from. */
	repaint: (tip: string) => void = () => {};
	private head: number;
	private held: Promise<void> | null = null;

	constructor(
		private readonly host: RepositoryReadHost,
		private readonly commits: readonly string[],
	) {
		this.head = commits.length - 1;

		host.answers("check_undo_available", () => this.head > 0);
		host.answers("head_oid", () => this.tip);
		host.answers("undo_commit", ({ expectedHeadOid }) =>
			this.afterHold(() => this.undo(String(expectedHeadOid))),
		);
		host.answers("redo_commit", ({ undoneOid, expectedHeadOid }) =>
			this.afterHold(() =>
				this.redo(String(undoneOid), String(expectedHeadOid)),
			),
		);
	}

	get tip(): string {
		return this.commits[this.head];
	}

	/** Keeps the next undo or redo running until the returned release is called. */
	hold(): () => void {
		const { promise, resolve } = Promise.withResolvers<void>();
		this.held = promise;

		return resolve;
	}

	private async afterHold<T>(step: () => Promise<T>): Promise<T> {
		const wait = this.held;
		this.held = null;
		await wait;

		return step();
	}

	private async undo(expectedHeadOid: string) {
		if (expectedHeadOid !== this.tip) {
			throw this.refuse(`undo from ${this.tip}`, {
				code: "undo_stale",
				message: "HEAD moved",
			});
		}

		if (this.head === 0) {
			throw this.refuse("undo of a root commit", {
				code: "nothing_to_undo",
				message: "Cannot undo the root commit",
			});
		}

		const undone = this.tip;
		this.head -= 1;
		await this.announce();

		return { head_oid: this.tip, undone_oid: undone };
	}

	private async redo(undoneOid: string, expectedHeadOid: string) {
		if (expectedHeadOid !== this.tip) {
			throw this.refuse(`redo from ${this.tip}`, {
				code: "redo_stale",
				message: "HEAD moved",
			});
		}

		this.head = this.commits.indexOf(undoneOid);
		await this.announce();

		return null;
	}

	private refuse(step: string, error: TrunkError): TrunkError {
		this.refused.push(step);
		return error;
	}

	private async announce(): Promise<void> {
		await this.host.emitRepoChanged({
			repo: REPO,
			paths: [],
			command_completed: true,
		});
		this.repaint(this.tip);
	}
}
