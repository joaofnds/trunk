import { onMount, untrack } from "svelte";
import { measureRowMetrics, type RowMetrics } from "../row-metrics.js";

export class MeasuredPane {
	element = $state<HTMLDivElement | null>(null);
	probe = $state<HTMLDivElement | null>(null);
	#metrics = $state.raw<RowMetrics | null>(null);
	#widthPx = $state(0);

	constructor(private readonly resize: (update: () => void) => void) {
		$effect(() => this.#followFont());
		onMount(() => this.#followWidth());
	}

	get metrics(): RowMetrics | null {
		return this.#metrics;
	}

	get widthPx(): number {
		return this.#widthPx;
	}

	#followFont(): void {
		if (!this.probe) return;

		const measured = measureRowMetrics(this.probe);
		untrack(() =>
			this.resize(() => {
				this.#metrics = measured;
			}),
		);
	}

	#followWidth(): (() => void) | undefined {
		const element = this.element;
		if (!element) return undefined;

		this.#widthPx = element.clientWidth;

		const observer = new ResizeObserver(() => {
			const width = element.clientWidth;
			if (width === this.#widthPx) return;

			this.resize(() => {
				this.#widthPx = width;
			});
		});
		observer.observe(element);

		return () => observer.disconnect();
	}
}
