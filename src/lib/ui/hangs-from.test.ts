import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { attached } from "../../__tests__/helpers/attached.js";
import {
	type LayoutBox,
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { hangsFrom } from "./hangs-from.js";

const CONTROL: LayoutBox = { left: 100, top: 10, width: 30, height: 20 };

describe("hangsFrom", () => {
	let strip: HTMLElement;
	let control: HTMLElement;
	let surface: HTMLElement;

	beforeEach(() => {
		stubLayout();
		onTestFinished(restoreLayout);
		document.body.innerHTML = "<nav><button></button></nav><div></div>";
		strip = document.querySelector("nav") ?? document.body;
		control = document.querySelector("button") ?? document.body;
		surface = document.querySelector("div") ?? document.body;
		setLayout(control, CONTROL);
		setLayout(surface, { width: 200, height: 80 });
	});

	it("starts under the control, in line with its leading edge", () => {
		attached(
			hangsFrom(() => control),
			surface,
		);

		expect(surface).toHaveStyle({ left: "100px", top: "30px" });
	});

	it("slides back to end at the window's edge when it would pass it", () => {
		setLayout(control, { left: window.innerWidth - 50 });

		attached(
			hangsFrom(() => control),
			surface,
		);

		expect(surface).toHaveStyle({ left: `${window.innerWidth - 200}px` });
	});

	it("starts at the window's edge when the window is narrower than it is", () => {
		setLayout(surface, { width: window.innerWidth + 50 });

		attached(
			hangsFrom(() => control),
			surface,
		);

		expect(surface).toHaveStyle({ left: "0px" });
	});

	it("grows no taller than the room under the control", () => {
		attached(
			hangsFrom(() => control),
			surface,
		);

		expect(surface).toHaveStyle({ maxHeight: `${window.innerHeight - 30}px` });
	});

	it("follows the control when what holds it scrolls", async () => {
		attached(
			hangsFrom(() => control),
			surface,
		);
		setLayout(control, { left: 60 });

		await fireEvent.scroll(strip);

		expect(surface).toHaveStyle({ left: "60px" });
	});

	it("follows the control when the window is resized", async () => {
		attached(
			hangsFrom(() => control),
			surface,
		);
		setLayout(control, { top: 40 });

		await fireEvent(window, new Event("resize"));

		expect(surface).toHaveStyle({ top: "60px" });
	});

	it("stays where it is while its control is gone", () => {
		surface.style.left = "12px";

		attached(
			hangsFrom(() => null),
			surface,
		);

		expect(surface).toHaveStyle({ left: "12px" });
	});
});
