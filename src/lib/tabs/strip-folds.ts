import { onDestroy, tick } from "svelte";
import type { TransitionConfig } from "svelte/transition";
import { motionDuration } from "../motion-duration.js";
import type { Scheduler } from "../scheduler.js";

const UNFOLD_MS = 190;
const FOLD_MS = 175;

interface StripFoldsView {
	readonly onresize: () => void;
	readonly onsettled: () => void;
}

export class StripFolds {
	readonly #tabs = new Set<Element>();
	readonly #observer: ResizeObserver;
	#request: { readonly duration: number } | null = null;
	#frame: number | null = null;

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: StripFoldsView,
	) {
		this.#observer = new ResizeObserver(() => this.view.onresize());
		onDestroy(() => {
			this.#observer.disconnect();
			if (this.#frame !== null) this.scheduler.cancelFrame(this.#frame);
		});
	}

	get moving(): boolean {
		return this.#tabs.size > 0;
	}

	/** How long a tab takes to answer the fold asked for, null when none was. */
	get requested(): number | null {
		return this.#request?.duration ?? null;
	}

	async run(folded: boolean, fold: () => void) {
		const request = { duration: motionDuration(folded ? UNFOLD_MS : FOLD_MS) };
		this.#request = request;
		fold();
		await tick();
		if (this.#request !== request) return;

		this.#request = null;
		if (!this.moving) this.view.onsettled();
	}

	resize(tab: Element, duration: number): TransitionConfig {
		this.#tabs.add(tab);
		this.#observer.observe(tab);

		return {
			duration,
			css: (t) =>
				`overflow:hidden;--tab-fold-width-progress:${easeInOut(t)};--tab-fold-text-overflow:clip`,
		};
	}

	finish(tab: Element) {
		if (!this.#tabs.delete(tab)) return;

		this.#observer.unobserve(tab);
		if (this.#frame !== null) return;

		this.#frame = this.scheduler.requestFrame(() => {
			this.#frame = null;
			if (!this.moving) this.view.onsettled();
		});
	}

	pause(): () => void {
		const paused = Array.from(this.#tabs)
			.flatMap((tab) => tab.getAnimations())
			.filter(({ playState }) => playState === "running");
		for (const animation of paused) animation.pause();

		return () => {
			for (const animation of paused) {
				if (animation.playState === "paused") animation.play();
			}
		};
	}

	finishDeparting() {
		for (const tab of this.#tabs) {
			if (!tab.hasAttribute("inert")) continue;

			for (const animation of tab.getAnimations()) animation.finish();
		}
	}
}

function easeInOut(t: number): number {
	return t * t * (3 - 2 * t);
}
