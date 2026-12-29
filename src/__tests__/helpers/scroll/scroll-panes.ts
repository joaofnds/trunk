export function makeScroller({
	scrollHeight = 1000,
	clientHeight = 200,
	right = 210,
} = {}) {
	const element = document.createElement("div");
	element.style.overflowY = "auto";
	Object.defineProperty(element, "scrollHeight", { value: scrollHeight });
	Object.defineProperty(element, "clientHeight", { value: clientHeight });
	Object.defineProperty(element, "scrollTop", { value: 0, writable: true });
	element.getBoundingClientRect = () =>
		({ top: 10, right, height: clientHeight }) as DOMRect;
	document.body.append(element);

	return element;
}

export function makePane({
	scrollWidth = 1000,
	clientWidth = 200,
	scrollHeight = 0,
	clientHeight = 0,
	bottom = 300,
	overflowX = "auto",
} = {}) {
	const element = document.createElement("div");
	element.style.overflowX = overflowX;
	Object.defineProperty(element, "scrollWidth", { value: scrollWidth });
	Object.defineProperty(element, "clientWidth", { value: clientWidth });
	Object.defineProperty(element, "scrollHeight", { value: scrollHeight });
	Object.defineProperty(element, "clientHeight", { value: clientHeight });
	element.getBoundingClientRect = () =>
		({
			top: bottom - clientHeight,
			right: 10 + clientWidth,
			bottom,
			left: 10,
			width: clientWidth,
			height: clientHeight,
		}) as DOMRect;
	document.body.append(element);

	return element;
}

export function scrollSidewaysTo(element: HTMLElement, scrollLeft: number) {
	element.scrollLeft = scrollLeft;
	element.dispatchEvent(new Event("scroll"));
}

export function putInHiddenTab(element: HTMLElement) {
	const tab = document.createElement("div");
	tab.style.visibility = "hidden";
	document.body.append(tab);
	tab.append(element);
}

export function makeTwoWayPane() {
	return makePane({ scrollHeight: 1000, clientHeight: 200 });
}
