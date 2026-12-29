import { isShown, nameOf, roleOf } from "./drive-names.js";
import type { WaitLimit } from "./drive-wait-limit.js";

export class AmbiguousControl extends Error {}

export class NotYet extends Error {}

export interface Scope {
	readonly within?: string | undefined;
	readonly starting?: boolean | undefined;
}

/** With the role `text`, the name is a stretch of text the page shows once. */
export interface Target extends Scope {
	readonly role: string;
	readonly name: string;
}

export function described({ role, name, within, starting }: Target): string {
	const how = starting ? "whose name starts" : "named";
	const where = within ? ` within the ${within}` : "";

	return `the ${role} ${how} "${name}"${where}`;
}

function shownWithRole(role: string, root: Element = document.body): Element[] {
	return Array.from(root.querySelectorAll("*")).filter(
		(element) => roleOf(element) === role && isShown(element),
	);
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
