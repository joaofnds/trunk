/** The box whose live height the list follows, around the row at `index`. */
export function measuredRowOf(container: Element, index: number): HTMLElement {
	const row = container
		.querySelector(`[data-index='${index}']`)
		?.closest<HTMLElement>("[data-measured-row]");
	if (!row) throw new Error(`the list measures no row at ${index}`);

	return row;
}
