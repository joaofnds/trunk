import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";

/** Whether an element sits outside every inert region. jsdom keeps `inert`
 *  set from script as a property and never reflects it to the attribute, so an
 *  `[inert]` selector reads straight through a region the app made inert. */
export function outsideInert(element: Element): boolean {
	for (let node: Element | null = element; node; node = node.parentElement) {
		if (
			node instanceof HTMLElement &&
			(node.inert || node.hasAttribute("inert"))
		) {
			return false;
		}
	}
	return true;
}

export interface CommentBadge {
	readonly count: number;
	readonly tone: string;
}

/** The semantic tone a pill is drawn in, or null when it has none. */
export function toneOf(pill: Element): string | null {
	return (
		Array.from(pill.classList)
			.find((name) => name.startsWith("tone-"))
			?.slice("tone-".length) ?? null
	);
}

/** The count and semantic tone of a review badge inside one rendered owner. A
 *  badge split by state reads as its total in its most urgent tone, the first
 *  pill. */
export function commentBadgeIn(owner: HTMLElement | null): CommentBadge | null {
	const pills = Array.from(
		owner
			?.querySelector(".comment-badge")
			?.querySelectorAll<HTMLElement>(".comment-badge-pill") ?? [],
	);
	if (pills.length === 0) return null;

	const tone = toneOf(pills[0]);
	const count = pills.reduce(
		(sum, pill) => sum + Number(pill.textContent?.trim()),
		0,
	);
	return tone && Number.isFinite(count) ? { count, tone } : null;
}

/** Find the row for an exact repository path in either file-list layout. */
export function fileRowAt(selector: string, path: string): HTMLElement | null {
	return document.querySelector<HTMLElement>(
		`${selector}[data-path="${CSS.escape(path)}"]`,
	);
}

/** The first element matching `selector` whose text satisfies `matches`, or null
 *  while the interface is not showing one. Every driver locates its target by
 *  what the user reads on it. */
export function firstMatching(
	selector: string,
	matches: (text: string) => boolean,
): HTMLElement | null {
	const candidates = document.querySelectorAll<HTMLElement>(selector);
	for (const candidate of candidates) {
		if (matches(candidate.textContent?.trim() ?? "")) return candidate;
	}
	return null;
}

/** The button reading exactly `label`, or null while it is absent or
 *  disabled — jsdom dispatches no click on a disabled button. */
export function enabledButton(label: string): HTMLButtonElement | null {
	const button = firstMatching("button", (text) => text === label);
	if (!(button instanceof HTMLButtonElement)) return null;

	return button.disabled ? null : button;
}

/** Waits out a button's enabled gate and clicks it. */
export async function pressButton(label: string): Promise<void> {
	const button = await waitFor(`an enabled ${label} button`, () =>
		enabledButton(label),
	);

	button.click();
}

/** The icon button named `label` in `owner`, once it is enabled. */
export function iconButton(
	label: string,
	owner: ParentNode,
): Promise<HTMLButtonElement> {
	return waitFor(`an enabled ${label} button`, () =>
		owner.querySelector<HTMLButtonElement>(
			`button[aria-label="${label}"]:enabled`,
		),
	);
}

export async function pressIconButton(
	label: string,
	owner: ParentNode,
): Promise<void> {
	const button = await iconButton(label, owner);
	button.click();
}

/**
 * Right-clicks `target` and returns once the menu it opens is showing. The
 * native menu never enters the DOM, so the Fake is the only thing that can say
 * the menu arrived; a gesture that dispatched and returned would race the
 * component's async menu build.
 */
export async function openContextMenu(
	target: Element,
	menu: FakeMenu,
	on: string,
): Promise<void> {
	target.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));

	await waitFor(`the context menu on ${on}`, () =>
		menu.items().length > 0 ? true : null,
	);
}

export function visible(element: HTMLElement): boolean {
	for (
		let node: HTMLElement | null = element;
		node;
		node = node.parentElement
	) {
		const style = getComputedStyle(node);
		if (
			node.hidden ||
			node.inert ||
			style.display === "none" ||
			style.visibility === "hidden"
		) {
			return false;
		}
	}
	return true;
}

export function visibleElement<T extends HTMLElement>(
	selector: string,
): T | null {
	return (
		Array.from(document.querySelectorAll<T>(selector)).find(visible) ?? null
	);
}

/** The first control on screen that matches `selector`, or null while it is
 *  absent or disabled. */
export function enabledControl(selector: string): HTMLButtonElement | null {
	const control = visibleElement<HTMLButtonElement>(selector);

	return control && !control.disabled ? control : null;
}

/** The button in `container` whose name starts with `label`, or null while it is
 *  absent or disabled. */
export function enabledIn(
	container: HTMLElement | null | undefined,
	label: string,
): HTMLButtonElement | null {
	if (!container) return null;

	const action = Array.from(container.querySelectorAll("button")).find(
		(button) => accessibleName(button).startsWith(label),
	);

	return action && !action.disabled ? action : null;
}

/** What a control is called: its aria-label, or its text when it has none,
 *  so an icon-only action reads by the name a screen reader gives it. */
export function accessibleName(control: Element): string {
	return control.getAttribute("aria-label") ?? textOf(control);
}

/** What an element reads, its words joined by single spaces, empty while it is
 *  absent. */
export function textOf(element: Element | null | undefined): string {
	return (element?.textContent ?? "").replace(/\s+/g, " ").trim();
}

export function textIn(owner: HTMLElement, selector: string): string {
	return textOf(owner.querySelector(selector));
}

/** Replaces what a text field holds, the way typing in it does. */
export function typeInto(
	field: HTMLInputElement | HTMLTextAreaElement,
	text: string,
): void {
	field.value = text;
	field.dispatchEvent(new Event("input", { bubbles: true }));
}

export async function writeVisible(
	selector: string,
	text: string,
	description: string,
): Promise<void> {
	const field = await waitFor(description, () =>
		visibleElement<HTMLTextAreaElement>(selector),
	);
	typeInto(field, text);
}
