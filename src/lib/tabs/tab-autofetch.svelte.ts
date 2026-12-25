import { onDestroy, onMount, untrack } from "svelte";
import { safeInvoke } from "../invoke.js";
import { perfEnabled, record } from "../perf.js";
import { AutofetchScheduler } from "../remote/autofetch.js";
import type { AutofetchReport } from "../remote/autofetch-status.js";
import { fetchIntervalPreference } from "../remote/fetch-interval.js";
import type { Scheduler } from "../scheduler.js";
import { showToast } from "../toast.svelte.js";
import type { WindowTabs } from "./window-tabs.svelte.js";

interface TabAutofetchView {
	readonly scheduler: Scheduler;
	readonly tabs: WindowTabs;
	attended(): boolean;
	restarting(): boolean;
}

/** Fetches the repositories of the open tabs from time to time. Construct
 *  during component initialisation. */
export class TabAutofetch {
	readonly #schedule: AutofetchScheduler;

	constructor(private readonly view: TabAutofetchView) {
		this.#schedule = new AutofetchScheduler(view.scheduler, (path, interval) =>
			this.#fetch(path, interval),
		);

		onMount(() => void this.#start());
		$effect(() => {
			const tabs = view.tabs;
			const paths = tabs.all.flatMap((tab) =>
				tab.repoPath && tabs.repositories.isReady(tab) ? [tab.repoPath] : [],
			);
			const activePath = tabs.active?.repoPath ?? null;
			const manualBusy = tabs.states.remoteBusy;
			const focused = view.attended();

			untrack(() =>
				this.#schedule.update({ paths, activePath, focused, manualBusy }),
			);
		});
		onDestroy(() => this.#schedule.dispose());
	}

	checked(path: string): void {
		this.#schedule.checked(path);
	}

	/** An interval nobody could read may be 0, which asks for no automatic fetch. */
	async #start(): Promise<void> {
		try {
			const interval = await fetchIntervalPreference.read();
			this.#schedule.setInterval(interval);
		} catch {
			showToast(
				"Could not load how often to fetch. Automatic fetch is off.",
				"error",
			);
		}
	}

	async #fetch(path: string, intervalMs: number): Promise<void> {
		const tab = this.view.tabs.showing(path);
		if (!tab || this.view.restarting()) return;

		const remoteState = this.view.tabs.states.of(tab.id).remoteState;
		const report = await fetchInBackground(path, intervalMs).catch(
			(): AutofetchReport => ({
				outcome: "failed",
				remotes: remoteState.autofetch?.remotes ?? [],
				graph_error: null,
				graph_rebuilds: 0,
				job_error: "Automatic fetch could not start; try Fetch.",
			}),
		);
		if (perfEnabled()) {
			record("autofetch:outcome", 0, {
				outcome: report.outcome,
				graph_rebuilds: report.graph_rebuilds,
				remotes: report.remotes.length,
			});
		}

		remoteState.fetchedInBackground(report);
	}
}

function fetchInBackground(
	path: string,
	intervalMs: number,
): Promise<AutofetchReport> {
	return safeInvoke("git_fetch_background", { path, intervalMs });
}
