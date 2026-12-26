import type { Attachment } from "svelte/attachments";

/** Places a fixed surface under the control it opens from, inside the window,
 *  and keeps it there as the window resizes or the control scrolls. It takes no
 *  more than the height left under the control, so a surface that can be taller
 *  scrolls. `control` is asked at each move, since what draws it may redraw it. */
export function hangsFrom(
	control: () => HTMLElement | null,
): Attachment<HTMLElement> {
	return (surface) => {
		function place() {
			const from = control()?.getBoundingClientRect();
			if (from === undefined) return;

			const furthest =
				window.innerWidth - surface.getBoundingClientRect().width;
			surface.style.left = `${Math.max(0, Math.min(from.left, furthest))}px`;
			surface.style.top = `${from.bottom}px`;
			surface.style.maxHeight = `${window.innerHeight - from.bottom}px`;
		}

		place();
		const following = new AbortController();
		const signal = following.signal;
		window.addEventListener("resize", place, { signal });
		window.addEventListener("scroll", place, { capture: true, signal });

		return () => following.abort();
	};
}
