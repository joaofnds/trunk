import { flushSync } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { buildOffsets } from "../virtual-window.js";

/** A row's height in pixels, or the stable key of a row the page measures. */
export type RowHeight = number | string;

type ListSection =
	| {
			readonly kind: "run";
			readonly key: string;
			readonly start: number;
			readonly end: number;
	  }
	| { readonly kind: "measured"; readonly key: string; readonly index: number };

interface HeightsView {
	heights(): readonly RowHeight[];
	keepPlace(publish: () => void): void;
}

export class DiffListHeights {
	readonly #measured = new SvelteMap<string, number>();
	readonly #rows = new Set<HTMLElement>();
	#observer: ResizeObserver | null = null;
	readonly sections = $derived.by(() => sectionsOf(this.view.heights()));
	readonly #indexes = $derived(
		new Map(
			this.sections.flatMap((section) =>
				section.kind === "measured"
					? [[section.key, section.index] as const]
					: [],
			),
		),
	);
	readonly ready = $derived(
		this.sections.every(
			(section) => section.kind === "run" || this.#measured.has(section.key),
		),
	);
	readonly offsets = $derived.by(() =>
		buildOffsets(
			this.view
				.heights()
				.map((height) =>
					typeof height === "number"
						? height
						: (this.#measured.get(height) ?? 0),
				),
		),
	);

	constructor(private readonly view: HeightsView) {}

	get measuring(): boolean {
		return this.#rows.size > 0;
	}

	keyAt(index: number): string | null {
		const height = this.view.heights()[index];
		return typeof height === "string" ? height : null;
	}

	indexOf(row: HTMLElement): number | undefined {
		return this.#indexes.get(keyOf(row));
	}

	readonly measure = (row: HTMLElement) => {
		this.#observer ??= new ResizeObserver((entries) => this.#resized(entries));
		const observer = this.#observer;
		const key = keyOf(row);
		this.#rows.add(row);

		const height = row.getBoundingClientRect().height;
		if (height > 0) this.#measured.set(key, height);
		observer.observe(row, { box: "border-box" });

		return () => {
			observer.unobserve(row);
			this.#rows.delete(row);
			this.#measured.delete(key);
		};
	};

	/** Whether the rows stand where `offsets` puts them. A row that changed height
	 *  has moved the ones below it before the observer reports it. */
	get settled(): boolean {
		return this.#drawn().every(([row, height]) => {
			const known = this.#measured.get(keyOf(row)) ?? 0;
			// Zoomed, the observer and the page round a row's height apart.
			return height === 0 || Math.abs(height - known) < 1;
		});
	}

	/** Reads the measured rows at once. The observer reports before paint, and a
	 *  jump can be asked for before that, after a control or a refetch has
	 *  already changed a row. */
	sync(): void {
		const changes = this.#changes(this.#drawn());
		if (changes.length > 0) flushSync(() => this.#publish(changes));
	}

	#drawn(): (readonly [HTMLElement, number])[] {
		return Array.from(this.#rows).map((row) => [
			row,
			row.getBoundingClientRect().height,
		]);
	}

	#resized(entries: readonly ResizeObserverEntry[]): void {
		const changes = this.#changes(
			entries.flatMap(({ target, borderBoxSize }) => {
				const box = borderBoxSize[0];
				return box && target instanceof HTMLElement && this.#rows.has(target)
					? [[target, box.blockSize] as const]
					: [];
			}),
		);
		if (changes.length > 0) this.view.keepPlace(() => this.#publish(changes));
	}

	/** The heights that differ from the ones known. A row that is not laid out
	 *  measures nothing. */
	#changes(
		read: readonly (readonly [HTMLElement, number])[],
	): [string, number][] {
		return read
			.map(([row, height]): [string, number] => [keyOf(row), height])
			.filter(
				([key, height]) => height > 0 && height !== this.#measured.get(key),
			);
	}

	#publish(changes: readonly [string, number][]): void {
		for (const [key, height] of changes) this.#measured.set(key, height);
	}
}

function keyOf(row: HTMLElement): string {
	return row.dataset.measuredRow ?? "";
}

function sectionsOf(heights: readonly RowHeight[]): ListSection[] {
	const sections: ListSection[] = [];
	let start = 0;
	let previous = "";
	for (const [index, height] of heights.entries()) {
		if (typeof height === "number") continue;

		if (start < index) {
			sections.push({ kind: "run", key: `run:${previous}`, start, end: index });
		}
		sections.push({ kind: "measured", key: height, index });
		start = index + 1;
		previous = height;
	}
	if (sections.length > 0 && start < heights.length) {
		sections.push({
			kind: "run",
			key: `run:${previous}`,
			start,
			end: heights.length,
		});
	}

	return sections;
}
