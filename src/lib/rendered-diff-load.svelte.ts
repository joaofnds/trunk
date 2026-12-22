import { onDestroy, untrack } from "svelte";
import { createCoalescedTask } from "./coalesced-task.js";
import type { RevSpec } from "./command-arguments.js";
import type { MarkdownDiff } from "./command-replies.js";
import { isTrunkError } from "./invoke.js";
import { type MarkdownDiffRequest, renderMarkdownDiff } from "./markdown.js";
import type { Scheduler } from "./scheduler.js";

export type RenderedDiffState =
	| { readonly kind: "loading" }
	| { readonly kind: "rows"; readonly diff: MarkdownDiff }
	| { readonly kind: "error"; readonly message: string };

interface RenderedDiffView {
	readonly request: () => MarkdownDiffRequest;
	/** Changes whenever the repository did. */
	readonly refreshToken: () => number;
}

const LOADING: RenderedDiffState = { kind: "loading" };

/** Reads the rendered diff a view asks for, and again as the repository
 *  changes. The last answer stays while the same request is read again, so the
 *  view keeps its scroll position. */
export class RenderedDiffLoad {
	readonly #request: MarkdownDiffRequest;
	readonly #key: string;
	#answer = $state.raw<{ key: string; state: RenderedDiffState } | null>(null);
	#next: MarkdownDiffRequest | null = null;

	constructor(view: RenderedDiffView, scheduler: Scheduler) {
		this.#request = $derived(view.request());
		this.#key = $derived(JSON.stringify(this.#request));

		const reads = createCoalescedTask(scheduler, () => this.#read());
		onDestroy(() => reads.dispose());

		$effect(() => {
			const request = this.#request;
			void view.refreshToken();

			const shown = untrack(() => this.state.kind);
			if (shown === "rows" && isPinned(request)) {
				this.#next = null;
				return;
			}

			if (shown === "error") this.#answer = null;
			this.#next = request;
			reads.request();
		});
	}

	get state(): RenderedDiffState {
		return this.#answer?.key === this.#key ? this.#answer.state : LOADING;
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
			message: isTrunkError(error)
				? error.message
				: "Failed to render markdown",
		};
	}
}

/** Whether both sides are commits, which read the same however often. */
function isPinned({ before, after }: MarkdownDiffRequest): boolean {
	return isPinnedRev(before) && isPinnedRev(after);
}

function isPinnedRev({ type }: RevSpec): boolean {
	return type === "commit" || type === "empty";
}
