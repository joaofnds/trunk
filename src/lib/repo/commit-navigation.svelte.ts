import { reportErrorToast } from "../error-report.js";
import { atEitherPath, type FileKey, fileKey } from "../files/file-status.js";
import {
	type ComparedCommits,
	type ComparePair,
	cmdClick,
	plainClick,
	type RowClick,
	type SelectionState,
	shiftClick,
} from "../graph/compare-select.js";
import type { GraphPages } from "../graph/graph-pages.svelte.js";
import type { GraphSelection } from "../graph/graph-selection.js";
import { safeInvoke } from "../invoke.js";
import { type CommitPager, pagerAt } from "./commit-pager.js";
import type {
	CommitOpening,
	CommitSelection,
} from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";

export interface CommitGraphView {
	scrollToOid(oid: string, isStillRequested: () => boolean): Promise<void>;
}

interface CommitNavigationView {
	readonly commit: CommitSelection;
	readonly comparison: Comparison;
	readonly pages: GraphPages;
	readonly repository: () => string | null;
	readonly graph: () => CommitGraphView | null;
	readonly onselect: () => void;
	readonly oncompare: () => void;
	readonly onopencompared: () => void;
	readonly onjump: () => void;
}

const FULL_OID = /^[0-9a-f]{40}$/i;

export class CommitNavigation implements GraphSelection {
	#intent = 0;
	readonly pager = $derived.by(() => this.#pagerAt(this.view.commit.oid));
	readonly requestedPager = $derived.by(() => {
		const { oid, requestedOid } = this.view.commit;

		return requestedOid === oid ? this.pager : this.#pagerAt(requestedOid);
	});
	readonly compared: ReadonlySet<string> = $derived.by(
		() => new Set(this.view.comparison.requested?.picked ?? []),
	);
	readonly headOid = $derived.by(
		() =>
			this.view.pages.commits.find((commit) => commit.in_head_chain)?.oid ??
			null,
	);

	constructor(private readonly view: CommitNavigationView) {}

	get shownOid(): string | null {
		return this.view.commit.oid;
	}

	get requestedOid(): string | null {
		return this.view.commit.requestedOid;
	}

	watchForRequests(): () => boolean {
		const intent = this.#intent;
		const repository = this.view.repository();

		return () =>
			repository !== null &&
			repository === this.view.repository() &&
			intent === this.#intent;
	}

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
		// `show` starts this read before it asks for its own comparison, so the one closed
		// here is the old one.
		if (this.view.comparison.requested !== null) this.view.comparison.close();
		this.view.onselect();

		await this.view.commit.press(oid, opening);
	}

	async goTo(oid: string) {
		const { commit, graph } = this.view;
		const selected = this.select(oid);
		const isCurrent = this.watchForRequests();

		await selected;
		if (!isCurrent() || commit.requestedOid !== oid || commit.oid !== oid) {
			return;
		}

		await graph()?.scrollToOid(oid, isCurrent);
	}

	async jumpTo(oid: string) {
		if (oid !== this.view.commit.requestedOid) this.view.onjump();

		await this.goTo(oid);
	}

	async goToRef(name: string) {
		const path = this.view.repository();
		if (path === null) return;

		this.cancelPress();
		const isCurrent = this.watchForRequests();
		let oid: string;
		try {
			oid = FULL_OID.test(name)
				? name
				: await safeInvoke("resolve_ref", { path, refName: name });
		} catch (error) {
			if (isCurrent()) reportErrorToast(error, `Could not go to ${name}`);
			return;
		}

		if (!isCurrent()) return;

		await this.jumpTo(oid);
	}

	async click(oid: string, click: RowClick) {
		const current: SelectionState = {
			selectedOid: this.view.commit.requestedOid,
			compare: this.view.comparison.requested,
		};
		if (click === "compare") {
			await this.show(cmdClick(current, oid));
		} else if (click === "range") {
			await this.show(
				shiftClick(current, oid, this.#commitOids(), (child) =>
					this.#firstParentOf(child),
				),
			);
		} else if (current.compare === null) {
			await this.select(oid);
		} else {
			await this.show(plainClick(current, oid));
		}
	}

	async show({ selectedOid, compare }: SelectionState) {
		const requestedOid = this.view.commit.requestedOid;
		let selected: Promise<void> | undefined;
		if (selectedOid === null) {
			if (requestedOid !== null) this.clear();
		} else if (selectedOid !== requestedOid) {
			selected = this.select(selectedOid);
		}

		await Promise.all([selected, this.#compare(compare)]);
	}

	async compareCommits({ baseOid, targetOid }: ComparedCommits) {
		await this.show({
			selectedOid: baseOid,
			compare: { baseOid, targetOid, picked: [baseOid, targetOid] },
		});
	}

	async compareParent({
		mergeOid,
		parentOid,
	}: {
		readonly mergeOid: string;
		readonly parentOid: string;
	}) {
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
		this.view.onopencompared();

		return this.view.comparison.diff.open(path);
	}

	async showComparedFile(selection: SelectionState, path: FileKey) {
		const shown = this.show(selection);
		const isCurrent = this.watchForRequests();

		await shown;
		if (isCurrent()) await this.openComparedFile(path);
	}

	async openFile(path: FileKey) {
		this.cancelPress();
		await this.view.commit.openFile(path);
	}

	async openFileAt(path: FileKey) {
		const commit = this.view.commit;
		const file = atEitherPath(commit.details.files, path);
		if (!file || commit.oid === null) {
			commit.closeFile();
			return;
		}

		await commit.openFile(fileKey(file));
	}

	#compare(pair: ComparePair | null) {
		if (pair === this.view.comparison.requested) return;

		if (pair === null) return this.closeComparison();

		this.#intent += 1;
		this.view.oncompare();

		return this.view.comparison.select(pair);
	}

	#pagerAt(oid: string | null): CommitPager | null {
		return oid === null ? null : pagerAt(oid, this.view.pages);
	}

	#commitOids(): string[] {
		return this.view.pages.commits.map(({ oid }) => oid);
	}

	#firstParentOf(oid: string): string | null {
		const child = this.view.pages.commits.find((row) => row.oid === oid);

		return child?.parent_oids[0] ?? null;
	}
}
