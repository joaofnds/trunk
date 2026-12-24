import { describe, expect, it } from "vitest";
import { clicking, dragging } from "./mouse.js";

const AT = { x: 10, y: 20 };

describe("clicking", () => {
	it("moves the pointer there, then presses and lets go", () => {
		expect(clicking(AT)).toEqual([
			{ act: "move", x: 10, y: 20 },
			{ act: "down", button: "left", clicks: 1, x: 10, y: 20 },
			{ act: "up", button: "left", clicks: 1, x: 10, y: 20 },
		]);
	});

	it("counts the presses of a double click", () => {
		const [, ...presses] = clicking(AT, { times: 2 });

		expect(presses).toMatchObject([
			{ act: "down", clicks: 1 },
			{ act: "up", clicks: 1 },
			{ act: "down", clicks: 2 },
			{ act: "up", clicks: 2 },
		]);
	});

	it("holds the modifiers from the first move to the last", () => {
		const held = { shift: true };

		const steps = clicking(AT, { held });

		expect(steps.map((step) => step.held)).toEqual([held, held, held]);
	});
});

describe("dragging", () => {
	it("presses at one end, moves by steps, and lets go at the other", () => {
		const steps = dragging(AT, { x: 60, y: 20 });

		expect(steps.map(({ act, x }) => [act, x])).toEqual([
			["move", 10],
			["down", 10],
			["drag", 20],
			["drag", 30],
			["drag", 40],
			["drag", 50],
			["drag", 60],
			["up", 60],
		]);
	});
});
