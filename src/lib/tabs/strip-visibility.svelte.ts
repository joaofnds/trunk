import type { StripElements } from "./strip-elements.js";
import type { Slot } from "./strip-slots.js";

/** How much of each slot the strip shows, from 0 to 1. */
export class StripVisibility {
	#shown: Readonly<Record<string, number>> = $state.raw({});

	constructor(elements: StripElements, slots: () => readonly Slot[]) {
		$effect(() => this.#observe(elements, slots()));
	}

	/** Whether any part of the slot is out of view. One the browser has not
	 *  measured yet is. */
	isCut(key: string): boolean {
		return this.#shown[key] !== 1;
	}

	/** Whether the slot shows, but not whole. */
	showsInPart(key: string): boolean {
		return (this.#shown[key] ?? 1) !== 1;
	}

	#observe(elements: StripElements, slots: readonly Slot[]) {
		const keys = new Map<Element, string>();
		const seen: Record<string, number> = {};
		const observer = new IntersectionObserver(
			(entries) => {
				for (const { target, isIntersecting, intersectionRatio } of entries) {
					const key = keys.get(target);
					if (!key) continue;

					if (isIntersecting) seen[key] = intersectionRatio;
					else delete seen[key];
				}
				this.#shown = { ...seen };
			},
			// The margin keeps a tab whose edge rounds past the strip's by a
			// fraction of a pixel whole.
			{ root: elements.bar, rootMargin: "0px 1px", threshold: [0, 1] },
		);
		for (const { key } of slots) {
			const face = elements.face(key);
			if (!face) continue;

			keys.set(face, key);
			observer.observe(face);
		}

		return () => observer.disconnect();
	}
}
