import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { RevSpec } from "../command-arguments.js";
import type { MarkdownDiff } from "../command-replies.js";
import type { Scheduler } from "../scheduler.js";
import { TrunkError } from "../trunk-error.js";
import { type MarkdownDiffRequest, renderMarkdownDiff } from "./markdown.js";

type RenderedDiffState =
	| { readonly kind: "loading" }
	| { readonly kind: "rows"; readonly diff: MarkdownDiff }
	| { readonly kind: "error"; readonly message: string };

interface RenderedDiffView {
	readonly request: () => MarkdownDiffRequest;
	readonly refreshToken: () => number;
}

const LOADING: RenderedDiffState = { kind: "loading" };

/** The last answer stays while the same request is read again, so the view
 *  keeps its scroll position. */
export class RenderedDiffLoad {
	readonly #request: MarkdownDiffRequest;
	readonly #key: string;
	#answer = $state.raw<{ key: string; state: RenderedDiffState } | null>(null);
	#next: MarkdownDiffRequest | null = null;
	readonly #reads: CoalescedTask;

	constructor(view: RenderedDiffView, scheduler: Scheduler) {
		this.#request = $derived(view.request());
		this.#key = $derived(JSON.stringify(this.#request));

		this.#reads = new CoalescedTask(scheduler, () => this.#read());
		onDestroy(() => this.#reads.dispose());

		$effect(() => {
			const request = this.#request;
			void view.refreshToken();

			const shown = untrack(() => this.state.kind);
			if (shown === "rows" && isPinned(request)) {
				this.#next = null;
				return;
			}

			if (shown === "error") this.#answer = null;
			this.#ask(request);
		});
	}

	get state(): RenderedDiffState {
		return this.#answer?.key === this.#key ? this.#answer.state : LOADING;
	}

	retry(): void {
		this.#answer = null;
		this.#ask(this.#request);
	}

	#ask(request: MarkdownDiffRequest): void {
		this.#next = request;
		this.#reads.request();
	}

	async #read() {
		const request = this.#next;
		if (!request) return;

		const state = await readState(request);
		const key = JSON.stringify(request);
		if (key === this.#key) this.#answer = { key, state };
	}
}

async function readState(
	request: MarkdownDiffRequest,
): Promise<RenderedDiffState> {
	try {
		return { kind: "rows", diff: await renderMarkdownDiff(request) };
	} catch (error) {
		return {
			kind: "error",
			message:
				error instanceof TrunkError
					? error.message
					: "Could not render the Markdown",
		};
	}
}

function isPinned({ before, after }: MarkdownDiffRequest): boolean {
	return isPinnedRev(before) && isPinnedRev(after);
}

function isPinnedRev({ type }: RevSpec): boolean {
	return type === "commit" || type === "empty";
}
