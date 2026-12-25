import type { WaitLimit } from "./drive-wait-limit.js";

export class AmbiguousControl extends Error {}

export class NotYet extends Error {}

const IMPLICIT_ROLES: Record<string, string> = {
	BUTTON: "button",
	TEXTAREA: "textbox",
	SELECT: "combobox",
	OPTION: "option",
	LI: "listitem",
	ASIDE: "complementary",
	NAV: "navigation",
	MAIN: "main",
	DIALOG: "dialog",
	H1: "heading",
	H2: "heading",
	H3: "heading",
	H4: "heading",
	H5: "heading",
	H6: "heading",
};

const INPUT_ROLES: Record<string, string> = {
	button: "button",
	submit: "button",
	reset: "button",
	checkbox: "checkbox",
	radio: "radio",
	text: "textbox",
	search: "searchbox",
	email: "textbox",
	url: "textbox",
	tel: "textbox",
};

export function roleOf(element: Element): string | null {
	const explicit = element.getAttribute("role")?.trim().split(/\s+/)[0];
	if (explicit) return explicit;

	if (element instanceof HTMLInputElement) {
		return INPUT_ROLES[element.type] ?? null;
	}

	if (element instanceof HTMLAnchorElement) {
		return element.hasAttribute("href") ? "link" : null;
	}

	return IMPLICIT_ROLES[element.tagName] ?? null;
}

function collapse(text: string | null | undefined): string {
	return (text ?? "").replace(/\s+/g, " ").trim();
}

function isField(
	element: Element,
): element is HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement {
	return (
		element instanceof HTMLInputElement ||
		element instanceof HTMLTextAreaElement ||
		element instanceof HTMLSelectElement
	);
}

export function nameOf(element: Element): string {
	const labelledBy = element.getAttribute("aria-labelledby");
	if (labelledBy) {
		return collapse(
			labelledBy
				.split(/\s+/)
				.map((id) => document.getElementById(id)?.textContent ?? "")
				.join(" "),
		);
	}

	const label = collapse(element.getAttribute("aria-label"));
	if (label) return label;

	if (isField(element)) {
		const labels = collapse(
			Array.from(element.labels ?? [])
				.map((l) => l.textContent)
				.join(" "),
		);
		if (labels) return labels;

		const placeholder = collapse(element.getAttribute("placeholder"));
		if (placeholder) return placeholder;
	} else {
		const text = collapse(announcedText(element));
		if (text) return text;
	}

	return collapse(element.getAttribute("title"));
}

function announcedText(node: Node): string {
	if (node instanceof Element && isHiddenItself(node)) return "";

	if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? "";

	return Array.from(node.childNodes).map(announcedText).join("");
}

function isHiddenItself(element: Element): boolean {
	return (
		element.hasAttribute("hidden") ||
		element.getAttribute("aria-hidden") === "true" ||
		getComputedStyle(element).display === "none"
	);
}

function isShown(element: Element): boolean {
	if (getComputedStyle(element).visibility === "hidden") return false;

	for (let node: Element | null = element; node; node = node.parentElement) {
		if (isHiddenItself(node)) return false;
	}
	return true;
}

function shownWithRole(role: string, root: Element = document.body): Element[] {
	return Array.from(root.querySelectorAll("*")).filter(
		(element) => roleOf(element) === role && isShown(element),
	);
}

export interface Scope {
	readonly within?: string | undefined;
	readonly starting?: boolean | undefined;
}

/** What a pointer goes to: a control by its role and name, or with the role
 *  `text`, a stretch of text the page shows once. */
export interface Target extends Scope {
	readonly role: string;
	readonly name: string;
}

export function described({ role, name, within, starting }: Target): string {
	const how = starting ? "whose name starts" : "named";
	const where = within ? ` within the ${within}` : "";
	return `the ${role} ${how} "${name}"${where}`;
}

export function landmark(within: string): Element | null {
	const landmarks = shownWithRole(within);
	if (landmarks.length > 1) {
		throw new AmbiguousControl(
			`${landmarks.length} shown ${within}s to look within`,
		);
	}

	return landmarks[0] ?? null;
}

export function findByRole({
	role,
	name,
	within,
	starting,
}: Target): HTMLElement | null {
	const root = within ? landmark(within) : document.body;
	if (!root) return null;

	const matches = shownWithRole(role, root).filter((element) =>
		starting ? nameOf(element).startsWith(name) : nameOf(element) === name,
	);

	if (matches.length > 1) {
		throw new AmbiguousControl(
			`${matches.length} shown ${role}s are named "${name}"`,
		);
	}

	const match = matches[0];
	return match instanceof HTMLElement ? match : null;
}

export function namesOf(role: string): string[] {
	return shownWithRole(role).map(nameOf);
}

export function isEnabled(element: HTMLElement): boolean {
	if (element.matches(":disabled")) return false;

	return element.closest('[aria-disabled="true"]') === null;
}

export function shownInstead(role: string): string {
	const names = namesOf(role).map((name) => `"${name}"`);
	if (names.length === 0) return `Nothing shows with the role ${role}`;

	return `Shown with the role ${role}: ${names.join(", ")}`;
}

export function waitFor<T>(
	awaited: () => string,
	read: () => T | null | undefined | false,
	{ scheduler, deadlineMs }: WaitLimit,
): Promise<T> {
	return new Promise((resolve, reject) => {
		const observer = new MutationObserver(check);
		const timer = scheduler.setTimeout(() => {
			observer.disconnect();
			reject(new Error(`waited ${deadlineMs}ms for ${awaited()}`));
		}, deadlineMs);
		function check() {
			let value: ReturnType<typeof read>;
			try {
				value = read();
			} catch (error) {
				observer.disconnect();
				scheduler.clearTimeout(timer);
				reject(error);
				return;
			}
			if (!value) return;

			observer.disconnect();
			scheduler.clearTimeout(timer);
			resolve(value);
		}

		observer.observe(document, {
			subtree: true,
			childList: true,
			characterData: true,
			attributes: true,
		});
		check();
	});
}

export function control(
	target: Target,
	limit: WaitLimit,
): Promise<HTMLElement> {
	return waitFor(
		() => `${described(target)} to show enabled. ${shownInstead(target.role)}`,
		() => {
			const found = findByRole(target);
			return found && isEnabled(found) ? found : null;
		},
		limit,
	);
}

export function click(element: HTMLElement): void {
	const pointer = { bubbles: true, cancelable: true, button: 0 };

	element.dispatchEvent(new PointerEvent("pointerdown", pointer));
	if (element.dispatchEvent(new MouseEvent("mousedown", pointer))) {
		element.focus();
	}
	element.dispatchEvent(new PointerEvent("pointerup", pointer));
	element.dispatchEvent(new MouseEvent("mouseup", pointer));
	element.dispatchEvent(new MouseEvent("click", pointer));
}

export function rightClick(element: HTMLElement): void {
	const pointer = { bubbles: true, cancelable: true, button: 2 };

	element.dispatchEvent(new PointerEvent("pointerdown", pointer));
	element.dispatchEvent(new MouseEvent("mousedown", pointer));
	element.dispatchEvent(new MouseEvent("contextmenu", pointer));
	element.dispatchEvent(new PointerEvent("pointerup", pointer));
	element.dispatchEvent(new MouseEvent("mouseup", pointer));
}

const MODIFIERS: Record<string, "metaKey" | "ctrlKey" | "altKey" | "shiftKey"> =
	{
		Meta: "metaKey",
		Cmd: "metaKey",
		Control: "ctrlKey",
		Ctrl: "ctrlKey",
		Alt: "altKey",
		Option: "altKey",
		Shift: "shiftKey",
	};

export function pressKey(combo: string): void {
	const [, held, key] = /^(?:(.*)\+)?(.+)$/.exec(combo) ?? [];
	if (!key) throw new Error("name a key to press");

	const init: KeyboardEventInit = { key, bubbles: true, cancelable: true };
	const parts = held ? held.split("+") : [];
	for (const modifier of parts) {
		const flag = MODIFIERS[modifier];
		if (!flag) throw new Error(`"${modifier}" is not a modifier`);

		init[flag] = true;
	}
	const target = document.activeElement ?? document.body;

	target.dispatchEvent(new KeyboardEvent("keydown", init));
	target.dispatchEvent(new KeyboardEvent("keyup", init));
}
