import type { ObservedScheduler } from "./observed-scheduler.js";

export class HeldFetches {
	readonly started: string[] = [];
	private readonly completions: Array<() => void> = [];

	fetch = (path: string): Promise<void> => {
		this.started.push(path);
		return new Promise<void>((resolve) => this.completions.push(resolve));
	};

	async finish(clock: ObservedScheduler): Promise<void> {
		const complete = this.completions.shift();
		if (!complete) throw new Error("no fetch is awaiting completion");

		const armed = clock.whenArmed();
		complete();
		await armed;
	}
}
