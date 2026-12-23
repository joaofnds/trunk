import { onDestroy } from "svelte";
import type { RebasePreviewTarget } from "../command-arguments.js";
import type { FormRequest } from "../form-request.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import type { OpenMessageEditor } from "./branch-menu.js";
import {
	type CheckoutOutcome,
	checkOutLocalBranch,
	checkOutRemoteBranch,
	createBranch,
} from "./checkout.js";
import type { ListedRef } from "./ref-list.js";
import { showRefMenu } from "./ref-menu.js";

interface SidebarRefActionsView {
	readonly remoteState: RemoteState;
	/** The branch checked out, or undefined while HEAD is detached. */
	readonly head: string | undefined;
	readonly search: string;
	/** Whether the working tree has changes, once that is known. */
	readonly dirty: boolean | undefined;
	readonly openMessageEditor?: OpenMessageEditor;
	readonly openRebaseEditor?: (target: RebasePreviewTarget) => void;
	readonly goTo: (refNameOrOid: string) => void;
	/** Shows the refs an action has changed. */
	readonly onchanged: () => Promise<void>;
}

/** What the sidebar's rows do with their refs. */
export class SidebarRefActions {
	readonly #path: string;
	readonly #view: SidebarRefActionsView;
	/** The full name of the ref being checked out. */
	#checkingOut = $state<string | null>(null);
	/** The full name of the ref whose checkout would have overwritten changes. */
	#refused = $state<string | null>(null);
	/** A form a menu entry has put in front of the user. */
	form = $state.raw<FormRequest | null>(null);
	#closed = false;

	constructor(path: string, view: SidebarRefActionsView) {
		this.#path = path;
		this.#view = view;
		onDestroy(() => {
			this.#closed = true;
		});

		// A refusal says the working tree has changes, so it goes once that has
		// stopped being true, and not on every refresh.
		$effect(() => {
			if (view.dirty === false) this.#refused = null;
		});
		$effect(() => {
			if (view.search) this.#refused = null;
		});
	}

	isCheckingOut({ refName }: ListedRef): boolean {
		return this.#checkingOut === refName;
	}

	isRefused({ refName }: ListedRef): boolean {
		return this.#refused === refName;
	}

	goTo(refNameOrOid: string): void {
		this.#view.goTo(refNameOrOid);
	}

	async checkOut(ref: ListedRef): Promise<void> {
		this.#refused = null;
		this.#checkingOut = ref.refName;

		const outcome = await this.#checkOut(ref);
		if (outcome === "conflict") this.#refused = ref.refName;
		if (outcome === "checked-out") await this.#view.onchanged();

		this.#checkingOut = null;
	}

	/** Creates a branch at HEAD and checks it out. Answers whether it did. */
	async createBranch(name: string): Promise<boolean> {
		const created =
			(await createBranch(this.#path, { name })) === "checked-out";
		if (created) await this.#view.onchanged();

		return created;
	}

	openMenu(ref: ListedRef): Promise<void> {
		const { head, remoteState, openMessageEditor, openRebaseEditor } =
			this.#view;

		return showRefMenu(ref, {
			repoPath: this.#path,
			head,
			remoteState,
			openMessageEditor,
			openRebaseEditor,
			ask: (form) => {
				this.form = form;
			},
			checkOut: () => this.checkOut(ref),
			onScreen: () => !this.#closed,
			onchanged: this.#view.onchanged,
		});
	}

	#checkOut({ refType, refName, shown }: ListedRef): Promise<CheckoutOutcome> {
		return refType === "RemoteBranch"
			? checkOutRemoteBranch(this.#path, refName)
			: checkOutLocalBranch(this.#path, shown);
	}
}
