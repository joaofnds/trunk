/** A mouse release is left out, since it ends a drag begun before. */
const INPUT_EVENTS = [
	"keydown",
	"beforeinput",
	"input",
	"click",
	"pointerdown",
];

/** Refuses the shortcuts the window itself listens for too, which `inert` lets
 *  through. */
export function refuseInputWhile(frozen: () => boolean): () => void {
	const listening = new AbortController();
	const refuse = (event: Event) => {
		if (!frozen() || inUpdatePanel(event.target)) return;

		event.preventDefault();
		event.stopImmediatePropagation();
	};
	for (const name of INPUT_EVENTS) {
		window.addEventListener(name, refuse, {
			capture: true,
			signal: listening.signal,
		});
	}

	return () => listening.abort();
}

function inUpdatePanel(target: EventTarget | null): boolean {
	return (
		target instanceof Element && target.closest("[data-update-panel]") !== null
	);
}
