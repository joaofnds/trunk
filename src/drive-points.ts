/**
 * Where on the page the drive route's pointer (src/drive.ts) goes: a point that
 * meets the control a user would aim at and nothing drawn over it, or the ends
 * of a stretch of text.
 */

import {
	described,
	findByRole,
	isEnabled,
	NotYet,
	nameOf,
	roleOf,
	type Scope,
	type Target,
} from "./drive-gestures.js";
import { rangeOf, type TextSpan } from "./drive-text.js";

/** CSS pixels from the page's top left. */
export interface Point {
	readonly x: number;
	readonly y: number;
}

/** The controls a press on them reaches in place of the one around them. */
const OPERABLE = new Set([
	"button",
	"checkbox",
	"combobox",
	"link",
	"radio",
	"searchbox",
	"slider",
	"switch",
	"tab",
	"textbox",
]);

/** A point on the target that a pointer meets. */
export function pointOver(target: Target): Point {
	if (target.role === "text") return pointOnText(target);

	const element = shown(target);
	const point = pointOn(element) ?? scrolledTo(element);
	if (!point) {
		throw new NotYet(`${described(target)} is ${whatIsAt(element)}`);
	}
	return point;
}

/** A point on the target that a pointer meets, once a user could operate it. */
export function pointToPress(target: Target): Point {
	if (target.role !== "text" && !isEnabled(shown(target))) {
		throw new NotYet(`${described(target)} is disabled`);
	}

	return pointOver(target);
}

/** A point to drag the target from. A link or an image is refused, because the
 *  webview hands a drag of one to macOS, which shows it under the user's own
 *  pointer. */
export function pointToDrag(target: Target): Point {
	const point = pointToPress(target);

	const hit = document.elementFromPoint(point.x, point.y);
	if (hit?.closest('a[href], img, [draggable="true"]')) {
		throw new Error(
			`${described(target)} is a link or an image, whose drag macOS would show on the user's screen`,
		);
	}
	return point;
}

/** Both ends of a selection from the start of the text `from` to the end of the
 *  first text `to` at or after it. */
export function selectionEnds(
	span: TextSpan,
	scope: Scope,
): { from: Point; to: Point } {
	const range = rangeOf(span, scope);
	range.startContainer.parentElement?.scrollIntoView(NEAREST);

	const boxes = boxesOf(range);
	const first = boxes[0];
	const last = boxes[boxes.length - 1];
	return {
		from: over(range.startContainer, {
			x: first.left + INSIDE,
			y: first.top + first.height / 2,
		}),
		to: over(range.endContainer, {
			x: last.right - INSIDE,
			y: last.top + last.height / 2,
		}),
	};
}

/** The field of the target, once a user could type in it. */
export function fieldOf(
	target: Target,
): HTMLInputElement | HTMLTextAreaElement {
	const field = shown(target);
	if (
		!(field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)
	) {
		throw new Error(`${described(target)} takes no typed text`);
	}
	if (!isEnabled(field) || field.readOnly) {
		throw new NotYet(`${described(target)} takes no typing`);
	}

	return field;
}

/** Far enough inside a box for the caret to land on its near side. */
const INSIDE = 1;
const NEAREST = { block: "nearest", inline: "nearest" } as const;

function shown(target: Target): HTMLElement {
	const element = findByRole(target);
	if (!element) throw new NotYet(`${described(target)} does not show`);

	return element;
}

function pointOnText(target: Target): Point {
	const range = rangeOf({ from: target.name, to: target.name }, target);
	range.startContainer.parentElement?.scrollIntoView(NEAREST);

	const boxes = boxesOf(range);
	return over(range.startContainer, middleOf(boxes[0]));
}

function scrolledTo(element: HTMLElement): Point | null {
	element.scrollIntoView(NEAREST);
	return pointOn(element);
}

function pointOn(element: HTMLElement): Point | null {
	const labels =
		element instanceof HTMLInputElement ? Array.from(element.labels ?? []) : [];

	for (const face of [element, ...labels]) {
		const met = spreadOver(face.getBoundingClientRect()).find((point) =>
			meets(point, element, labels),
		);
		if (met) return met;
	}
	return null;
}

/** Where across a box to look for a part of it a pointer meets, its middle
 *  first. */
const ACROSS = [0.5, 0.25, 0.75, 0.05, 0.95];
const DOWN = [0.5, 0.25, 0.75];

function spreadOver(box: DOMRect): Point[] {
	const left = Math.max(box.left, 0);
	const top = Math.max(box.top, 0);
	const width = Math.min(box.right, innerWidth) - left;
	const height = Math.min(box.bottom, innerHeight) - top;
	if (width <= 0 || height <= 0) return [];

	return DOWN.flatMap((down) =>
		ACROSS.map((across) => ({
			x: left + width * across,
			y: top + height * down,
		})),
	);
}

/** Whether a press at `point` reaches `element`, through itself or a label of
 *  its own, rather than something over it or a control inside it. */
function meets(
	point: Point,
	element: HTMLElement,
	labels: readonly HTMLElement[],
): boolean {
	let node = document.elementFromPoint(point.x, point.y);
	while (node && node !== element) {
		if (labels.some((label) => label === node)) return true;
		if (OPERABLE.has(roleOf(node) ?? "")) return false;
		node = node.parentElement;
	}
	return node === element;
}

/** `point`, which is on text of `node`, once nothing covers it. */
function over(node: Node, point: Point): Point {
	const holder = node.parentElement;
	const hit = document.elementFromPoint(point.x, point.y);
	if (!(holder && hit && (holder.contains(hit) || hit.contains(holder)))) {
		throw new NotYet(
			`the text "${node.textContent?.trim()}" is ${whatHides(hit)}`,
		);
	}

	return point;
}

function middleOf(box: DOMRect): Point {
	return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

function whatIsAt(element: HTMLElement): string {
	const { x, y } = middleOf(element.getBoundingClientRect());
	return whatHides(document.elementFromPoint(x, y));
}

function whatHides(hit: Element | null): string {
	if (!hit) return "outside the window";

	const role = roleOf(hit);
	if (role) return `under the ${role} "${nameOf(hit)}"`;

	const styled = hit.getAttribute("class") ?? "";
	return `under <${hit.tagName.toLowerCase()} class="${styled}">`;
}

/** The boxes a stretch of text is drawn in, one a line. */
function boxesOf(range: Range): DOMRect[] {
	const boxes = Array.from(range.getClientRects()).filter(
		(box) => box.width > 0,
	);
	if (boxes.length === 0) {
		throw new NotYet(`the text "${range}" is not drawn`);
	}

	return boxes;
}
