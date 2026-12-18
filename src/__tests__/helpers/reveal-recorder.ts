/** Records the elements code brings into view, in order, since jsdom lays
 *  nothing out and has no `scrollIntoView` of its own. */
const native = Element.prototype.scrollIntoView;
const revealed: Element[] = [];

export function recordReveals(): readonly Element[] {
	revealed.length = 0;
	Element.prototype.scrollIntoView = function (this: Element) {
		revealed.push(this);
	};
	return revealed;
}

export function restoreReveals(): void {
	Element.prototype.scrollIntoView = native;
}
