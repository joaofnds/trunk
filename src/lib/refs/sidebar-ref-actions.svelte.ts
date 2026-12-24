import { onDestroy } from "svelte";
import type { RebasePreviewTarget } from "../command-arguments.js";
import type { FormRequest } from "../form-request.js";
import type { OpenMessageEditor } from "../message-editor.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import { checkOutRef, createBranch } from "./checkout.js";
import { showRefMenu } from "./ref-menu.js";
import type { BranchRef, ListedRef } from "./shown-ref.js";

interface SidebarRefActionsView {
	readonly remoteState: RemoteState;
	readonly head: string | undefined;
	readonly search: string;
	readonly dirty: boolean | undefined;
	readonly openMessageEditor: OpenMessageEditor;
	readonly openRebaseEditor: (target: RebasePreviewTarget) => void;
	readonly goTo: (refNameOrOid: string) => void;
	readonly onchanged: () => Promise<void>;
}

export class SidebarRefActions {
	readonly #path: string;
	readonly #view: SidebarRefActionsView;
	#checkingOut = $state<string | null>(null);
	#refused = $state<string | null>(null);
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

	async checkOut(ref: BranchRef): Promise<void> {
		this.#refused = null;
		this.#checkingOut = ref.refName;

		const outcome = await checkOutRef(this.#path, ref);
		if (outcome === "conflict") this.#refused = ref.refName;
		if (outcome === "checked-out") await this.#view.onchanged();

		this.#checkingOut = null;
	}

	async createBranch(name: string): Promise<boolean> {
		const outcome = await createBranch(this.#path, { name });
		const created = outcome === "checked-out";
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
			checkOut: (branch) => this.checkOut(branch),
			onScreen: () => !this.#closed,
			onchanged: this.#view.onchanged,
		});
	}
}
