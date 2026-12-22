import { onDestroy, onMount, untrack } from "svelte";
import { AutofetchScheduler } from "./autofetch.js";
import type { AutofetchReport } from "./autofetch-status.js";
import { safeInvoke } from "./invoke.js";
import { perfEnabled, record } from "./perf.js";
import type { Scheduler } from "./scheduler.js";
import { getFetchIntervalMs, subscribeFetchInterval } from "./store.js";
import type { WindowTabs } from "./window-tabs.svelte.js";

interface TabAutofetchView {
	readonly scheduler: Scheduler;
	readonly tabs: WindowTabs;
	/** Whether the window has the keyboard and takes input, since nothing is
	 *  fetched behind the user's back. */
	attended(): boolean;
	/** Whether a restart is under way, which no new fetch may hold up. */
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

		onMount(() => {
			let chosen = false;
			const unsubscribe = subscribeFetchInterval((ms) => {
				chosen = true;
				this.#schedule.setInterval(ms);
			});
			void getFetchIntervalMs().then((ms) => {
				if (!chosen) this.#schedule.setInterval(ms);
			});

			return unsubscribe;
		});
		$effect(() => {
			const { tabs } = view;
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

	/** Counts a fetch the user made as the repository's latest. */
	checked(path: string): void {
		this.#schedule.checked(path);
	}

	async #fetch(path: string, intervalMs: number): Promise<void> {
		const tab = this.view.tabs.showing(path);
		if (!tab || this.view.restarting()) return;

		const { remoteState } = this.view.tabs.states.of(tab.id);
		const report = await fetchInBackground(path, intervalMs).catch(
			(): AutofetchReport => ({
				outcome: "failed",
				remotes: remoteState.autofetch?.remotes ?? [],
				graph_error: null,
				graph_rebuilds: 0,
				job_error: "Automatic fetch could not start; try Fetch.",
			}),
		);
		if (perfEnabled())
			record("autofetch:outcome", 0, {
				outcome: report.outcome,
				graph_rebuilds: report.graph_rebuilds,
				remotes: report.remotes.length,
			});

		remoteState.autofetch = report;
	}
}

function fetchInBackground(
	path: string,
	intervalMs: number,
): Promise<AutofetchReport> {
	return safeInvoke("git_fetch_background", { path, intervalMs });
}
