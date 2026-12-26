import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { attached } from "../../__tests__/helpers/ui/attached.js";
import { dismissible } from "./dismissible.js";

describe(dismissible, () => {
	let surface: HTMLElement;
	let inside: HTMLElement;
	let outside: HTMLElement;
	let closings: number;

	beforeEach(() => {
		document.body.innerHTML =
			"<main><div><button></button></div></main><button></button>";
		[inside, outside] = document.querySelectorAll("button");
		surface = inside.parentElement ?? document.body;
		closings = 0;
		attached(
			dismissible(() => {
				closings += 1;
			}),
			surface,
		);
	});

	it("closes on Escape, wherever the focus is", async () => {
		await fireEvent.keyDown(outside, { key: "Escape" });

		expect(closings).toBe(1);
	});

	it("keeps the Escape that closed it from what is under it", async () => {
		const heard: string[] = [];
		const hears = ({ key }: KeyboardEvent) => heard.push(key);
		document.body.addEventListener("keydown", hears);
		onTestFinished(() => document.body.removeEventListener("keydown", hears));

		const unhandled = await fireEvent.keyDown(inside, { key: "Escape" });

		expect({ unhandled, heard }).toEqual({ unhandled: false, heard: [] });
	});

	it("leaves every other key alone", async () => {
		const unhandled = await fireEvent.keyDown(inside, { key: "Enter" });

		expect({ unhandled, closings }).toEqual({ unhandled: true, closings: 0 });
	});

	it("leaves the Escape that ends a composition to the input method", async () => {
		await fireEvent.keyDown(inside, { key: "Escape", isComposing: true });

		expect(closings).toBe(0);
	});

	it("closes on a press outside it", async () => {
		await fireEvent.pointerDown(outside);

		expect(closings).toBe(1);
	});

	it("closes on a press that what was pressed keeps to itself", async () => {
		outside.addEventListener("pointerdown", (event) => event.stopPropagation());

		await fireEvent.pointerDown(outside);

		expect(closings).toBe(1);
	});

	it("stays open on a press inside it", async () => {
		await fireEvent.pointerDown(inside);

		expect(closings).toBe(0);
	});

	it("hears nothing meant for another tab while its own is in the background", async () => {
		surface.parentElement?.setAttribute("inert", "");

		const unhandled = await fireEvent.keyDown(outside, { key: "Escape" });
		await fireEvent.pointerDown(outside);

		expect({ unhandled, closings }).toEqual({ unhandled: true, closings: 0 });
	});
});
