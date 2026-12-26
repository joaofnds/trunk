import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { setLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import { targetIds } from "../__tests__/helpers/menu-targets.js";
import { openFocusedMenu } from "./focused-menu.js";

describe(openFocusedMenu, () => {
	let asked: MouseEvent[];

	beforeEach(() => {
		asked = [];
		const listening = new AbortController();
		document.addEventListener("contextmenu", (event) => asked.push(event), {
			signal: listening.signal,
		});
		onTestFinished(() => {
			listening.abort();
			document.body.replaceChildren();
		});
	});

	it("asks the focused control for its menu, under the control", () => {
		stubLayout();
		document.body.innerHTML = '<button id="row">main</button>';
		const row = document.body.children[0] as HTMLElement;
		setLayout(row, { left: 12, top: 100, width: 200, height: 24 });
		row.focus();

		openFocusedMenu();

		expect(targetIds(asked)).toEqual(["row"]);
		expect(asked[0]).toMatchObject({ clientX: 12, clientY: 124 });
	});

	it.each(["listbox", "tree"])(
		"asks the selected entry of a %s that holds the focus",
		(role) => {
			document.body.innerHTML = `<div role="${role}" tabindex="0"><i id="one"></i><i id="two" aria-selected="true"></i></div>`;
			(document.body.children[0] as HTMLElement).focus();

			openFocusedMenu();

			expect(targetIds(asked)).toEqual(["two"]);
		},
	);

	it("asks no entry when two are selected", () => {
		document.body.innerHTML =
			'<div id="list" role="listbox" tabindex="0"><i id="one" aria-selected="true"></i><i id="two" aria-selected="true"></i></div>';
		(document.body.children[0] as HTMLElement).focus();

		openFocusedMenu();

		expect(targetIds(asked)).toEqual(["list"]);
	});

	it("asks nothing inside a page with no focus", () => {
		document.body.innerHTML = '<i id="tab" aria-selected="true"></i>';

		openFocusedMenu();

		expect(asked.map(({ target }) => target)).toEqual([document.body]);
	});
});
