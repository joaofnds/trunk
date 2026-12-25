import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { GraphCommit, GraphResponse } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/no-connection.js";
import { readAtOnce } from "../repo-change-subscription.js";
import type { RepositoryChanges, StartRead } from "../repository-changes.js";
import { getScheduler } from "../scheduler.js";
import { withWipRow } from "./wip-row.js";

type PageResult = "appended" | "target_absent" | "failed" | "stale";

interface PageRequest {
	readonly through: string | undefined;
	readonly result: Promise<PageResult>;
}

/** A complete prefix being read in place of a replacement that came back shorter
 *  than the rows on screen. */
interface DepthRecovery {
	readonly revision: number;
	readonly sequence: number;
	readonly result: Promise<void>;
}

interface GraphPagesView {
	readonly repository: () => string;
	readonly changes: RepositoryChanges;
	/** Whether it is known which refs the user hid, so no page shows one. */
	readonly hiddenRefsKnown: () => boolean;
	readonly inFront: () => boolean;
	readonly dirty: () => boolean;
}

/** The list that draws the rows. */
interface GraphDrawing {
	readonly appended: (commits: readonly GraphCommit[]) => void;
	readonly replaced: (commits: readonly GraphCommit[]) => void;
	/** A refresh found the rows on screen current. */
	readonly confirmed: () => void;
	/** Remembers the row at the top of the list. What it returns scrolls back to
	 *  that row, unless the graph is no longer current or the user moved on. */
	readonly holdPlace: () => (isCurrent: () => boolean) => Promise<void>;
}

/** The commits of the graph read so far, page by page, and the reads that extend
 *  or replace them. */
export class GraphPages {
	// Rows arrive laid out and are never edited in place, so each change replaces
	// the list. Deep state would wrap every row in a proxy, and each append re-reads
	// every loaded row through those proxies in the lane, path and pill passes.
	#commits = $state.raw<readonly GraphCommit[]>([]);
	#laneCount = $state(1);
	#hasMore = $state(true);
	#pending = $state.raw<PageRequest>();
	#error = $state<string | null>(null);
	#revision = $state(0);
	#ready = $state(false);

	readonly wipLeads = $derived.by(() => this.view.dirty());
	/** The rows as the graph lists them, the uncommitted changes' first. */
	readonly rows = $derived(
		this.wipLeads ? withWipRow(this.#commits) : this.#commits,
	);
	readonly loading = $derived(this.#pending !== undefined);
	/** Until the first graph or its failure arrives there is nothing to show but
	 *  the wait: a page can be held back by the stored ref visibility read, and the
	 *  uncommitted changes row alone would read as a repository with no history. */
	readonly awaitingFirst = $derived(!this.#ready && this.#error === null);

	#mounted = true;
	/** Counts whole graphs, so an older answer never overwrites a newer graph. */
	#sequence = 0;
	#recovery: DepthRecovery | undefined;
	/** Whether a change was heard while no page could be read. */
	#refreshOwed = false;
	#drawing: GraphDrawing | undefined;

	/** A page read before this shows refs the user hid, or a graph whose next
	 *  change nobody reports. */
	readonly #readable = $derived.by(
		() => this.view.hiddenRefsKnown() && this.view.changes.listening,
	);
	readonly #refresh = new CoalescedTask(getScheduler(), () =>
		this.#replaceWith((depth) => this.#refreshed(depth)),
	);
	readonly #catchUp = new CoalescedTask(getScheduler(), () =>
		this.#replaceWith((depth) => this.#cachedTo(depth)),
	);

	constructor(private readonly view: GraphPagesView) {
		view.changes.follow("graph", (start) => this.#readAgain(start));
		$effect(() => {
			if (this.#readable) untrack(() => this.#open());
		});
		$effect(() => this.#followPublished());
		onDestroy(() => {
			this.#mounted = false;
			this.#refresh.dispose();
			this.#catchUp.dispose();
		});
	}

	get commits(): readonly GraphCommit[] {
		return this.#commits;
	}

	get laneCount(): number {
		return this.#laneCount;
	}

	get hasMore(): boolean {
		return this.#hasMore;
	}

	get error(): string | null {
		return this.#error;
	}

	get revision(): number {
		return this.#revision;
	}

	/** Whether a graph has been shown. */
	get ready(): boolean {
		return this.#ready;
	}

	/** Whether the backend named no newer graph than the one shown. */
	get upToDate(): boolean {
		return (this.view.changes.graphRevision ?? 0) <= this.#revision;
	}

	drawIn(drawing: GraphDrawing): void {
		this.#drawing = drawing;
	}

	/** Joins the page in flight or starts the next one. A target below that page
	 *  extends it, with up to a page of context. */
	loadMore(through?: string): PageRequest | undefined {
		if (!this.#mounted || !this.#readable || !this.#hasMore) return;
		if (this.#pending) return this.#pending;

		this.#error = null;
		this.#pending = { through, result: this.#readPage(through) };
		return this.#pending;
	}

	/** Loads the next page for the list. A jump whose commit is hidden can hold the
	 *  slot and append nothing, which leaves that page still to load. */
	async loadNext(): Promise<void> {
		let result = await this.loadMore()?.result;
		while (result === "target_absent") result = await this.loadMore()?.result;
	}

	/** Reads the graph the backend already rebuilt. */
	catchUp(): Promise<void> {
		return this.#catchUp.run();
	}

	requestCatchUp(): void {
		readAtOnce(this.#catchUp);
	}

	/** Forgets the revision of the graph shown, so the next one read is adopted
	 *  whatever its number. */
	forgetRevision(): void {
		this.#revision = 0;
	}

	/** Shows a graph read elsewhere, unless a newer one is already here. */
	show(response: GraphResponse): void {
		void this.#adopt(response, this.#sequence);
	}

	/** Reads the first page, once pages are readable, unless a graph is already
	 *  shown, and what changed before. */
	#open(): void {
		if (!this.#ready) void this.loadNext();
		if (this.#refreshOwed) this.#refresh.request();
		this.#refreshOwed = false;
	}

	/** Has the backend build the graph again from the repository. */
	#readAgain(start: StartRead): void {
		if (this.#readable) start(this.#refresh);
		else this.#refreshOwed = true;
	}

	/** Shows a graph the backend rebuilt by itself, once this one is in front. */
	#followPublished(): void {
		const published = this.view.changes.graphRevision;
		if (!this.#ready || !this.#readable || !this.view.inFront()) return;
		if (published === undefined) return;

		untrack(() => {
			if (published > this.#revision) this.requestCatchUp();
		});
	}

	async #readPage(through: string | undefined): Promise<PageResult> {
		let sequence = this.#sequence;
		const isStale = () => !this.#mounted || sequence !== this.#sequence;
		try {
			// The replacement is already available in the cache. Wait for its prefix
			// before choosing an offset and revision for another page.
			while (this.#recovery) await this.#recovery.result;
			if (!this.#mounted) return "stale";
			if (!this.#hasMore) return "target_absent";

			sequence = this.#sequence;
			const response = await this.#askForPage(through);
			// These rows were laid out under a graph that is gone, and the offset now
			// indexes the new one. The list asks again for whatever it still needs.
			if (isStale()) return "stale";
			if (response === null) return "target_absent";

			this.#append(response);
			return "appended";
		} catch (error) {
			if (isStale()) return "stale";
			if (isTrunkError(error) && error.code === "graph_changed") {
				await this.catchUp();
				return "stale";
			}

			this.#fail(error);
			return "failed";
		} finally {
			// Release the slot in the same turn as the append so effects observing
			// the new rows can start another page.
			if (this.#mounted) this.#pending = undefined;
		}
	}

	#askForPage(through: string | undefined): Promise<GraphResponse | null> {
		const offset = this.#commits.length;

		return safeInvoke("get_commit_graph", {
			path: this.view.repository(),
			offset,
			...(offset > 0 ? { revision: this.#revision } : {}),
			...(through === undefined ? {} : { through }),
		});
	}

	#append(response: GraphResponse): void {
		this.#describe(response);
		this.#commits = this.#commits.concat(response.commits);
		this.#hasMore = response.has_more;
		this.#drawing?.appended(response.commits);
	}

	/** Null when the rows on screen are the graph as it stands. */
	#refreshed(loaded: number): Promise<GraphResponse | null> {
		return safeInvoke("refresh_commit_graph", {
			path: this.view.repository(),
			loaded,
			shownRevision: this.#revision,
		});
	}

	async #cachedTo(loaded: number): Promise<GraphResponse> {
		const response = await safeInvoke("get_commit_graph", {
			path: this.view.repository(),
			offset: 0,
			loaded,
		});
		if (response === null) {
			throw new Error("Only a page asked for through a commit can be missing");
		}

		return response;
	}

	/** Reads a whole graph as deep as the one on screen, which stays when the read
	 *  fails. */
	async #replaceWith(
		read: (depth: number) => Promise<GraphResponse | null>,
	): Promise<void> {
		const sequence = ++this.#sequence;
		const depth = this.#commits.length;
		try {
			const response = await read(depth);
			if (response === null) this.#keep(sequence);
			else await this.#adopt(response, sequence);
		} catch (error) {
			if (!this.#mounted || sequence !== this.#sequence) return;
			if (failedForNoConnection(error)) return;

			this.#fail(error);
		}
	}

	/** The graph on screen is still the newest one. */
	#keep(readSequence: number): void {
		if (!this.#mounted || readSequence !== this.#sequence) return;

		this.#error = null;
		this.#drawing?.confirmed();
	}

	#adopt(
		response: GraphResponse,
		readSequence: number,
	): Promise<void> | undefined {
		// A visibility command and a refresh can return in either order. The
		// backend revision orders their snapshots, including a prefix still being
		// expanded. The request sequence breaks ties within the same revision.
		const newest = Math.max(this.#revision, this.#recovery?.revision ?? 0);
		if (
			!this.#mounted ||
			response.revision < newest ||
			(response.revision === newest && readSequence !== this.#sequence)
		) {
			return;
		}

		const depth = this.#commits.length;
		if (response.commits.length >= depth || !response.has_more) {
			this.#replace(response);
			return;
		}

		return this.#recover(response, depth);
	}

	/** A page landed after the replacement's depth was chosen. Stops appending old
	 *  pages and gets one complete prefix from the cache before showing it. */
	#recover(response: GraphResponse, depth: number): Promise<void> {
		const sequence = ++this.#sequence;
		const result = this.#deepen(response, { depth, sequence }).finally(() => {
			if (this.#recovery?.result === result) this.#recovery = undefined;
		});
		this.#recovery = { revision: response.revision, sequence, result };

		return result;
	}

	async #deepen(
		response: GraphResponse,
		{ depth, sequence }: { readonly depth: number; readonly sequence: number },
	): Promise<void> {
		const isStale = () =>
			!this.#mounted || this.#recovery?.sequence !== sequence;
		let expanded: GraphResponse;
		try {
			expanded = await this.#cachedTo(depth);
		} catch (error) {
			if (isStale()) return;

			this.#replace(response);
			this.#fail(error);
			return;
		}
		if (isStale()) return;

		// Held at installation, so a scroll or jump while either read was in flight
		// owns the viewport.
		const restorePlace = this.#drawing?.holdPlace();
		this.#replace(expanded);
		const installed = this.#sequence;

		await restorePlace?.(() => this.#mounted && installed === this.#sequence);
	}

	#replace(response: GraphResponse): void {
		this.#recovery = undefined;
		this.#sequence += 1;
		this.#describe(response);
		this.#commits = response.commits;
		this.#hasMore = response.has_more;
		this.#error = null;
		this.#drawing?.replaced(response.commits);
	}

	/** The view's first graph can predate a change the watcher reported before this
	 *  view's listener could hear it, which an unchecked one says. The listener
	 *  hears every change after that, so later graphs say nothing. */
	#describe(response: GraphResponse): void {
		if (!this.#ready && !response.checked) this.view.changes.missed();
		this.#ready = true;
		this.#revision = response.revision;
		this.#laneCount = response.max_columns;
	}

	#fail(error: unknown): void {
		this.#error = errorMessage(error, "Failed to load commits");
	}
}
