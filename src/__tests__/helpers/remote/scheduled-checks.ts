import { onTestFinished } from "vitest";
import { AutofetchScheduler } from "../../../lib/remote/autofetch.js";
import { HeldFetches } from "./held-fetches.js";
import { ObservedScheduler } from "./observed-scheduler.js";

export const MINUTE_MS = 60_000;

type OpenRepositories = Parameters<AutofetchScheduler["update"]>[0];

export class ScheduledChecks {
	readonly clock = new ObservedScheduler();
	readonly fetches = new HeldFetches();
	readonly scheduler = new AutofetchScheduler(this.clock, this.fetches.fetch);

	private repositories: OpenRepositories = {
		paths: [],
		activePath: null,
		focused: true,
		manualBusy: false,
	};

	constructor(intervalMs: number) {
		this.scheduler.setInterval(intervalMs);
		onTestFinished(() => this.scheduler.dispose());
	}

	change(change: Partial<OpenRepositories>): void {
		this.repositories = { ...this.repositories, ...change };
		this.scheduler.update(this.repositories);
	}

	finish(): Promise<void> {
		return this.fetches.finish(this.clock);
	}

	startNext(count: number): ReturnType<HeldFetches["startNext"]> {
		return this.fetches.startNext(count, this.clock);
	}
}
