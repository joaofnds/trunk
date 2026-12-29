import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";

export class ObservedScheduler extends FakeScheduler {
	private readonly timerObservers: Array<() => void> = [];

	whenArmed(): Promise<void> {
		return new Promise((resolve) => this.timerObservers.push(resolve));
	}

	override setTimeout(callback: () => void, delayMs: number): number {
		const handle = super.setTimeout(callback, delayMs);
		for (const observer of this.timerObservers.splice(0)) observer();

		return handle;
	}
}
