import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { RebasePreviewTarget } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import type { FormRequest } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { checkOutRef } from "../refs/checkout.js";
import { showRefMenu } from "../refs/ref-menu.js";
import type { BranchRef, GraphRef } from "../refs/shown-ref.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import type { Scheduler } from "../scheduler.js";
import { showStashMenu } from "../staging/stash-menu.js";
import { type CommitMenuView, showCommitMenu } from "./commit-menu.js";
import type { ComparedCommits } from "./compare-select.js";

interface GraphMenusView {
	readonly repository: () => string;
	readonly remoteState: () => RemoteState;
	readonly commits: () => readonly GraphCommit[];
	readonly headBranch: () => string | null;
	readonly selected: () => string | null;
	readonly inReview: (oid: string) => boolean;
	readonly activeReviewId: () => string | null;
	readonly compare: (commits: ComparedCommits) => void;
	readonly messageEditor: () => OpenMessageEditor;
	readonly rebaseEditor: () => (target: RebasePreviewTarget) => void;
}

export class GraphMenus {
	readonly stashes: CoalescedTask;
	#stashOids = $state.raw<ReadonlySet<string> | null>(null);
	#form = $state.raw<FormRequest | null>(null);
	// The base is a commit of one review's set and means nothing in another's.
	#rangeBase = $derived.by<string | null>(() => {
		void this.view.activeReviewId();

		return null;
	});
	#onScreen = true;

	readonly #headCommit = $derived.by(() =>
		this.view.commits().find((commit) => commit.is_head),
	);

	readonly #checkedOut = $derived.by(() => {
		const head = this.#headCommit;
		if (head === undefined) return this.view.headBranch();

		const branch = head.refs.find(
			(ref) => ref.ref_type === "LocalBranch" && ref.is_head,
		);

		return branch?.short_name ?? null;
	});

	constructor(
		scheduler: Scheduler,
		private readonly view: GraphMenusView,
	) {
		this.stashes = new CoalescedTask(scheduler, () => this.#readStashes());
		onDestroy(() => {
			this.#onScreen = false;
			this.stashes.dispose();
		});
	}

	get form(): FormRequest | null {
		return this.#form;
	}

	get rangeBase(): string | null {
		return this.#rangeBase;
	}

	readonly closeForm = (): void => {
		this.#form = null;
	};

	readonly ofCommit = (event: MouseEvent, commit: GraphCommit): void => {
		event.preventDefault();
		if (!commit.is_stash) {
			void showCommitMenu(commit, this.#commitView(), event);
		} else if (this.#stashOids === null || this.#stashOids.has(commit.oid)) {
			const { oid, summary: message } = commit;
			void showStashMenu(this.view.repository(), { oid, message }, event);
		}
	};

	readonly ofRef = (event: MouseEvent, ref: GraphRef): void => {
		event.preventDefault();
		event.stopPropagation();
		if (ref.refType === "DetachedHead" && this.#headCommit !== undefined) {
			this.ofCommit(event, this.#headCommit);
			return;
		}

		void showRefMenu(
			ref,
			{
				repoPath: this.view.repository(),
				head: this.#checkedOut,
				remoteState: this.view.remoteState(),
				openMessageEditor: this.view.messageEditor(),
				openRebaseEditor: this.view.rebaseEditor(),
				ask: this.#ask,
				checkOut: this.#checkOut,
				onScreen: () => this.#onScreen,
			},
			event,
		);
	};

	readonly checkOut = (event: MouseEvent, ref: BranchRef): void => {
		event.preventDefault();
		event.stopPropagation();
		this.#checkOut(ref);
	};

	readonly #checkOut = (ref: BranchRef): void => {
		if (ref.isHead) return;

		void checkOutRef(this.view.repository(), ref);
	};

	readonly #ask = (form: FormRequest): void => {
		this.#form = form;
	};

	#commitView(): CommitMenuView {
		return {
			repoPath: this.view.repository(),
			commits: this.view.commits(),
			head: this.#checkedOut,
			selected: this.view.selected(),
			inReview: this.view.inReview,
			rangeBase: {
				oid: this.#rangeBase,
				set: (oid) => {
					this.#rangeBase = oid;
				},
			},
			compare: this.view.compare,
			openMessageEditor: this.view.messageEditor(),
			openRebaseEditor: this.view.rebaseEditor(),
			ask: this.#ask,
		};
	}

	async #readStashes(): Promise<void> {
		const path = this.view.repository();
		const oids = await stashesIn(path);
		if (this.#onScreen && path === this.view.repository()) {
			this.#stashOids = oids;
		}
	}
}

async function stashesIn(path: string): Promise<ReadonlySet<string> | null> {
	try {
		const stashes = await safeInvoke("list_stashes", { path });
		return new Set(stashes.map((stash) => stash.oid));
	} catch {
		return null;
	}
}
