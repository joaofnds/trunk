/** Follows the pointer from a press until its button is let go, wherever in the
 *  window it goes. */
export function followDrag(
	press: MouseEvent,
	onmove: (event: MouseEvent) => void,
	onrelease: () => void = () => {},
): void {
	press.preventDefault();
	const drag = new AbortController();
	const { signal } = drag;
	window.addEventListener("mousemove", onmove, { signal });
	window.addEventListener(
		"mouseup",
		() => {
			drag.abort();
			onrelease();
		},
		{ signal },
	);
}
