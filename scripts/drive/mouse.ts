/**
 * The mouse events that make up a gesture, as the instance
 * (src-tauri/src/drive/native/mouse.rs) takes them.
 */

import type { Point } from "../../src/drive-points.js";

/** The modifier keys held through a gesture. */
export interface Held {
	readonly meta?: boolean;
	readonly shift?: boolean;
	readonly ctrl?: boolean;
	readonly alt?: boolean;
}

export type Button = "left" | "middle";

export type MouseStep = Point & { readonly held?: Held | undefined } & (
		| { readonly act: "move" }
		| {
				readonly act: "down" | "up";
				readonly button: Button;
				readonly clicks: number;
		  }
		| { readonly act: "drag"; readonly button: Button }
	);

export interface Click {
	readonly held?: Held | undefined;
	/** 2 for a double click, 3 for a triple one. */
	readonly times?: number | undefined;
	readonly button?: Button | undefined;
}

/** A click where the pointer first moves to, as a hand makes it. */
export function clicking(
	at: Point,
	{ held, times = 1, button = "left" }: Click = {},
): MouseStep[] {
	const steps: MouseStep[] = [{ act: "move", ...at, held }];
	for (let clicks = 1; clicks <= times; clicks++) {
		steps.push(
			{ act: "down", button, clicks, ...at, held },
			{ act: "up", button, clicks, ...at, held },
		);
	}
	return steps;
}

/** How many moves a drag is made of. The app starts one only once the pointer
 *  has gone some way, and follows it from there. */
const MOVES = 5;

/** A drag with the left button. */
export function dragging(from: Point, to: Point, held?: Held): MouseStep[] {
	const button = "left";
	const moves = Array.from({ length: MOVES }, (_, move): MouseStep => {
		const share = (move + 1) / MOVES;
		return {
			act: "drag",
			button,
			x: from.x + (to.x - from.x) * share,
			y: from.y + (to.y - from.y) * share,
			held,
		};
	});

	return [
		{ act: "move", ...from, held },
		{ act: "down", button, clicks: 1, ...from, held },
		...moves,
		{ act: "up", button, clicks: 1, ...to, held },
	];
}
