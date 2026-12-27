/** The control says `aria-disabled` in place of the element's own `disabled`,
 *  which takes the focus and the pointer away. */
export function refusePress(event: Event): void {
	event.preventDefault();
}
