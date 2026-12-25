export function followDrag(
	press: MouseEvent,
	onmove: (event: MouseEvent) => void,
	onrelease: () => void = () => {},
): void {
	press.preventDefault();
	const drag = new AbortController();
	window.addEventListener("mousemove", onmove, { signal: drag.signal });
	window.addEventListener(
		"mouseup",
		() => {
			drag.abort();
			onrelease();
		},
		{ signal: drag.signal },
	);
}
