import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { RebasePreviewTarget } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import type { FormRequest } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../refs/branch-menu.js";
import { checkOutRef } from "../refs/checkout.js";
import { showRefMenu } from "../refs/ref-menu.js";
import type { BranchRef, GraphRef } from "../refs/shown-ref.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import type { Scheduler } from "../scheduler.js";
import {
	type CommitMenuView,
	showCommitMenu,
	showStashMenu,
} from "./commit-menu.js";

interface GraphMenusView {
	readonly repository: () => string;
	readonly remoteState: () => RemoteState;
	readonly commits: () => readonly GraphCommit[];
	/** The branch checked out, for while HEAD's row is not yet loaded. */
	readonly headBranch: () => string | undefined;
	/** The commit whose details are on show. */
	readonly selected: () => string | null;
	readonly inReview: (oid: string) => boolean;
	readonly activeReview: () => string | null;
	readonly compare: (base: string, target: string) => void;
	readonly messageEditor: () => OpenMessageEditor;
	readonly rebaseEditor: () => (target: RebasePreviewTarget) => void;
}

/**
 * The menus of the graph's commits, stashes and refs, and what they leave open:
 * a form to fill in, and the base of a range chosen for the review. Construct
 * during component initialisation.
 */
export class GraphMenus {
	/** Reads which commits are stashes the user can still act on. */
	readonly stashes: CoalescedTask;
	/** Null while they have not been read. */
	#stashOids = $state.raw<ReadonlySet<string> | null>(null);
	#form = $state.raw<FormRequest | null>(null);
	#rangeBase = $state<string | null>(null);
	#onScreen = true;

	readonly #checkedOut = $derived.by(() => {
		const head = this.view.commits().find((commit) => commit.is_head);
		if (head === undefined) return this.view.headBranch();

		return head.refs.find(
			(ref) => ref.ref_type === "LocalBranch" && ref.is_head,
		)?.short_name;
	});

	constructor(
		scheduler: Scheduler,
		private readonly view: GraphMenusView,
	) {
		this.stashes = new CoalescedTask(scheduler, () => this.#readStashes());
		$effect(() => {
			// The base is a commit of one review's set and means nothing in another's.
			void view.activeReview();
			this.#rangeBase = null;
		});
		onDestroy(() => {
			this.#onScreen = false;
			this.stashes.dispose();
		});
	}

	/** The form in front of the user, or null while none is. */
	get form(): FormRequest | null {
		return this.#form;
	}

	/** The commit "Set as review base" chose, until its range is added. */
	get rangeBase(): string | null {
		return this.#rangeBase;
	}

	readonly closeForm = (): void => {
		this.#form = null;
	};

	submitForm(values: Record<string, string>): void {
		const form = this.#form;
		this.#form = null;
		void form?.onsubmit(values);
	}

	readonly ofCommit = (event: MouseEvent, commit: GraphCommit): void => {
		event.preventDefault();
		if (!commit.is_stash) void showCommitMenu(commit, this.#commitView());
		else if (this.#stashOids === null || this.#stashOids.has(commit.oid))
			void showStashMenu(this.view.repository(), commit);
	};

	readonly ofRef = (event: MouseEvent, ref: GraphRef): void => {
		event.preventDefault();
		event.stopPropagation();
		void showRefMenu(ref, {
			repoPath: this.view.repository(),
			head: this.#checkedOut,
			remoteState: this.view.remoteState(),
			openMessageEditor: this.view.messageEditor(),
			openRebaseEditor: this.view.rebaseEditor(),
			ask: this.#ask,
			checkOut: this.#checkOut,
			onScreen: () => this.#onScreen,
		});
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
		if (this.#onScreen && path === this.view.repository())
			this.#stashOids = oids;
	}
}

/** The stashes of a repository, or null when they cannot be read. */
async function stashesIn(path: string): Promise<ReadonlySet<string> | null> {
	try {
		const stashes = await safeInvoke("list_stashes", { path });
		return new Set(stashes.map((stash) => stash.oid));
	} catch {
		return null;
	}
}
