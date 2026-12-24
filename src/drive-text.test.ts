import { afterEach, describe, expect, it } from "vitest";
import { AmbiguousControl, NotYet } from "./drive-gestures.js";
import { rangeOf } from "./drive-text.js";

afterEach(() => {
	document.body.innerHTML = "";
});

describe("rangeOf", () => {
	it("finds text that runs over several elements", () => {
		document.body.innerHTML =
			"<p><b>let</b> sum = <i>a</i> + b;</p><p>return sum;</p>";

		expect(
			String(rangeOf({ from: "let sum = a", to: "let sum = a" }, {})),
		).toBe("let sum = a");
	});

	it("runs from one text to the first other after it", () => {
		document.body.innerHTML = "<p>end</p><p>start middle end</p><p>end</p>";

		expect(String(rangeOf({ from: "start", to: "end" }, {}))).toBe(
			"start middle end",
		);
	});

	it("looks past text that is not drawn", () => {
		document.body.innerHTML =
			'<p style="display: none">total</p><p style="visibility: hidden">total</p><p id="drawn">total</p>';

		const range = rangeOf({ from: "total", to: "total" }, {});

		expect(range.startContainer.parentElement?.id).toBe("drawn");
	});

	it("looks inside the landmark alone", () => {
		document.body.innerHTML = "<nav>main</nav><main id='in'>main</main>";

		const range = rangeOf({ from: "main", to: "main" }, { within: "main" });

		expect(range.startContainer.parentElement?.id).toBe("in");
	});

	it("refuses to pick one of two places", () => {
		document.body.innerHTML = "<p>total</p><p>total</p>";

		expect(() => rangeOf({ from: "total", to: "total" }, {})).toThrow(
			AmbiguousControl,
		);
	});

	it("says so while the text does not show", () => {
		document.body.innerHTML = "<p>subtotal</p>";

		expect(() => rangeOf({ from: "tax", to: "tax" }, {})).toThrow(
			new NotYet('no "tax" shows'),
		);
	});

	it("says so while the last text shows only before the first", () => {
		document.body.innerHTML = "<p>tax</p><p>subtotal</p>";

		expect(() => rangeOf({ from: "subtotal", to: "tax" }, {})).toThrow(
			new NotYet('no "tax" shows after "subtotal"'),
		);
	});
});
