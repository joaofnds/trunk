export function makeScroller({
	scrollHeight = 1000,
	clientHeight = 200,
	right = 210,
} = {}) {
	const el = document.createElement("div");
	el.style.overflowY = "auto";
	Object.defineProperty(el, "scrollHeight", { value: scrollHeight });
	Object.defineProperty(el, "clientHeight", { value: clientHeight });
	Object.defineProperty(el, "scrollTop", { value: 0, writable: true });
	el.getBoundingClientRect = () =>
		({ top: 10, right, height: clientHeight }) as DOMRect;
	document.body.append(el);

	return el;
}

export function makePane({
	scrollWidth = 1000,
	clientWidth = 200,
	scrollHeight = 0,
	clientHeight = 0,
	bottom = 300,
	overflowX = "auto",
} = {}) {
	const el = document.createElement("div");
	el.style.overflowX = overflowX;
	Object.defineProperty(el, "scrollWidth", { value: scrollWidth });
	Object.defineProperty(el, "clientWidth", { value: clientWidth });
	Object.defineProperty(el, "scrollHeight", { value: scrollHeight });
	Object.defineProperty(el, "clientHeight", { value: clientHeight });
	el.getBoundingClientRect = () =>
		({
			top: bottom - clientHeight,
			right: 10 + clientWidth,
			bottom,
			left: 10,
			width: clientWidth,
			height: clientHeight,
		}) as DOMRect;
	document.body.append(el);

	return el;
}

export function scrollSidewaysTo(el: HTMLElement, scrollLeft: number) {
	el.scrollLeft = scrollLeft;
	el.dispatchEvent(new Event("scroll"));
}

export function putInHiddenTab(el: HTMLElement) {
	const tab = document.createElement("div");
	tab.style.visibility = "hidden";
	document.body.append(tab);
	tab.append(el);
}

export function makeTwoWayPane() {
	return makePane({ scrollHeight: 1000, clientHeight: 200 });
}
