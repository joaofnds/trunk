import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { RefsResponse } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/machine-connections.svelte.js";
import type { Scheduler } from "../scheduler.js";
import { NO_REFS, type RefList, refListOf } from "./ref-list.js";

interface SidebarRefsView {
	/** Moves each time something may have changed the refs. */
	readonly refreshSignal: number;
	/** Whether the signal reads them now, rather than once changes settle. */
	readonly refreshImmediately: boolean;
	readonly onread: (refs: RefsResponse) => void;
}

/** A repository's refs, read again as they change while the sidebar is open. */
export class SidebarRefs {
	readonly #path: string;
	readonly #view: SidebarRefsView;
	readonly #reading: CoalescedTask;
	#list = $state.raw<RefList | null>(null);
	#loading = $state(false);
	#closed = false;

	constructor(path: string, scheduler: Scheduler, view: SidebarRefsView) {
		this.#path = path;
		this.#view = view;
		this.#reading = new CoalescedTask(scheduler, () => this.#read());
		onDestroy(() => {
			this.#closed = true;
			this.#reading.dispose();
		});

		void this.reload();
		$effect(() => {
			if (view.refreshSignal > 0) untrack(() => this.#refresh());
		});
	}

	get list(): RefList {
		return this.#list ?? NO_REFS;
	}

	/** Whether the refs have been read at least once. */
	get known(): boolean {
		return this.#list !== null;
	}

	get loading(): boolean {
		return this.#loading;
	}

	reload(): Promise<void> {
		return this.#reading.run();
	}

	#refresh(): void {
		if (this.#view.refreshImmediately) void this.#reading.run();
		else this.#reading.request();
	}

	async #read(): Promise<void> {
		this.#loading = true;
		try {
			const refs = await safeInvoke("list_refs", { path: this.#path });
			if (this.#closed) return;

			this.#list = refListOf(refs);
			this.#view.onread(refs);
		} catch (e) {
			// The refs read last stay: a read that fails says nothing about them.
			if (this.#closed || this.known || failedForNoConnection(e)) return;

			reportErrorToast(e, "Could not read the branches");
		} finally {
			this.#loading = false;
		}
	}
}
