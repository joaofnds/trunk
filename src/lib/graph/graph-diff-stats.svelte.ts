import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { DiffStat, GraphCommit } from "../command-replies.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import { getScheduler } from "../scheduler.js";
import type { GraphColumns } from "./graph-columns.svelte.js";
import type { GraphPages } from "./graph-pages.svelte.js";

/** The most commits one read asks for. */
const STATS_BATCH = 32;

interface GraphDiffStatsView {
	readonly repository: () => string;
	readonly pages: GraphPages;
	readonly columns: GraphColumns;
	readonly tabActive: () => boolean;
	/** Whether the uncommitted changes lead the list. */
	readonly wipLeads: () => boolean;
	/** Starts a read nobody waits for. */
	readonly request: (task: CoalescedTask) => void;
}

/** A run of the loaded commits to read the stats of. */
interface Batch {
	readonly offset: number;
	readonly oids: readonly string[];
}

/** How many lines each commit on screen, and the working tree, add and delete.
 *  Nothing is read while the Diff column is hidden, its stored visibility is
 *  still unknown, or another tab is in front. */
export class GraphDiffStats {
	#commits = $state.raw<ReadonlyMap<string, DiffStat>>(new Map());
	#worktree = $state<DiffStat>();
	#rendered = $state.raw({ start: 0, end: 0 });

	/** Commits asked for since the graph was last read or the column came on
	 *  screen, so one nobody can read never starves the rows after it. */
	#attempted = new Set<string>();
	#mounted = true;
	#wasShown = false;

	readonly #commitsRead = new CoalescedTask(getScheduler(), () =>
		this.#readRendered(),
	);
	readonly #worktreeRead = new CoalescedTask(getScheduler(), () =>
		this.#readWorktree(),
	);

	constructor(private readonly view: GraphDiffStatsView) {
		$effect(() => {
			if (!view.columns.visibilityResolved) return;

			const shown = this.#shown();
			void this.#rendered;
			void view.pages.commits.length;
			void view.wipLeads();
			untrack(() => this.#follow(shown));
		});
		onDestroy(() => {
			this.#mounted = false;
			this.#commitsRead.dispose();
			this.#worktreeRead.dispose();
		});
	}

	of(oid: string): DiffStat | undefined {
		return this.#commits.get(oid);
	}

	get worktree(): DiffStat | undefined {
		return this.#worktree;
	}

	/** Says which rows the list has mounted. */
	render(start: number, end: number): void {
		this.#rendered = { start, end };
	}

	/** Keeps what was read for `commits`, a commit's own stats never changing. */
	keepOnly(commits: readonly GraphCommit[]): void {
		const loaded = new Set(commits.map((commit) => commit.oid));
		this.#commits = new Map(
			[...this.#commits].filter(([oid]) => loaded.has(oid)),
		);
		this.#attempted = new Set();
	}

	/** Asks once more for what an earlier read failed to give. */
	askAgain(): void {
		this.#attempted = new Set();
		if (this.#shown()) this.view.request(this.#commitsRead);
	}

	readWorktree(): Promise<void> {
		return this.#worktreeRead.run();
	}

	requestWorktree(): void {
		this.view.request(this.#worktreeRead);
	}

	#shown(): boolean {
		const { columns, tabActive } = this.view;
		return tabActive() && columns.visibilityResolved && columns.visible.diff;
	}

	#follow(shown: boolean): void {
		if (shown && !this.#wasShown) {
			this.#attempted = new Set();
			this.requestWorktree();
		}
		this.#wasShown = shown;

		if (shown) this.view.request(this.#commitsRead);
	}

	async #readRendered(): Promise<void> {
		while (this.#mounted && this.#shown()) {
			const batch = this.#nextBatch();
			if (!batch) return;

			for (const oid of batch.oids) this.#attempted.add(oid);
			const { revision } = this.view.pages;
			const stats = await this.#read(batch, revision);
			if (!stats || !this.#mounted || revision !== this.view.pages.revision)
				return;

			this.#commits = new Map([...this.#commits, ...Object.entries(stats)]);
		}
	}

	/** The stats of `batch`, or undefined where the graph has moved on from
	 *  `revision` or closed. */
	async #read(batch: Batch, revision: number) {
		try {
			return await safeInvoke("get_commit_stats", {
				path: this.view.repository(),
				offset: batch.offset,
				count: batch.oids.length,
				revision,
			});
		} catch (error) {
			if (!this.#mounted) return;
			if (!isTrunkError(error) || error.code !== "graph_changed") throw error;

			this.view.pages.requestCatchUp();
		}
	}

	/** The first run of rows on screen whose stats nobody has asked for. */
	#nextBatch(): Batch | undefined {
		const { commits } = this.view.pages;
		const wipRows = this.view.wipLeads() ? 1 : 0;
		const end = Math.min(commits.length, this.#rendered.end - wipRows);
		const isUnread = ({ oid }: GraphCommit) =>
			!this.#commits.has(oid) && !this.#attempted.has(oid);

		let offset = Math.max(0, this.#rendered.start - wipRows);
		while (offset < end && !isUnread(commits[offset])) offset += 1;
		if (offset >= end) return;

		const rest = commits.slice(offset, Math.min(end, offset + STATS_BATCH));
		const read = rest.findIndex((commit) => !isUnread(commit));
		const run = read < 0 ? rest : rest.slice(0, read);

		return { offset, oids: run.map(({ oid }) => oid) };
	}

	/** The count of changed files does not gate this read: a refresh is signalled
	 *  before that count catches up, and the working tree is already in its new
	 *  state, so the stats are ready when the row appears. */
	async #readWorktree(): Promise<void> {
		if (!this.#mounted || !this.view.tabActive()) return;
		if (!this.#shown()) {
			this.#worktree = undefined;
			return;
		}

		try {
			const stat = await safeInvoke("get_wip_diff_stats", {
				path: this.view.repository(),
			});
			if (!this.#mounted || !this.view.columns.visible.diff) return;

			this.#worktree = stat;
		} catch {
			if (this.#mounted) this.#worktree = undefined;
		}
	}
}
