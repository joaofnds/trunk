import { onDestroy } from "svelte";
import { getScheduler, type TimerOptions } from "./scheduler.js";

export interface OwnedTimer {
	arm(callback: () => void, delayMs: number): void;
	cancel(): void;
}

/**
 * Call during component initialisation: the timer reads the scheduler from
 * context and is cancelled when the component is destroyed, so a callback can
 * never fire against a component that no longer exists.
 */
export function createOwnedTimer(options?: TimerOptions): OwnedTimer {
	const scheduler = getScheduler();
	let handle: number | null = null;
	let destroyed = false;

	function cancel() {
		if (handle === null) return;

		scheduler.clearTimeout(handle);
		handle = null;
	}

	function arm(callback: () => void, delayMs: number) {
		cancel();
		if (destroyed) return;

		handle = scheduler.setTimeout(
			() => {
				handle = null;
				callback();
			},
			delayMs,
			options,
		);
	}

	onDestroy(() => {
		destroyed = true;
		cancel();
	});

	return { arm, cancel };
}
