import {
	COMMENT_BADGE,
	COMMENT_PILL,
} from "../../../src/__tests__/helpers/comment-pills.js";
import { HUNK_HEADER } from "../../../src/__tests__/helpers/diff-parts.js";
import { isEnabled } from "../../../src/drive-gestures.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";

export interface CommentBadge {
	readonly count: number;
	readonly tone: string;
}

const TONE = /--color-thread-([a-z]+)/;

export function toneOf(pill: HTMLElement): string | null {
	return TONE.exec(pill.style.getPropertyValue("--thread-tone"))?.[1] ?? null;
}

/** The count and semantic tone of a review badge inside one rendered owner. A
 *  badge split by state reads as its total in its most urgent tone, the first
 *  pill. */
export function commentBadgeIn(owner: HTMLElement | null): CommentBadge | null {
	const pills = Array.from(
		owner
			?.querySelector(COMMENT_BADGE)
			?.querySelectorAll<HTMLElement>(COMMENT_PILL) ?? [],
	);
	if (pills.length === 0) return null;

	const tone = toneOf(pills[0]);
	const count = pills.reduce(
		(sum, pill) => sum + Number(pill.textContent?.trim()),
		0,
	);
	return tone && Number.isFinite(count) ? { count, tone } : null;
}

export function fileRowAt(selector: string, path: string): HTMLElement | null {
	return document.querySelector<HTMLElement>(
		`${selector}[data-path="${CSS.escape(path)}"]`,
	);
}

export function hunkToolbars(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>(HUNK_HEADER));
}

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
 *  disabled, when it takes no click. */
export function enabledButton(label: string): HTMLButtonElement | null {
	const button = firstMatching("button", (text) => text === label);
	if (!(button instanceof HTMLButtonElement)) return null;

	return isEnabled(button) ? button : null;
}

export async function pressButton(label: string): Promise<void> {
	const button = await waitFor(`an enabled ${label} button`, () =>
		enabledButton(label),
	);

	button.click();
}

export function iconButton(
	label: string,
	owner: ParentNode,
): Promise<HTMLButtonElement> {
	return waitFor(`an enabled ${label} button`, () => {
		const found = owner.querySelector<HTMLButtonElement>(
			`button[aria-label="${label}"]`,
		);

		return found && isEnabled(found) ? found : null;
	});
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

export type MenuKey = "Shift+F10" | "ContextMenu";

/** Presses a menu key on `target` and answers whether the app took it. */
export function pressMenuKey(target: HTMLElement, key: MenuKey): boolean {
	target.focus();
	const press = new KeyboardEvent("keydown", {
		key: key === "Shift+F10" ? "F10" : key,
		shiftKey: key === "Shift+F10",
		bubbles: true,
		cancelable: true,
	});
	target.dispatchEvent(press);

	return press.defaultPrevented;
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

export function enabledControl(selector: string): HTMLButtonElement | null {
	const control = visibleElement<HTMLButtonElement>(selector);

	return control && isEnabled(control) ? control : null;
}

export function enabledIn(
	container: HTMLElement | null | undefined,
	label: string,
): HTMLButtonElement | null {
	if (!container) return null;

	const action = Array.from(container.querySelectorAll("button")).find(
		(button) => accessibleName(button).startsWith(label),
	);

	return action && isEnabled(action) ? action : null;
}

export function accessibleName(control: Element): string {
	return control.getAttribute("aria-label") ?? textOf(control);
}

export function textOf(element: Element | null | undefined): string {
	return (element?.textContent ?? "").replace(/\s+/g, " ").trim();
}

export function textIn(owner: HTMLElement, selector: string): string {
	return textOf(owner.querySelector(selector));
}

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

export function found<T>(description: string, element: T | null): T {
	if (element === null) throw new Error(`${description} is not on screen`);

	return element;
}
