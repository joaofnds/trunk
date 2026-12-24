import type { DiffRequestOptions } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { atEitherPath, type FileKey, fileKey } from "../files/file-status.js";
import {
	type ComparePair,
	cmdClick,
	plainClick,
	type SelectionState,
	type SelectModifiers,
	shiftClick,
} from "../graph/compare-select.js";
import { isWipRow } from "../graph/wip-row.js";
import { safeInvoke } from "../invoke.js";
import type { CommitNav } from "../types.js";
import type {
	CommitOpening,
	CommitSelection,
} from "./commit-selection.svelte.js";
import { computeCommitNav } from "./commitNav.js";
import type { Comparison } from "./comparison.svelte.js";

interface CommitGraphView {
	scrollToOid(oid: string, isStillRequested?: () => boolean): Promise<void>;
}

interface CommitNavigationView {
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly graph: () => CommitGraphView | null;
	/** Brings a pressed commit's pane into view. */
	readonly onselect: () => void;
	/** Brings a comparison's pane into view. */
	readonly oncompare: () => void;
	/** Told that a link or a list is about to lead to another commit. */
	readonly onjump: () => void;
}

const FULL_OID = /^[0-9a-f]{40}$/i;

/**
 * Moves the window between commits: the graph's clicks, the details pane's pager
 * and links, a ref of the sidebar, and the comparisons they make. Each move is
 * an intent, and what an earlier one was still doing stops at the next.
 */
export class CommitNavigation {
	#intent = 0;
	// The rows the graph last reported, the same while a diff, the review panel or
	// the rebase editor covers it. Raw, like the graph's own list: the rows are
	// replaced, never edited, and a proxy on each would tax every walk over them.
	#rows = $state.raw<readonly GraphCommit[]>([]);
	#hasMore = $state(false);
	/** The commits before and after the one on show. */
	readonly pager = $derived.by(() => this.#pagerAt(this.view.commit.oid));
	/** The commits before and after the one pressed last. */
	readonly requestedPager = $derived.by(() => {
		const { oid, requestedOid } = this.view.commit;

		return requestedOid === oid ? this.pager : this.#pagerAt(requestedOid);
	});
	readonly compared: ReadonlySet<string> = $derived.by(
		() => new Set(this.view.comparison.requested?.picked ?? []),
	);
	/** The topmost row of HEAD's chain, which is HEAD itself, detached or not. */
	readonly headOid = $derived(
		this.#rows.find((commit) => commit.in_head_chain)?.oid ?? null,
	);

	constructor(private readonly view: CommitNavigationView) {}

	showRows(rows: readonly GraphCommit[], hasMore: boolean) {
		this.#rows = rows;
		this.#hasMore = hasMore;
	}

	/** Whether nothing moved the window since this was asked, for work that ends
	 *  after a wait. */
	intent(): () => boolean {
		const intent = this.#intent;
		const repository = this.view.repository();

		return () =>
			repository !== null &&
			repository === this.view.repository() &&
			intent === this.#intent;
	}

	/** Drops a press whose commit is still being read. */
	cancelPress() {
		this.#intent += 1;
		this.view.commit.cancel();
	}

	clear() {
		this.#intent += 1;
		this.view.commit.clear();
	}

	async select(oid: string, opening?: CommitOpening) {
		this.#intent += 1;
		// A single commit replaces a comparison. `show` starts this read before it
		// asks for its own comparison, so the one closed here is the old one.
		if (this.view.comparison.requested !== null) this.view.comparison.close();
		this.view.onselect();

		await this.view.commit.press(oid, opening);
	}

	/** Selects `oid` and centers the graph on it. */
	async goTo(oid: string) {
		const { commit, graph } = this.view;
		const selected = this.select(oid);
		const isCurrent = this.intent();

		await selected;
		if (!isCurrent() || commit.requestedOid !== oid || commit.oid !== oid)
			return;

		await graph()?.scrollToOid(oid, isCurrent);
	}

	/** Goes to the commit a link names, which the reader can go back from. */
	async jumpTo(oid: string) {
		if (oid !== this.view.commit.requestedOid) this.view.onjump();

		await this.goTo(oid);
	}

	/** Goes to the commit a ref or a full oid, as a stash gives, names. */
	async goToRef(name: string) {
		const path = this.view.repository();
		if (path === null) return;

		this.cancelPress();
		const isCurrent = this.intent();
		let oid: string;
		try {
			oid = FULL_OID.test(name)
				? name
				: await safeInvoke("resolve_ref", { path, refName: name });
		} catch (e) {
			if (isCurrent()) reportErrorToast(e, `Could not go to ${name}`);
			return;
		}
		if (!isCurrent()) return;

		await this.jumpTo(oid);
	}

	/** A click on a row: alone it selects the commit and ends any comparison, and
	 *  with a modifier it compares the commit with what is selected. */
	async click(oid: string, modifiers?: SelectModifiers) {
		const current: SelectionState = {
			selectedOid: this.view.commit.requestedOid,
			compare: this.view.comparison.requested,
		};
		if (modifiers?.compare) await this.show(cmdClick(current, oid));
		else if (modifiers?.range)
			await this.show(
				shiftClick(current, oid, this.#commitOids(), (child) =>
					this.#firstParentOf(child),
				),
			);
		else if (current.compare !== null)
			await this.show(plainClick(current, oid));
		else await this.select(oid);
	}

	async show({ selectedOid, compare }: SelectionState) {
		const { requestedOid } = this.view.commit;
		let selected: Promise<void> | undefined;
		if (selectedOid === null) {
			if (requestedOid !== null) this.clear();
		} else if (selectedOid !== requestedOid)
			selected = this.select(selectedOid);

		await Promise.all([selected, this.#compare(compare)]);
	}

	async compareCommits(baseOid: string, targetOid: string) {
		await this.show({
			selectedOid: baseOid,
			compare: { baseOid, targetOid, picked: [baseOid, targetOid] },
		});
	}

	/** Compares a merge with one of its parents. The merge stays selected, so
	 *  closing the comparison returns to it. */
	async compareParent(mergeOid: string, parentOid: string) {
		await this.show({
			selectedOid: mergeOid,
			compare: {
				baseOid: parentOid,
				targetOid: mergeOid,
				picked: [mergeOid, parentOid],
			},
		});
	}

	closeComparison() {
		this.#intent += 1;
		this.view.comparison.close();
	}

	swapComparison() {
		this.#intent += 1;

		return this.view.comparison.swap(this.view.commit.requestedOid);
	}

	openComparedFile(path: FileKey) {
		this.#intent += 1;

		return this.view.comparison.diff.open(path, this.view.options());
	}

	/** Shows `selection`, then the file `path` of its comparison. */
	async showComparedFile(selection: SelectionState, path: FileKey) {
		const shown = this.show(selection);
		const isCurrent = this.intent();

		await shown;
		if (isCurrent()) await this.openComparedFile(path);
	}

	async openFile(path: FileKey) {
		this.cancelPress();
		await this.view.commit.openFile(path);
	}

	/** Opens the file `path` names in the commit on show, on either side of a
	 *  rename, and closes the diff when the commit has none. */
	async openFileAt(path: FileKey) {
		const { commit } = this.view;
		const file = atEitherPath(commit.details.files, path);
		if (!file || commit.oid === null) {
			commit.closeFile();
			return;
		}

		await commit.openFile(fileKey(file));
	}

	#compare(pair: ComparePair | null) {
		const { comparison } = this.view;
		if (pair === comparison.requested) return;
		if (pair === null) return this.closeComparison();

		this.#intent += 1;
		this.view.oncompare();

		return comparison.select(pair);
	}

	#pagerAt(oid: string | null): CommitNav | null {
		return computeCommitNav(this.#rows, oid, this.#hasMore);
	}

	#commitOids(): string[] {
		return this.#rows.filter((row) => !isWipRow(row)).map((row) => row.oid);
	}

	#firstParentOf(oid: string): string | null {
		return this.#rows.find((row) => row.oid === oid)?.parent_oids[0] ?? null;
	}
}
