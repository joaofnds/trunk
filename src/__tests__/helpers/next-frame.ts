/** Resolves once the page has drawn its next frame, and with it whatever the
 *  page put off until then. */
export function nextFrame(): Promise<void> {
	return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}
