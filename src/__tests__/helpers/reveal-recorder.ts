const native = Element.prototype.scrollIntoView;
const revealed: Element[] = [];

/** Records the elements code brings into view, in order, since jsdom lays
 *  nothing out and has no `scrollIntoView` of its own. */
export function recordReveals(
	onreveal: () => void = () => {},
): readonly Element[] {
	revealed.length = 0;
	Element.prototype.scrollIntoView = function (this: Element) {
		revealed.push(this);
		onreveal();
	};
	return revealed;
}

export function restoreReveals(): void {
	Element.prototype.scrollIntoView = native;
}
