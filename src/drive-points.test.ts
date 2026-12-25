import { afterEach, describe, expect, it } from "vitest";
import { drawAt, restoreHitTesting } from "./__tests__/helpers/hit-testing.js";
import { restoreLayout } from "./__tests__/helpers/layout-stub.js";
import { NotYet } from "./drive-gestures.js";
import {
	fieldOf,
	pointOver,
	pointToDrag,
	pointToPress,
} from "./drive-points.js";

afterEach(() => {
	document.body.innerHTML = "";
	restoreHitTesting();
	restoreLayout();
});

describe("pointToPress", () => {
	it("goes to the middle of the control", () => {
		document.body.innerHTML = "<button>Commit</button>";
		drawAt({ button: [100, 40, 80, 20] });

		expect(pointToPress({ role: "button", name: "Commit" })).toEqual({
			x: 140,
			y: 50,
		});
	});

	it("goes to the part of the control inside the window", () => {
		document.body.innerHTML = '<div role="option">a wide row</div>';
		drawAt({ "[role=option]": [-100, 0, 300, 20] });

		expect(pointToPress({ role: "option", name: "a wide row" })).toEqual({
			x: 100,
			y: 10,
		});
	});

	it("goes beside a control that sits in the middle of the one it names", () => {
		document.body.innerHTML =
			'<div role="option" aria-label="lib.rs"><button>Stage</button></div>';
		drawAt({ "[role=option]": [0, 0, 100, 20], button: [40, 0, 20, 20] });

		expect(pointToPress({ role: "option", name: "lib.rs" })).toEqual({
			x: 25,
			y: 10,
		});
	});

	it("goes to the label of a field that is not drawn itself", () => {
		document.body.innerHTML =
			'<label><input type="checkbox" role="switch" aria-label="Wrap"><i></i></label>';
		drawAt({ label: [10, 10, 40, 20], i: [10, 10, 40, 20] });

		expect(pointToPress({ role: "switch", name: "Wrap" })).toEqual({
			x: 30,
			y: 20,
		});
	});

	it("names what covers the control", () => {
		document.body.innerHTML =
			'<button>Commit</button><div role="dialog" aria-label="Settings"></div>';
		drawAt({ button: [0, 0, 80, 20], "[role=dialog]": [0, 0, 500, 500] });

		expect(() => pointToPress({ role: "button", name: "Commit" })).toThrow(
			new NotYet('the button named "Commit" is under the dialog "Settings"'),
		);
	});

	it("waits for a disabled control", () => {
		document.body.innerHTML = "<button disabled>Commit</button>";
		drawAt({ button: [0, 0, 80, 20] });

		expect(() => pointToPress({ role: "button", name: "Commit" })).toThrow(
			new NotYet('the button named "Commit" is disabled'),
		);
	});
});

describe("pointOver", () => {
	it("goes to a disabled control too, whose tooltip says why it is", () => {
		document.body.innerHTML = "<button disabled>Commit</button>";
		drawAt({ button: [0, 0, 80, 20] });

		expect(pointOver({ role: "button", name: "Commit" })).toEqual({
			x: 40,
			y: 10,
		});
	});
});

describe("pointToDrag", () => {
	it("refuses a link, whose drag macOS would draw on the user's screen", () => {
		document.body.innerHTML = '<a href="https://example.com">docs</a>';
		drawAt({ a: [0, 0, 80, 20] });

		expect(() => pointToDrag({ role: "link", name: "docs" })).toThrow(
			'the link named "docs" is a link or an image',
		);
	});
});

describe("fieldOf", () => {
	it("finds the field to type in", () => {
		document.body.innerHTML = '<textarea aria-label="Description"></textarea>';

		expect(fieldOf({ role: "textbox", name: "Description" }).tagName).toBe(
			"TEXTAREA",
		);
	});

	it.each(["disabled", "readonly"])("waits for one that is %s", (state) => {
		document.body.innerHTML = `<input aria-label="Name" ${state}>`;

		expect(() => fieldOf({ role: "textbox", name: "Name" })).toThrow(NotYet);
	});

	it("names the fields that show when none has the name asked for", () => {
		document.body.innerHTML =
			'<input aria-label="Filter"><textarea aria-label="Description"></textarea>';

		expect(() => fieldOf({ role: "textbox", name: "Summary" })).toThrow(
			new NotYet(
				'the textbox named "Summary" does not show. Shown with the role textbox: "Filter", "Description"',
			),
		);
	});

	it("refuses a control that takes no text", () => {
		document.body.innerHTML = "<button>Commit</button>";

		expect(() => fieldOf({ role: "button", name: "Commit" })).toThrow(
			'the button named "Commit" takes no typed text',
		);
	});
});
