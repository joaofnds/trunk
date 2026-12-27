import { untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import {
	divideHeight,
	type MeasuredSection,
	type PointedSection,
} from "./section-heights.js";
import type { StagingSection } from "./working-tree-file.js";

export interface SectionExtent extends MeasuredSection {
	readonly section: StagingSection;
	readonly top: number;
}

/** Construct during component initialisation. */
export class SectionHeights {
	#heights = $state.raw<ReadonlyMap<StagingSection, number>>(new Map());
	#pointer: number | null = null;

	constructor(private readonly measured: () => readonly SectionExtent[]) {
		$effect(() => this.#divide());
	}

	/** A share of the room, since the sections around it can take some first. */
	of(section: StagingSection): number {
		return this.#heights.get(section) ?? 1;
	}

	readonly hold: Attachment<HTMLElement> = (room) => {
		const follow = (event: PointerEvent) => {
			this.#pointer = event.clientY;
		};
		const forget = () => {
			this.#pointer = null;
			this.#divide();
		};
		const observer = new ResizeObserver(() => this.#divide());
		observer.observe(room);
		room.addEventListener("pointermove", follow);
		room.addEventListener("pointerleave", forget);

		return () => {
			observer.disconnect();
			room.removeEventListener("pointermove", follow);
			room.removeEventListener("pointerleave", forget);
		};
	};

	#divide(): void {
		const extents = this.measured();
		const heights = divideHeight(extents, pointedAt(extents, this.#pointer));

		untrack(() => {
			this.#heights = new Map(
				extents.map(({ section }, index) => [section, heights[index] ?? 1]),
			);
		});
	}
}

function pointedAt(
	extents: readonly SectionExtent[],
	pointer: number | null,
): PointedSection | null {
	if (pointer === null) return null;

	const index = extents.findIndex(({ top, height }) => pointer < top + height);
	const section = extents[index];
	if (section === undefined) return null;

	return { index, depth: Math.max(0, pointer - section.top) };
}
